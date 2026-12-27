//! Fachada principal expuesta a Kotlin mediante UniFFI.

use std::collections::HashMap;
use std::fs::File;
use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::{Connection, params};
use zeroize::Zeroizing;

use crate::catalog::{self, FeedInfo, RealtimeKind};
use crate::crtm::{self, CrtmArrival};

/// Tiempo máximo de una consulta al CRTM: si se cuelga, la pantalla no espera más.
const CRTM_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
/// Las respuestas reales ocupan unos pocos KB.
const CRTM_MAX_BYTES: u64 = 256 * 1024;
/// Itinerarios de los datos abiertos del CRTM (la línea 3 ocupa unos 10 KB).
const ITINERARY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);
const ITINERARY_MAX_BYTES: u64 = 1024 * 1024;
/// Próximas salidas de Metrovalencia: una página HTML de unos 7 KB.
const FGV_MAX_BYTES: u64 = 256 * 1024;
use crate::cancel::CancelToken;
use crate::emt::{self, BusArrival, EmtCredentials, TokenCache};
use crate::error::{CoreError, Result};
use crate::fgv;
use crate::http::{Http, Resume, Start};
use crate::import::{self, ImportStats};
use crate::itineraries;
use crate::model::*;
use crate::queries;
use crate::realtime::{self, RtSnapshot};
use crate::timeutil::{add_days, date_to_int, local_date, now_epoch};

/// Segundos durante los que se reutiliza una lectura de tiempo real.
const RT_TTL: i64 = 20;

/// Avisos de progreso de la descarga e importación.
#[uniffi::export(callback_interface)]
pub trait SyncListener: Send + Sync {
    fn on_progress(&self, stage: String, done: u64, total: u64);
}

/// Lo que se guarda junto a una importación, en su misma transacción.
#[derive(Default)]
struct Keep {
    /// Recorrido de las líneas de Metro de Madrid sin viajes.
    itineraries: (
        Vec<itineraries::ItineraryStop>,
        Vec<itineraries::StationInfo>,
    ),
    /// Los datos vienen de la copia de reserva, no de la fuente oficial.
    from_mirror: bool,
}

/// Días que deben quedar de horarios para no recurrir a la copia de reserva: por
/// encima, lo descargado sirve y puede ser más nuevo que la copia. Es el mismo
/// margen con el que la app actualiza sola.
const MIRROR_MARGIN_DAYS: i64 = 1;

/// Tiempo máximo que se enseñan las últimas posiciones de los trenes si Renfe deja de darlas.
const POSITIONS_MAX_AGE: i64 = 120;

#[derive(uniffi::Object)]
pub struct EgTrans {
    data_dir: PathBuf,
    conn: Mutex<Connection>,
    http: Http,
    rt: Mutex<HashMap<RailNetwork, Arc<RtSnapshot>>>,
    emt_token: Mutex<TokenCache>,
    /// Llegadas del CRTM por código de parada: hora de la última consulta y la
    /// última respuesta buena (`None` si nunca la hubo).
    crtm: Mutex<crtm::CrtmCache>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now() -> i64 {
    now_epoch()
}

impl EgTrans {
    fn db_path(&self) -> PathBuf {
        self.data_dir.join("egtrans.sqlite")
    }

    /// Motor que acepta `http://` (los servidores de prueba son locales).
    #[cfg(test)]
    fn for_tests(dir: &std::path::Path) -> Arc<Self> {
        let e = Self::new(dir.to_string_lossy().into_owned()).unwrap();
        let mut e = Arc::try_unwrap(e).ok().unwrap();
        e.http = Http::plain_with_stall_for_tests(Duration::from_secs(5));
        Arc::new(e)
    }

    /// Descarga la fuente oficial y, si no da los datos, la copia de reserva.
    #[allow(clippy::too_many_arguments)]
    fn sync_or_mirror(
        &self,
        feed_id: &str,
        url: &str,
        mirror: Option<&str>,
        headers: &[(&str, &str)],
        days_ahead: u32,
        listener: &dyn SyncListener,
        cancel: Option<&Arc<CancelToken>>,
    ) -> Result<ImportStats> {
        let err = match self.sync_from(feed_id, url, headers, false, days_ahead, listener, cancel) {
            // Sin clave de por medio, un 401 o un 403 no es culpa del usuario.
            Err(CoreError::Auth { .. }) if headers.is_empty() => CoreError::Auth {
                msg: "la fuente oficial ya no permite descargar estos datos".into(),
            },
            Err(e) => e,
            ok => return ok,
        };
        let unavailable = matches!(
            err,
            CoreError::Network { .. } | CoreError::Auth { .. } | CoreError::Data { .. }
        );
        let Some(mirror) = mirror.filter(|_| unavailable && self.needs_mirror(feed_id)) else {
            return Err(err);
        };
        match self.sync_from(feed_id, mirror, &[], true, days_ahead, listener, cancel) {
            Err(CoreError::Cancelled) => Err(CoreError::Cancelled),
            // Se cuenta lo que pasó con la fuente oficial, que es lo que hay que arreglar.
            Err(_) => Err(err),
            ok => ok,
        }
    }

    /// ¿Hace falta la copia de reserva? No si lo descargado de la fuente oficial
    /// sigue sirviendo: la copia puede ser más vieja.
    fn needs_mirror(&self, feed_id: &str) -> bool {
        let limit = date_to_int(add_days(local_date(now()), MIRROR_MARGIN_DAYS));
        lock(&self.conn)
            .query_row(
                "SELECT approx_calendar OR from_mirror OR window_end <= ?2 FROM feeds WHERE feed = ?1",
                params![feed_id, limit],
                |r| r.get(0),
            )
            .unwrap_or(true)
    }

    /// Descarga `url` (continuando lo que quedó a medias) e importa el feed.
    #[allow(clippy::too_many_arguments)]
    fn sync_from(
        &self,
        feed_id: &str,
        url: &str,
        headers: &[(&str, &str)],
        from_mirror: bool,
        days_ahead: u32,
        listener: &dyn SyncListener,
        cancel: Option<&Arc<CancelToken>>,
    ) -> Result<ImportStats> {
        let part = Partial::of(&self.data_dir, feed_id);
        let resumed = self.fetch(&part, url, headers, listener, cancel)?;
        let keep = Keep {
            itineraries: self.itineraries_to_keep(feed_id, true, listener),
            from_mirror,
        };
        let mut res = self.import_file(feed_id, &part.file, days_ahead, listener, &keep, cancel);
        if resumed && matches!(res, Err(CoreError::Data { .. })) {
            // Lo descargado antes y después del corte no casa (la fuente cambió
            // el fichero sin avisar): se baja entero, una sola vez.
            part.discard();
            match self.fetch(&part, url, headers, listener, cancel) {
                Ok(_) => {
                    res = self.import_file(feed_id, &part.file, days_ahead, listener, &keep, cancel)
                }
                Err(e) => res = Err(e),
            }
        }
        // Solo se continúa una descarga cortada; lo ya importado (o que no se
        // pudo importar) se borra.
        if !matches!(res, Err(CoreError::Network { .. } | CoreError::Cancelled))
            || part.downloaded_fully()
        {
            part.discard();
        }
        if res.is_ok() && feed_id == itineraries::METRO_FEED {
            // Primera descarga de Metro o una línea que acaba de quedarse sin viajes:
            // aún no tiene recorrido. Un fallo aquí no estropea la actualización.
            let fetch = |url: &str| {
                self.http
                    .get_json_bounded(url, ITINERARY_TIMEOUT, ITINERARY_MAX_BYTES)
            };
            let _ = crate::db::open(&self.db_path())
                .and_then(|conn| itineraries::refresh(&conn, feed_id, keep.itineraries, &fetch));
        }
        if res.is_ok() {
            listener.on_progress("liberando espacio".into(), 0, 1);
            self.compact();
        }
        res
    }

    /// Descarga al fichero parcial. Devuelve si se ha continuado uno anterior.
    fn fetch(
        &self,
        part: &Partial,
        url: &str,
        headers: &[(&str, &str)],
        listener: &dyn SyncListener,
        cancel: Option<&Arc<CancelToken>>,
    ) -> Result<bool> {
        crate::cancel::check(cancel)?;
        let previous = part.resumable(url, now());
        if previous.is_none() {
            part.discard();
        }
        let resume = previous.as_ref().map(|(offset, meta)| Resume {
            offset: *offset,
            validator: meta.validator(),
        });
        let mut resumed = false;
        let res = self.http.download(
            url,
            headers,
            resume,
            |start| {
                resumed = start.offset > 0;
                // Al continuar, la vida del parcial se cuenta desde el primer intento.
                let first = previous
                    .as_ref()
                    .filter(|_| resumed)
                    .map(|(_, m)| m.saved_at);
                part.start(url, start, first)
            },
            |done, total| listener.on_progress("descargando".into(), done, total),
            || cancel.is_some_and(|c| c.is_cancelled()),
        );
        match res {
            Ok(_) => {
                part.mark_complete();
                Ok(resumed)
            }
            Err(e) => {
                if !matches!(e, CoreError::Network { .. } | CoreError::Cancelled) {
                    part.discard();
                }
                Err(e)
            }
        }
    }

    /// Instantánea de tiempo real; ante un fallo de red devuelve la última
    /// buena (si la hay) para no dejar la pantalla vacía.
    fn snapshot(&self, network: RailNetwork, force: bool) -> Result<Arc<RtSnapshot>> {
        self.snapshot_from(network, network.urls(), force)
    }

    fn snapshot_from(
        &self,
        network: RailNetwork,
        urls: &[&str],
        force: bool,
    ) -> Result<Arc<RtSnapshot>> {
        let t = now();
        if !force {
            if let Some(s) = lock(&self.rt).get(&network) {
                if t - s.fetched_at < RT_TTL {
                    return Ok(Arc::clone(s));
                }
            }
        }
        let mut snap = RtSnapshot {
            fetched_at: t,
            ..Default::default()
        };
        let mut last_err = None;
        let mut ok = 0;
        for url in urls {
            match self
                .http
                .get_string(url, Duration::from_secs(25))
                .and_then(|b| realtime::parse(&b))
            {
                Ok(msg) => {
                    snap.merge(msg);
                    ok += 1;
                    if url.contains("vehicle_positions") {
                        snap.positions_at = Some(t);
                    }
                }
                Err(e) => last_err = Some(e),
            }
        }
        if ok > 0 {
            // Los viajes de larga distancia cambian de identificador con cada
            // versión del horario: se enlazan con los del horario descargado.
            let conn = lock(&self.conn);
            // Un fallo aquí no impide mostrar el tiempo real tal cual llega.
            let _ = queries::match_static_trips(&conn, network.feed_id(), &mut snap, t);
        }
        if ok == 0 {
            if let Some(old) = lock(&self.rt).get(&network) {
                return Ok(Arc::clone(old));
            }
            return Err(last_err.unwrap_or_else(|| CoreError::data("sin datos")));
        }
        if snap.positions_at.is_none() {
            // Solo han fallado las posiciones: valen las últimas si son recientes.
            // Una lista vacía parecería que no circula ningún tren.
            if let Some(old) = lock(&self.rt).get(&network) {
                if old
                    .positions_at
                    .is_some_and(|at| t - at <= POSITIONS_MAX_AGE)
                {
                    snap.vehicles = old.vehicles.clone();
                    snap.positions_at = old.positions_at;
                }
            }
        }
        let snap = Arc::new(snap);
        lock(&self.rt).insert(network, Arc::clone(&snap));
        Ok(snap)
    }

    fn import_file(
        &self,
        feed_id: &str,
        path: &std::path::Path,
        days_ahead: u32,
        listener: &dyn SyncListener,
        keep: &Keep,
        cancel: Option<&Arc<CancelToken>>,
    ) -> Result<ImportStats> {
        let def = catalog::find(feed_id).ok_or_else(|| CoreError::not_found("red desconocida"))?;
        let file = std::io::BufReader::with_capacity(1 << 20, File::open(path)?);
        // Conexión propia: las consultas de la interfaz siguen funcionando
        // mientras dura la importación (modo WAL).
        let mut conn = crate::db::open(&self.db_path())?;
        let progress = |stage: &str, done: u64, total: u64| {
            listener.on_progress(stage.to_string(), done, total)
        };
        // El recorrido de las líneas sin viajes se guarda en la misma transacción:
        // nunca hay un momento en que la línea 3 se quede sin estaciones.
        let stats = import::import_zip_filtered(
            &mut conn,
            feed_id,
            file,
            local_date(now()),
            days_ahead,
            &progress,
            def.route_types,
            &|tx| {
                tx.execute(
                    "UPDATE feeds SET from_mirror = ?2 WHERE feed = ?1",
                    params![feed_id, keep.from_mirror],
                )?;
                itineraries::store_in(tx, feed_id, &keep.itineraries.0, &keep.itineraries.1)
            },
            cancel.cloned(),
        )?;
        Ok(stats)
    }

    /// Recorridos que se guardarán con la importación de Metro: los descargados ahora
    /// de las líneas que hoy no tienen viajes y, para el resto, los ya guardados.
    /// Se descarga antes de importar para no tener la base de datos bloqueada
    /// mientras se espera a la red.
    fn itineraries_to_keep(
        &self,
        feed_id: &str,
        download: bool,
        listener: &dyn SyncListener,
    ) -> (
        Vec<itineraries::ItineraryStop>,
        Vec<itineraries::StationInfo>,
    ) {
        if feed_id != itineraries::METRO_FEED {
            return Default::default();
        }
        let (previous, routes) = {
            let conn = lock(&self.conn);
            (
                itineraries::load(&conn, feed_id).unwrap_or_default(),
                itineraries::routes_without_trips(&conn, feed_id).unwrap_or_default(),
            )
        };
        if !download || routes.is_empty() {
            return previous;
        }
        listener.on_progress("itinerarios".into(), 0, 1);
        let fetch = |url: &str| {
            self.http
                .get_json_bounded(url, ITINERARY_TIMEOUT, ITINERARY_MAX_BYTES)
        };
        // Conexión propia (solo lectura): la interfaz sigue respondiendo.
        match crate::db::open(&self.db_path())
            .and_then(|c| itineraries::download(&c, feed_id, &routes, &fetch))
        {
            Ok(got) if !got.0.is_empty() => itineraries::merge(got, previous),
            _ => previous,
        }
    }
}

#[uniffi::export]
impl EgTrans {
    /// `data_dir`: carpeta privada de la app (`Context.filesDir`).
    #[uniffi::constructor]
    pub fn new(data_dir: String) -> Result<Arc<Self>> {
        Self::with_system_roots(data_dir, Vec::new())
    }

    /// Como `new`, pero confiando en las CA del sistema (certificados DER),
    /// para seguir las altas y bajas de autoridades que haga Android.
    #[uniffi::constructor]
    pub fn with_system_roots(data_dir: String, system_roots: Vec<Vec<u8>>) -> Result<Arc<Self>> {
        let data_dir = PathBuf::from(data_dir);
        std::fs::create_dir_all(&data_dir)?;
        remove_leftover_downloads(&data_dir);
        let conn = crate::db::open(&data_dir.join("egtrans.sqlite"))?;
        // Limpieza de las redes retiradas del catálogo: si falla (disco lleno,
        // base ocupada), la app arranca igual y se reintenta en el siguiente arranque.
        let _ = crate::db::remove_retired_feeds(&conn);
        Ok(Arc::new(Self {
            data_dir,
            conn: Mutex::new(conn),
            http: Http::with_roots(system_roots),
            rt: Mutex::new(HashMap::new()),
            emt_token: Mutex::new(TokenCache::default()),
            crtm: Mutex::new(crtm::CrtmCache::default()),
        }))
    }

    /// Recupera el espacio en disco de los datos borrados o sustituidos. Si la base
    /// está ocupada se deja para la próxima vez: no estropea nada.
    fn compact(&self) {
        if let Ok(conn) = crate::db::open(&self.db_path()) {
            let _ = crate::db::compact(&conn);
        }
    }

    /// Catálogo de fuentes con su estado de descarga.
    pub fn feeds(&self) -> Result<Vec<FeedInfo>> {
        let conn = lock(&self.conn);
        let mut st = conn.prepare(
            "SELECT imported_at, approx_calendar, skipped_rows, from_mirror FROM feeds WHERE feed = ?1",
        )?;
        catalog::FEEDS
            .iter()
            .map(|f| {
                let mut info = f.info();
                if let Ok((at, approx, skipped, mirror)) = st.query_row([f.id], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, bool>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, bool>(3)?,
                    ))
                }) {
                    info.installed = true;
                    info.imported_at = Some(at);
                    info.approximate_calendar = approx;
                    info.skipped_rows = u64::try_from(skipped).unwrap_or(0);
                    info.from_mirror = mirror;
                }
                Ok(info)
            })
            .collect()
    }

    /// Descarga e importa un feed. Operación larga: llamar fuera del hilo principal.
    /// Con `cancel`, se puede parar: los horarios anteriores se conservan y lo
    /// descargado se guarda para continuar la próxima vez.
    pub fn sync_feed(
        &self,
        feed_id: String,
        nap_api_key: Option<String>,
        days_ahead: u32,
        listener: Box<dyn SyncListener>,
        cancel: Option<Arc<CancelToken>>,
    ) -> Result<ImportStats> {
        let def = catalog::find(&feed_id).ok_or_else(|| CoreError::not_found("red desconocida"))?;
        let key = nap_api_key
            .map(Zeroizing::new)
            .filter(|k| !k.trim().is_empty());
        if def.requires_nap_key && key.is_none() {
            return Err(CoreError::Auth {
                msg: "este feed requiere una clave gratuita del Punto de Acceso Nacional (nap.transportes.gob.es)".into(),
            });
        }
        let headers: Vec<(&str, &str)> = match (&key, def.requires_nap_key) {
            (Some(k), true) => vec![("ApiKey", k.as_str())],
            _ => vec![],
        };
        let res = self.sync_or_mirror(
            &feed_id,
            def.url,
            def.mirror(),
            &headers,
            days_ahead,
            listener.as_ref(),
            cancel.as_ref(),
        );
        listener.on_progress("listo".into(), 1, 1);
        res
    }

    /// Importa un ZIP GTFS ya descargado (útil para pruebas o uso sin conexión).
    pub fn import_feed_file(
        &self,
        feed_id: String,
        path: String,
        days_ahead: u32,
        listener: Box<dyn SyncListener>,
        cancel: Option<Arc<CancelToken>>,
    ) -> Result<ImportStats> {
        // Sin red: se conservan los recorridos de Metro guardados.
        let keep = Keep {
            itineraries: self.itineraries_to_keep(&feed_id, false, listener.as_ref()),
            from_mirror: false,
        };
        let res = self.import_file(
            &feed_id,
            std::path::Path::new(&path),
            days_ahead,
            listener.as_ref(),
            &keep,
            cancel.as_ref(),
        );
        if res.is_ok() {
            self.compact();
        }
        listener.on_progress("listo".into(), 1, 1);
        res
    }

    pub fn delete_feed(&self, feed_id: String) -> Result<()> {
        let conn = lock(&self.conn);
        // Si algo falla (disco lleno), la transacción se deshace al soltarla y la
        // conexión compartida no se queda dentro de ella.
        let tx = conn.unchecked_transaction()?;
        crate::db::delete_feed(&tx, &feed_id)?;
        tx.commit()?;
        if catalog::find(&feed_id).is_some() {
            Partial::of(&self.data_dir, &feed_id).discard();
        }
        // Borrar una red libera su espacio en el disco del móvil. Se compacta con otra
        // conexión, sin bloquear el resto de llamadas mientras tanto.
        drop(conn);
        self.compact();
        Ok(())
    }

    /// Fecha del final de la ventana de horarios importada (AAAAMMDD) para
    /// avisar al usuario de que debe actualizar.
    pub fn feed_window_end(&self, feed_id: String) -> Result<Option<i64>> {
        let conn = lock(&self.conn);
        let mut st = conn.prepare("SELECT window_end FROM feeds WHERE feed = ?1")?;
        Ok(st.query_row(params![feed_id], |r| r.get(0)).ok())
    }

    pub fn search_stops(&self, query: String, limit: u32) -> Result<Vec<StopInfo>> {
        queries::search_stops(&lock(&self.conn), &query, limit)
    }

    pub fn nearby_stops(
        &self,
        lat: f64,
        lon: f64,
        radius_m: f64,
        limit: u32,
    ) -> Result<Vec<StopInfo>> {
        queries::nearby_stops(&lock(&self.conn), lat, lon, radius_m, limit)
    }

    pub fn stop(&self, feed_id: String, stop_id: String) -> Result<StopInfo> {
        queries::get_stop(&lock(&self.conn), &feed_id, &stop_id)
    }

    /// Líneas de una red (feed), ordenadas por sección y número.
    pub fn lines(&self, feed_id: String) -> Result<Vec<crate::lines::LineInfo>> {
        crate::lines::lines(&lock(&self.conn), &feed_id)
    }

    /// Líneas de una red que pasan por una estación que coincide con la búsqueda.
    pub fn lines_through_stops(
        &self,
        feed_id: String,
        query: String,
    ) -> Result<Vec<crate::lines::LineStopMatch>> {
        crate::lines::lines_through_stops(&lock(&self.conn), &feed_id, &query)
    }

    /// Paradas en orden de cada sentido de una línea, con transbordos.
    pub fn line_details(
        &self,
        feed_id: String,
        line_id: String,
    ) -> Result<crate::lines::LineDetails> {
        crate::lines::line_details(&lock(&self.conn), &feed_id, &line_id)
    }

    /// Estaciones de Cercanías y metro que coinciden con la búsqueda, agrupadas por
    /// lugar («Sol» junta la de Cercanías y la de Metro), solo de las redes de `network`.
    pub fn search_places(
        &self,
        query: String,
        limit: u32,
        network: crate::planner::PlanNetwork,
    ) -> Result<Vec<crate::planner::PlaceHit>> {
        crate::planner::search_places_in(&lock(&self.conn), &query, limit, network)
    }

    /// Trayectos de un lugar a otro combinando Cercanías y metros. `time` es la hora de
    /// salida o, con `arrive_by`, la de llegada (epoch).
    pub fn plan_journeys(
        &self,
        origin: crate::planner::PlaceRef,
        destination: crate::planner::PlaceRef,
        time: i64,
        arrive_by: bool,
        max_results: u32,
        network: crate::planner::PlanNetwork,
    ) -> Result<Vec<crate::planner::Journey>> {
        crate::planner::plan_with(
            &lock(&self.conn),
            &origin,
            &destination,
            time,
            arrive_by,
            max_results,
            network,
        )
    }

    /// Próximas salidas de una parada, con retrasos de Renfe si los hay.
    pub fn departures(
        &self,
        feed_id: String,
        stop_id: String,
        limit: u32,
        horizon_minutes: u32,
    ) -> Result<Vec<Departure>> {
        let rt = RailNetwork::for_feed(&feed_id).and_then(|n| self.snapshot(n, false).ok());
        queries::departures(
            &lock(&self.conn),
            &feed_id,
            &stop_id,
            now(),
            limit,
            i64::from(horizon_minutes) * 60,
            rt.as_deref(),
        )
    }

    /// Recorrido completo de un viaje con horas estimadas y posición.
    pub fn trip_details(
        &self,
        feed_id: String,
        trip_id: String,
        service_date: Option<i64>,
    ) -> Result<TripDetails> {
        let rt = RailNetwork::for_feed(&feed_id).and_then(|n| self.snapshot(n, false).ok());
        queries::trip_details(
            &lock(&self.conn),
            &feed_id,
            &trip_id,
            service_date,
            now(),
            rt.as_deref(),
        )
    }

    /// Trenes de Renfe circulando ahora mismo.
    pub fn live_trains(&self, network: RailNetwork, force_refresh: bool) -> Result<Vec<LiveTrain>> {
        let snap = self.snapshot(network, force_refresh)?;
        require_positions(&snap)?;
        queries::live_trains(&lock(&self.conn), network, &snap)
    }

    /// Avisos e incidencias vigentes (ascensores, obras, alteraciones...).
    pub fn alerts(&self, network: RailNetwork) -> Result<Vec<ServiceAlert>> {
        let snap = self.snapshot(network, false)?;
        Ok(queries::alerts(network, &snap, now()))
    }

    /// Hora (epoch) de los datos de tiempo real más recientes.
    pub fn realtime_timestamp(&self, network: RailNetwork) -> Option<i64> {
        lock(&self.rt)
            .get(&network)
            .map(|s| s.feed_timestamp.unwrap_or(s.fetched_at))
    }

    /// Llegadas en tiempo real a una parada de la EMT (código de parada).
    pub fn emt_arrivals(
        &self,
        credentials: EmtCredentials,
        stop_code: String,
    ) -> Result<Vec<BusArrival>> {
        let credentials = Zeroizing::new(credentials);
        let stop_code: String = stop_code.chars().filter(char::is_ascii_digit).collect();
        if stop_code.is_empty() {
            return Err(CoreError::data("código de parada EMT no válido"));
        }
        for attempt in 0..2 {
            let token = self.emt_token(&credentials, attempt > 0)?;
            let url = format!(
                "{}/v2/transport/busemtmad/stops/{stop_code}/arrives/",
                emt::BASE
            );
            let body = emt::arrivals_body(&date_to_int(local_date(now())).to_string());
            let v = self
                .http
                .post_json(&url, &[("accessToken", token.as_str())], &body)?;
            match emt::parse_arrivals(&v) {
                Err(CoreError::Auth { .. }) if attempt == 0 => continue,
                other => return other,
            }
        }
        unreachable!("el bucle siempre retorna")
    }

    /// Comprueba las credenciales de MobilityLabs.
    pub fn emt_check_credentials(&self, credentials: EmtCredentials) -> Result<()> {
        let credentials = Zeroizing::new(credentials);
        self.emt_token(&credentials, true).map(|_| ())
    }

    /// Olvida el token de la EMT (al borrar o cambiar las credenciales).
    pub fn emt_logout(&self) {
        lock(&self.emt_token).clear();
    }

    /// Llegadas en tiempo real del CRTM a una parada de Metro, Metro Ligero,
    /// interurbanos, urbanos o EMT. Guarda cada respuesta 30 s y, aunque se pida
    /// actualizar (`force`), no pregunta más de una vez cada 10 s por parada, ni
    /// siquiera con dos llamadas a la vez. Si el CRTM falla, devuelve el error
    /// (nunca una previsión antigua como si fuera actual).
    pub fn crtm_arrivals(
        &self,
        feed_id: String,
        stop_id: String,
        force: bool,
    ) -> Result<Vec<CrtmArrival>> {
        let codes = crtm::station_codes(&lock(&self.conn), &feed_id, &stop_id)?;
        if codes.is_empty() {
            return Err(CoreError::data("esta parada no tiene tiempo real del CRTM"));
        }
        let t = now();
        let mut lists = vec![];
        let mut last_err = None;
        for code in &codes {
            match self.crtm_code(code, t, force) {
                Ok(list) => lists.push(list),
                Err(e) => last_err = Some(e),
            }
        }
        match last_err {
            // Si no responde ningún andén, error (nunca una previsión vieja).
            Some(e) if lists.is_empty() => Err(e),
            _ => Ok(crtm::merge_arrivals(lists)),
        }
    }

    /// Próximas llegadas en tiempo real de una parada, según su red: CRTM (Madrid),
    /// o Metrovalencia. Misma caché y mismos
    /// límites que [`Self::crtm_arrivals`]; si no responde, error (nunca una
    /// previsión vieja como si fuera actual).
    pub fn live_arrivals(
        &self,
        feed_id: String,
        stop_id: String,
        force: bool,
    ) -> Result<Vec<CrtmArrival>> {
        let kind = catalog::find(&feed_id).map_or(RealtimeKind::None, |f| f.realtime);
        match kind {
            RealtimeKind::Crtm | RealtimeKind::EmtMadrid => {
                self.crtm_arrivals(feed_id, stop_id, force)
            }
            RealtimeKind::Metrovalencia => {
                let code = fgv::station_code(&stop_id).ok_or_else(|| {
                    CoreError::data("esta estación no tiene próximas salidas de FGV")
                })?;
                let url = fgv::salidas_url(code);
                let t = now();
                self.cached_live(&format!("fgv:{code}"), t, force, "Metrovalencia", || {
                    self.http
                        .get_string_bounded(&url, CRTM_TIMEOUT, FGV_MAX_BYTES)
                        .map(|html| fgv::parse_salidas(&html, t))
                })
            }
            _ => Err(CoreError::data("esta red no tiene tiempo real")),
        }
    }

    /// Para que la interfaz sepa si un feed tiene tiempo real.
    pub fn realtime_kind(&self, feed_id: String) -> RealtimeKind {
        catalog::find(&feed_id)
            .map(|f| f.realtime)
            .unwrap_or(RealtimeKind::None)
    }
}

impl EgTrans {
    /// Consulta en tiempo real con la caché de [`crtm::CrtmCache`] (clave propia de
    /// cada servicio y estación).
    fn cached_live(
        &self,
        key: &str,
        t: i64,
        force: bool,
        operator: &str,
        fetch: impl FnOnce() -> Result<Vec<CrtmArrival>>,
    ) -> Result<Vec<CrtmArrival>> {
        match lock(&self.crtm).begin(key, t, force) {
            crtm::CacheStep::Ready(list) => return Ok(list),
            crtm::CacheStep::Failed => {
                return Err(CoreError::Network {
                    msg: format!("el tiempo real de {operator} no responde"),
                });
            }
            crtm::CacheStep::Fetch => {}
        }
        let result = fetch();
        lock(&self.crtm).finish(key, result.as_ref().ok().cloned());
        result
    }

    /// Llegadas de un código de parada del CRTM, con la caché de cada código.
    fn crtm_code(&self, code: &str, t: i64, force: bool) -> Result<Vec<CrtmArrival>> {
        let url = format!(
            "{}?codStop={code}&type=1&orderBy=2&stopTimesByIti=3",
            crtm::STOP_TIMES_URL
        );
        self.cached_live(code, t, force, "CRTM", || {
            self.http
                .get_json_bounded(&url, CRTM_TIMEOUT, CRTM_MAX_BYTES)
                .map(|v| crtm::parse_stop_times(&v, t))
        })
    }

    fn emt_token(&self, c: &EmtCredentials, force: bool) -> Result<Zeroizing<String>> {
        let t = now();
        let headers = emt::login_headers(c)?;
        let owner = emt::fingerprint(&headers);
        if !force {
            if let Some(tok) = lock(&self.emt_token).get(&owner, t) {
                return Ok(tok);
            }
        }
        let h: Vec<(&str, &str)> = headers.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let v = self
            .http
            .get_json(&format!("{}/v2/mobilitylabs/user/login/", emt::BASE), &h);
        let mut cache = lock(&self.emt_token);
        cache.clear();
        let (tok, ttl) = emt::parse_login(&v?)?;
        cache.put(owner, tok.clone(), ttl, t);
        Ok(tok)
    }
}

/// Sin posiciones no se puede decir qué trenes circulan: es un fallo de red, no
/// que no haya trenes.
fn require_positions(snap: &RtSnapshot) -> Result<()> {
    if snap.positions_at.is_some() {
        return Ok(());
    }
    Err(CoreError::Network {
        msg: "Renfe no da ahora la posición de los trenes".into(),
    })
}

/// Una descarga a medias se continúa durante un día; después se empieza de cero.
const PARTIAL_TTL: i64 = 24 * 3600;

/// Lo que se guarda junto a una descarga a medias para poder continuarla.
/// Nunca lleva cabeceras ni claves.
#[derive(serde::Serialize, serde::Deserialize)]
struct PartialMeta {
    url: String,
    etag: Option<String>,
    last_modified: Option<String>,
    saved_at: i64,
}

impl PartialMeta {
    /// Valor para `If-Range`: un ETag fuerte o, si no, la fecha de modificación.
    fn validator(&self) -> Option<&str> {
        self.etag
            .as_deref()
            .filter(|e| !e.starts_with("W/"))
            .or(self.last_modified.as_deref())
    }
}

/// Fichero de una descarga y sus metadatos.
struct Partial {
    file: PathBuf,
    meta: PathBuf,
    complete: std::cell::Cell<bool>,
}

impl Partial {
    fn of(dir: &std::path::Path, feed_id: &str) -> Self {
        Self {
            file: dir.join(format!("{feed_id}.download")),
            meta: dir.join(format!("{feed_id}.download.json")),
            complete: std::cell::Cell::new(false),
        }
    }

    fn read_meta(&self) -> Option<PartialMeta> {
        let text = std::fs::read(&self.meta).ok()?;
        if text.len() > 4096 {
            return None;
        }
        let meta: PartialMeta = serde_json::from_slice(&text).ok()?;
        // Un validador con caracteres raros no se envía: se empieza de cero.
        let visible = |v: &Option<String>| {
            v.as_deref()
                .is_none_or(|v| v.bytes().all(|b| (0x20..0x7f).contains(&b)))
        };
        (visible(&meta.etag) && visible(&meta.last_modified)).then_some(meta)
    }

    /// Bytes que ya se tienen y sus metadatos, si se puede continuar desde ahí.
    fn resumable(&self, url: &str, now: i64) -> Option<(u64, PartialMeta)> {
        let meta = self.read_meta()?;
        let len = std::fs::metadata(&self.file).ok()?.len();
        let fresh = (0..=PARTIAL_TTL).contains(&(now - meta.saved_at));
        (meta.url == url && fresh && len > 0).then_some((len, meta))
    }

    /// Abre el fichero para escribir desde `start.offset` y guarda los metadatos.
    fn start(&self, url: &str, start: &Start, first: Option<i64>) -> Result<BufWriter<File>> {
        let file = if start.offset > 0 {
            std::fs::OpenOptions::new().append(true).open(&self.file)?
        } else {
            File::create(&self.file)?
        };
        let meta = PartialMeta {
            url: url.to_string(),
            etag: start.etag.clone(),
            last_modified: start.last_modified.clone(),
            saved_at: first.unwrap_or_else(now),
        };
        std::fs::write(&self.meta, serde_json::to_vec(&meta)?)?;
        Ok(BufWriter::new(file))
    }

    fn mark_complete(&self) {
        self.complete.set(true);
    }

    fn downloaded_fully(&self) -> bool {
        self.complete.get()
    }

    fn discard(&self) {
        let _ = std::fs::remove_file(&self.file);
        let _ = std::fs::remove_file(&self.meta);
        self.complete.set(false);
    }
}

/// Al arrancar, borra las descargas a medias que ya no se pueden continuar
/// (caducadas o sin metadatos). Supone un único `EgTrans` por directorio de
/// datos (así lo usa la app): otro motor creado mientras uno descarga le
/// borraría el archivo a medias.
fn remove_leftover_downloads(dir: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let t = now();
    for e in entries.flatten() {
        let path = e.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let Some(feed) = name
            .strip_suffix(".download")
            .or_else(|| name.strip_suffix(".download.json"))
        else {
            continue;
        };
        let part = Partial::of(dir, feed);
        let keep = part
            .read_meta()
            .is_some_and(|m| (0..=PARTIAL_TTL).contains(&(t - m.saved_at)) && part.file.is_file());
        if !keep {
            part.discard();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cancel::CancelToken;
    use std::io::{BufRead, BufReader, Write as _};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;

    const FEED: &str = "metro-malaga";

    fn gtfs(stop_name: &str) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let files = [
                ("stops.txt".to_string(), format!("stop_id,stop_name,stop_lat,stop_lon\nA,{stop_name},36.7,-4.4\nB,Otra,36.71,-4.41\n")),
                ("routes.txt".into(), "route_id,route_short_name,route_long_name,route_type\nR,1,Uno,1\n".into()),
                ("trips.txt".into(), "route_id,service_id,trip_id,trip_headsign\nR,S,T,Fin\n".into()),
                (
                    "stop_times.txt".into(),
                    "trip_id,arrival_time,departure_time,stop_id,stop_sequence\nT,08:00:00,08:00:00,A,1\nT,08:10:00,08:10:00,B,2\n".into(),
                ),
                (
                    "calendar.txt".into(),
                    "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\nS,1,1,1,1,1,1,1,20200101,20991231\n".into(),
                ),
                // Relleno para que la descarga tenga varios bloques.
                ("relleno.txt".into(), "x".repeat(600 * 1024)),
            ];
            for (name, body) in files {
                w.start_file(
                    name,
                    zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Stored),
                )
                .unwrap();
                w.write_all(body.as_bytes()).unwrap();
            }
            w.finish().unwrap();
        }
        buf.into_inner()
    }

    /// Servidor HTTP mínimo: atiende `n` conexiones con `reply(cabecera)` y
    /// devuelve por el canal la cabecera de cada petición (en minúsculas).
    fn server(
        n: usize,
        reply: impl Fn(&str) -> Vec<u8> + Send + 'static,
    ) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(n) {
                let mut stream = stream.unwrap();
                let mut head = String::new();
                let mut r = BufReader::new(stream.try_clone().unwrap());
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    head.push_str(&line.to_ascii_lowercase());
                }
                let _ = stream.write_all(&reply(&head));
                let _ = tx.send(head);
            }
        });
        (format!("http://127.0.0.1:{port}/gtfs.zip"), rx)
    }

    fn ok(body: &[u8], extra: &str) -> Vec<u8> {
        let mut r = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        r.extend_from_slice(body);
        r
    }

    /// Respuesta que anuncia todo el cuerpo pero se corta tras `n` bytes.
    fn cut(body: &[u8], n: usize, extra: &str) -> Vec<u8> {
        let mut r = ok(body, extra);
        let head = r.len() - body.len();
        r.truncate(head + n);
        r
    }

    fn partial(body: &[u8], from: usize, extra: &str) -> Vec<u8> {
        let rest = &body[from..];
        let mut r = format!(
            "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {from}-{}/{}\r\n{extra}Connection: close\r\n\r\n",
            rest.len(),
            body.len() - 1,
            body.len()
        )
        .into_bytes();
        r.extend_from_slice(rest);
        r
    }

    fn range_from(head: &str) -> Option<usize> {
        head.lines()
            .find_map(|l| l.strip_prefix("range: bytes="))
            .and_then(|v| v.trim().trim_end_matches('-').parse().ok())
    }

    fn engine(dir: &std::path::Path) -> Arc<EgTrans> {
        EgTrans::for_tests(dir)
    }

    struct Quiet;
    impl SyncListener for Quiet {
        fn on_progress(&self, _: String, _: u64, _: u64) {}
    }

    /// Cancela al llegar a una fase o a un número de bytes descargados.
    struct CancelAt(Arc<CancelToken>, &'static str, u64);
    impl SyncListener for CancelAt {
        fn on_progress(&self, stage: String, done: u64, _: u64) {
            if stage == self.1 && done >= self.2 {
                self.0.cancel();
            }
        }
    }

    /// Guarda todos los avisos de progreso.
    struct Record(Arc<std::sync::Mutex<Vec<(String, u64, u64)>>>);
    impl SyncListener for Record {
        fn on_progress(&self, stage: String, done: u64, total: u64) {
            self.0.lock().unwrap().push((stage, done, total));
        }
    }

    /// Un feed con muchos viajes, para que la importación tarde varios bloques.
    fn gtfs_many_trips(n: usize) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let mut trips = String::from("route_id,service_id,trip_id\n");
            for i in 0..n {
                trips.push_str(&format!("R,S,T{i}\n"));
            }
            let files = [
                ("stops.txt", "stop_id,stop_name,stop_lat,stop_lon\nA,Nueva,36.7,-4.4\n".to_string()),
                ("routes.txt", "route_id,route_short_name,route_long_name,route_type\nR,1,Uno,1\n".into()),
                ("trips.txt", trips),
                ("stop_times.txt", "trip_id,arrival_time,departure_time,stop_id,stop_sequence\nT0,08:00:00,08:00:00,A,1\n".into()),
                (
                    "calendar.txt",
                    "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\nS,1,1,1,1,1,1,1,20200101,20991231\n".into(),
                ),
            ];
            for (name, body) in files {
                w.start_file(name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                w.write_all(body.as_bytes()).unwrap();
            }
            w.finish().unwrap();
        }
        buf.into_inner()
    }

    fn stop_name(e: &EgTrans) -> Option<String> {
        lock(&e.conn)
            .query_row(
                "SELECT name FROM stops WHERE feed = ?1 AND stop_id = 'A'",
                [FEED],
                |r| r.get(0),
            )
            .ok()
    }

    fn sync(
        e: &EgTrans,
        url: &str,
        listener: Box<dyn SyncListener>,
        cancel: Option<Arc<CancelToken>>,
    ) -> Result<ImportStats> {
        e.sync_from(FEED, url, &[], false, 3, listener.as_ref(), cancel.as_ref())
    }

    #[test]
    fn cancelled_download_keeps_old_data_and_the_partial() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let old = gtfs("Antigua");
        let (url, _) = server(1, move |_| ok(&old, ""));
        sync(&e, &url, Box::new(Quiet), None).unwrap();

        let new = gtfs("Nueva");
        let (url, _) = server(1, move |_| ok(&new, "ETag: \"v2\"\r\n"));
        let token = CancelToken::new();
        let r = sync(
            &e,
            &url,
            Box::new(CancelAt(Arc::clone(&token), "descargando", 300_000)),
            Some(Arc::clone(&token)),
        );
        assert!(matches!(r, Err(CoreError::Cancelled)), "{r:?}");
        assert_eq!(stop_name(&e).as_deref(), Some("Antigua"));
        let part = dir.path().join(format!("{FEED}.download"));
        assert!(
            part.metadata().unwrap().len() >= 300_000,
            "se conserva lo descargado"
        );
    }

    #[test]
    fn cancelled_import_rolls_back() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let old = gtfs("Antigua");
        let (url, _) = server(1, move |_| ok(&old, ""));
        sync(&e, &url, Box::new(Quiet), None).unwrap();

        let new = gtfs("Nueva");
        let body = new.clone();
        let (url, _) = server(2, move |_| ok(&body, ""));
        let token = CancelToken::new();
        let r = sync(
            &e,
            &url,
            Box::new(CancelAt(Arc::clone(&token), "viajes", 0)),
            Some(Arc::clone(&token)),
        );
        assert!(matches!(r, Err(CoreError::Cancelled)), "{r:?}");
        assert_eq!(stop_name(&e).as_deref(), Some("Antigua"));
        // Una importación cancelada no deja el fichero: la siguiente vuelve a bajarlo.
        assert!(!dir.path().join(format!("{FEED}.download")).exists());
        sync(&e, &url, Box::new(Quiet), None).unwrap();
        assert_eq!(stop_name(&e).as_deref(), Some("Nueva"));
    }

    #[test]
    fn a_cut_download_resumes_where_it_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let body = gtfs("Nueva");
        let half = body.len() / 2;
        let b = body.clone();
        let (url, heads) = server(2, move |h| match range_from(h) {
            Some(from) => partial(&b, from, "ETag: \"v1\"\r\n"),
            None => cut(&b, half, "ETag: \"v1\"\r\n"),
        });
        assert!(matches!(
            sync(&e, &url, Box::new(Quiet), None),
            Err(CoreError::Network { .. })
        ));
        sync(&e, &url, Box::new(Quiet), None).unwrap();
        assert_eq!(stop_name(&e).as_deref(), Some("Nueva"));
        let _first = heads.recv().unwrap();
        let second = heads.recv().unwrap();
        let from = range_from(&second).expect("la segunda petición pide un rango");
        assert!(from > 0 && from <= half, "{from}");
        assert!(second.contains("if-range: \"v1\""), "{second}");
        assert!(!dir.path().join(format!("{FEED}.download")).exists());
        assert!(!dir.path().join(format!("{FEED}.download.json")).exists());
    }

    #[test]
    fn a_server_that_ignores_the_range_starts_again() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let body = gtfs("Nueva");
        let b = body.clone();
        let calls = Arc::new(AtomicUsize::new(0));
        let c = Arc::clone(&calls);
        let (url, _) = server(2, move |_| {
            if c.fetch_add(1, Ordering::SeqCst) == 0 {
                cut(
                    &b,
                    b.len() / 2,
                    "Last-Modified: Sun, 13 Dec 2026 10:00:00 GMT\r\n",
                )
            } else {
                ok(&b, "Last-Modified: Sun, 13 Dec 2026 10:00:00 GMT\r\n")
            }
        });
        assert!(sync(&e, &url, Box::new(Quiet), None).is_err());
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        sync(&e, &url, Box::new(Record(Arc::clone(&seen))), None).unwrap();
        assert_eq!(stop_name(&e).as_deref(), Some("Nueva"));
        // Se escribe desde el principio: nunca se pasa del tamaño del fichero.
        let seen = seen.lock().unwrap();
        let len = body.len() as u64;
        assert!(
            seen.iter()
                .filter(|(s, ..)| s == "descargando")
                .all(|(_, done, total)| *done <= len && *total == len),
            "{:?}",
            seen.iter().rev().find(|(s, ..)| s == "descargando")
        );
    }

    #[test]
    fn a_wrong_content_range_is_not_appended() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let body = gtfs("Nueva");
        let b = body.clone();
        let calls = Arc::new(AtomicUsize::new(0));
        let c = Arc::clone(&calls);
        let (url, heads) = server(3, move |h| {
            match (c.fetch_add(1, Ordering::SeqCst), range_from(h)) {
                (0, _) => cut(&b, b.len() / 2, "ETag: \"v1\"\r\n"),
                // Dice que empieza en 10, no donde se pidió.
                (_, Some(_)) => partial(&b, 10, "ETag: \"v1\"\r\n"),
                (_, None) => ok(&b, "ETag: \"v1\"\r\n"),
            }
        });
        assert!(sync(&e, &url, Box::new(Quiet), None).is_err());
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        sync(&e, &url, Box::new(Record(Arc::clone(&seen))), None).unwrap();
        assert_eq!(stop_name(&e).as_deref(), Some("Nueva"));
        // Se importa una sola vez: no se añadió el trozo equivocado.
        let imports = seen
            .lock()
            .unwrap()
            .iter()
            .filter(|(s, ..)| s == "calendario")
            .count();
        assert_eq!(imports, 1);
        heads.recv().unwrap();
        heads.recv().unwrap();
        let third = heads.recv().unwrap();
        assert!(
            range_from(&third).is_none(),
            "se vuelve a pedir entero: {third}"
        );
    }

    #[test]
    fn a_corrupt_resumed_zip_is_downloaded_again_once() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let old = gtfs("Vieja");
        let new = gtfs("Nueva");
        let calls = Arc::new(AtomicUsize::new(0));
        let c = Arc::clone(&calls);
        // Sin ETag ni Last-Modified: la fuente cambia el fichero entre medias.
        let (url, _) = server(3, move |h| {
            match (c.fetch_add(1, Ordering::SeqCst), range_from(h)) {
                (0, _) => cut(&old, old.len() / 2, ""),
                (_, Some(from)) => partial(&new, from, ""),
                (_, None) => ok(&new, ""),
            }
        });
        assert!(sync(&e, &url, Box::new(Quiet), None).is_err());
        sync(&e, &url, Box::new(Quiet), None).unwrap();
        assert_eq!(stop_name(&e).as_deref(), Some("Nueva"));
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn stale_or_foreign_partials_are_discarded() {
        let dir = tempfile::tempdir().unwrap();
        let part = dir.path().join(format!("{FEED}.download"));
        let meta = dir.path().join(format!("{FEED}.download.json"));
        std::fs::write(&part, b"basura").unwrap();
        std::fs::write(
            &meta,
            r#"{"url":"http://otra/","etag":null,"last_modified":null,"saved_at":0}"#,
        )
        .unwrap();
        // Un parcial caducado se borra al arrancar.
        let e = engine(dir.path());
        assert!(!part.exists() && !meta.exists());
        // Un parcial de otra URL no se continúa.
        std::fs::write(&part, b"basura").unwrap();
        std::fs::write(
            &meta,
            format!(
                r#"{{"url":"http://otra/","etag":null,"last_modified":null,"saved_at":{}}}"#,
                now()
            ),
        )
        .unwrap();
        let body = gtfs("Nueva");
        let (url, heads) = server(1, move |_| ok(&body, ""));
        sync(&e, &url, Box::new(Quiet), None).unwrap();
        assert!(range_from(&heads.recv().unwrap()).is_none());
    }

    #[test]
    fn partial_metadata_has_no_key() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let body = gtfs("Nueva");
        let (url, _) = server(1, move |_| cut(&body, body.len() / 2, "ETag: \"v1\"\r\n"));
        let r = e.sync_from(
            FEED,
            &url,
            &[("ApiKey", "CLAVE-SECRETA")],
            false,
            3,
            &Quiet,
            None,
        );
        assert!(r.is_err());
        let meta =
            std::fs::read_to_string(dir.path().join(format!("{FEED}.download.json"))).unwrap();
        assert!(
            !meta.contains("CLAVE-SECRETA") && meta.contains("v1"),
            "{meta}"
        );
    }

    #[test]
    fn delete_feed_removes_the_partial() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let part = dir.path().join(format!("{FEED}.download"));
        std::fs::write(&part, b"x").unwrap();
        std::fs::write(dir.path().join(format!("{FEED}.download.json")), "{}").unwrap();
        e.delete_feed(FEED.into()).unwrap();
        assert!(!part.exists());
    }

    #[test]
    fn feed_info_reports_skipped_rows() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        lock(&e.conn)
            .execute(
                "INSERT INTO feeds(feed, imported_at, window_start, window_end, skipped_rows) VALUES (?1, 1, 20260101, 20260102, 7)",
                [FEED],
            )
            .unwrap();
        let info = e
            .feeds()
            .unwrap()
            .into_iter()
            .find(|f| f.id == FEED)
            .unwrap();
        assert_eq!(info.skipped_rows, 7);
    }

    #[test]
    fn the_token_cancels() {
        let t = CancelToken::new();
        assert!(!t.is_cancelled());
        t.cancel();
        assert!(t.is_cancelled());
    }

    #[test]
    fn a_long_import_is_cancelled_between_rows() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let body = gtfs_many_trips(10_000);
        let (url, _) = server(1, move |_| ok(&body, ""));
        let token = CancelToken::new();
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        struct Both(Record, CancelAt);
        impl SyncListener for Both {
            fn on_progress(&self, stage: String, done: u64, total: u64) {
                self.1.on_progress(stage.clone(), done, total);
                self.0.on_progress(stage, done, total);
            }
        }
        let r = sync(
            &e,
            &url,
            Box::new(Both(
                Record(Arc::clone(&seen)),
                CancelAt(Arc::clone(&token), "viajes", 0),
            )),
            Some(Arc::clone(&token)),
        );
        assert!(matches!(r, Err(CoreError::Cancelled)), "{r:?}");
        // Se paró dentro de los viajes, sin llegar a los horarios.
        assert!(
            !seen.lock().unwrap().iter().any(|(s, ..)| s == "horarios"),
            "no se paró hasta el final"
        );
        assert_eq!(stop_name(&e), None);
    }

    #[test]
    fn downloads_ask_for_the_file_without_compression() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let body = gtfs("Nueva");
        let (url, heads) = server(1, move |_| ok(&body, ""));
        sync(&e, &url, Box::new(Quiet), None).unwrap();
        // Los rangos cuentan bytes tal como los envía la fuente: sin gzip.
        let h = heads.recv().unwrap();
        assert!(h.contains("accept-encoding: identity"), "{h}");
    }

    #[test]
    fn resuming_does_not_extend_the_partial_life() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let body = gtfs("Nueva");
        let b = body.clone();
        let (url, _) = server(1, move |h| match range_from(h) {
            // El trozo pedido, que se vuelve a cortar.
            Some(from) => {
                let mut r = partial(&b, from, "");
                r.truncate(r.len() - (b.len() - from) + 10);
                r
            }
            None => unreachable!(),
        });
        let part = dir.path().join(format!("{FEED}.download"));
        let meta = dir.path().join(format!("{FEED}.download.json"));
        std::fs::write(&part, &body[..1000]).unwrap();
        let first = now() - 3600;
        std::fs::write(
            &meta,
            format!(r#"{{"url":"{url}","etag":null,"last_modified":null,"saved_at":{first}}}"#),
        )
        .unwrap();
        let r = sync(&e, &url, Box::new(Quiet), None);
        assert!(matches!(r, Err(CoreError::Network { .. })), "{r:?}");
        let m: PartialMeta = serde_json::from_slice(&std::fs::read(&meta).unwrap()).unwrap();
        assert_eq!(
            m.saved_at, first,
            "caduca un día después del primer intento"
        );
    }

    #[test]
    fn a_cancel_during_a_stalled_read_is_reported_as_cancelled() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut b = [0u8; 4096];
            let _ = std::io::Read::read(&mut s, &mut b);
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\nPK")
                .unwrap();
            std::thread::sleep(Duration::from_secs(30));
        });
        let token = CancelToken::new();
        let t2 = Arc::clone(&token);
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            t2.cancel();
        });
        let r = sync(
            &e,
            &format!("http://127.0.0.1:{port}/x"),
            Box::new(Quiet),
            Some(token),
        );
        assert!(matches!(r, Err(CoreError::Cancelled)), "{r:?}");
    }

    #[test]
    fn unexpected_statuses_are_not_saved_as_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        // Un 206 a una petición sin rango.
        let body = gtfs("Nueva");
        let b = body.clone();
        let (url, _) = server(1, move |_| partial(&b, 100, ""));
        let r = sync(&e, &url, Box::new(Quiet), None);
        assert!(matches!(r, Err(CoreError::Network { .. })), "{r:?}");
        // Un 304 al continuar no vacía lo ya descargado.
        let part = dir.path().join(format!("{FEED}.download"));
        std::fs::write(&part, &body[..1000]).unwrap();
        let (url, _) = server(1, |_| {
            b"HTTP/1.1 304 Not Modified\r\nConnection: close\r\n\r\n".to_vec()
        });
        std::fs::write(
            dir.path().join(format!("{FEED}.download.json")),
            format!(
                r#"{{"url":"{url}","etag":"\"v1\"","last_modified":null,"saved_at":{}}}"#,
                now()
            ),
        )
        .unwrap();
        let r = sync(&e, &url, Box::new(Quiet), None);
        assert!(matches!(r, Err(CoreError::Network { .. })), "{r:?}");
        assert_eq!(part.metadata().unwrap().len(), 1000);
    }

    #[test]
    fn a_huge_content_length_does_not_overflow() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let body = gtfs("Nueva");
        let (url, _) = server(1, |_| {
            b"HTTP/1.1 206 Partial Content\r\nContent-Length: 18446744073709551615\r\nContent-Range: bytes 1000-2000/2001\r\nConnection: close\r\n\r\nxx".to_vec()
        });
        std::fs::write(dir.path().join(format!("{FEED}.download")), &body[..1000]).unwrap();
        std::fs::write(
            dir.path().join(format!("{FEED}.download.json")),
            format!(
                r#"{{"url":"{url}","etag":null,"last_modified":null,"saved_at":{}}}"#,
                now()
            ),
        )
        .unwrap();
        assert!(sync(&e, &url, Box::new(Quiet), None).is_err());
    }

    #[test]
    fn a_tampered_validator_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let body = gtfs("Nueva");
        let (url, heads) = server(1, move |_| ok(&body, ""));
        std::fs::write(dir.path().join(format!("{FEED}.download")), b"PK").unwrap();
        std::fs::write(
            dir.path().join(format!("{FEED}.download.json")),
            format!(
                r#"{{"url":"{url}","etag":"\"a\"\r\nX: y","last_modified":null,"saved_at":{}}}"#,
                now()
            ),
        )
        .unwrap();
        sync(&e, &url, Box::new(Quiet), None).unwrap();
        assert!(range_from(&heads.recv().unwrap()).is_none());
    }

    #[test]
    fn delete_feed_does_not_touch_files_of_unknown_feeds() {
        let dir = tempfile::tempdir().unwrap();
        let inner = dir.path().join("datos");
        std::fs::create_dir(&inner).unwrap();
        let e = engine(&inner);
        let outside = dir.path().join("x.download");
        std::fs::write(&outside, b"x").unwrap();
        let _ = e.delete_feed("../x".into());
        assert!(outside.exists());
    }

    #[test]
    fn a_failed_delete_does_not_leave_the_transaction_open() {
        let dir = tempfile::tempdir().unwrap();
        let e = EgTrans::new(dir.path().to_string_lossy().into_owned()).unwrap();
        lock(&e.conn)
            .execute_batch(
                "CREATE TEMP TRIGGER falla BEFORE DELETE ON stops
                 BEGIN SELECT RAISE(ABORT, 'disco lleno'); END;
                 INSERT INTO stops(feed, stop_id, name, norm) VALUES ('f', 'A', 'A', 'a');",
            )
            .unwrap();
        assert!(e.delete_feed("f".into()).is_err());
        assert!(
            lock(&e.conn).is_autocommit(),
            "la conexión se quedó dentro de la transacción"
        );
    }

    fn status(code: &str) -> Vec<u8> {
        format!("HTTP/1.1 {code}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").into_bytes()
    }

    fn with_mirror(e: &EgTrans, url: &str, mirror: &str) -> Result<ImportStats> {
        e.sync_or_mirror(FEED, url, Some(mirror), &[], 3, &Quiet, None)
    }

    fn info(e: &EgTrans) -> FeedInfo {
        e.feeds()
            .unwrap()
            .into_iter()
            .find(|f| f.id == FEED)
            .unwrap()
    }

    #[test]
    fn a_withdrawn_source_falls_back_to_the_mirror() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let (gone, _) = server(1, |_| status("403 Forbidden"));
        let (mirror, _) = server(1, |_| ok(&gtfs("Copia"), ""));
        with_mirror(&e, &gone, &mirror).unwrap();
        assert_eq!(stop_name(&e).as_deref(), Some("Copia"));
        assert!(info(&e).from_mirror);
        // Si la fuente oficial vuelve, manda ella y se quita la marca.
        let (back, _) = server(1, |_| ok(&gtfs("Oficial"), ""));
        with_mirror(&e, &back, "http://127.0.0.1:1/").unwrap();
        assert_eq!(stop_name(&e).as_deref(), Some("Oficial"));
        assert!(!info(&e).from_mirror);
    }

    #[test]
    fn the_mirror_never_replaces_official_data_still_in_use() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let (good, _) = server(1, |_| ok(&gtfs("Oficial"), ""));
        with_mirror(&e, &good, "http://127.0.0.1:1/").unwrap();
        let (down, _) = server(1, |_| status("503 Service Unavailable"));
        let (mirror, asked) = server(1, |_| ok(&gtfs("Copia"), ""));
        assert!(matches!(
            with_mirror(&e, &down, &mirror),
            Err(CoreError::Network { .. })
        ));
        assert!(asked.try_recv().is_err(), "no se pide la copia");
        assert_eq!(stop_name(&e).as_deref(), Some("Oficial"));
        // Cuando esos horarios se acaban, sí.
        lock(&e.conn)
            .execute("UPDATE feeds SET window_end = 20200101", [])
            .unwrap();
        let (down, _) = server(1, |_| status("503 Service Unavailable"));
        with_mirror(&e, &down, &mirror).unwrap();
        assert_eq!(stop_name(&e).as_deref(), Some("Copia"));
    }

    #[test]
    fn if_the_mirror_fails_too_the_error_is_about_the_source() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let (gone, _) = server(1, |_| status("403 Forbidden"));
        let (mirror, _) = server(1, |_| status("500 Error"));
        let r = with_mirror(&e, &gone, &mirror);
        assert!(
            matches!(&r, Err(CoreError::Auth { msg }) if msg.contains("ya no permite") && !msg.contains("clave")),
            "{r:?}"
        );
    }

    #[test]
    fn missing_positions_are_not_an_empty_network() {
        let dir = tempfile::tempdir().unwrap();
        let e = engine(dir.path());
        let n = RailNetwork::Cercanias;
        let updates = || {
            server(1, |_| {
                ok(br#"{"header":{"timestamp":"1"},"entity":[]}"#, "")
            })
            .0
        };
        let positions = |body: &'static [u8]| {
            let (u, _) = server(1, move |_| ok(body, ""));
            u.replace("gtfs.zip", "vehicle_positions.json")
        };
        let down = "http://127.0.0.1:1/vehicle_positions.json";
        // Nunca se han tenido posiciones: error, no «ningún tren».
        let s = e.snapshot_from(n, &[&updates(), down], true).unwrap();
        assert!(matches!(
            require_positions(&s),
            Err(CoreError::Network { .. })
        ));
        // Con posiciones, se usan; si fallan luego, valen las recientes.
        let one = br#"{"entity":[{"id":"1","vehicle":{"trip":{"tripId":"T"},"position":{"latitude":40.0,"longitude":-3.0}}}]}"#;
        let s = e
            .snapshot_from(n, &[&updates(), &positions(one)], true)
            .unwrap();
        assert_eq!(s.vehicles.len(), 1);
        let s = e.snapshot_from(n, &[&updates(), down], true).unwrap();
        assert_eq!(s.vehicles.len(), 1);
        require_positions(&s).unwrap();
        // Una lista vacía de verdad no es un error.
        let s = e
            .snapshot_from(n, &[&updates(), &positions(br#"{"entity":[]}"#)], true)
            .unwrap();
        assert!(s.vehicles.is_empty());
        require_positions(&s).unwrap();
    }
}
