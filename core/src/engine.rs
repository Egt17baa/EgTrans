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
/// Estaciones de metro de TMB (GeoJSON de unos cientos de KB).
const TMB_STATIONS_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);
const TMB_STATIONS_MAX_BYTES: u64 = 4 * 1024 * 1024;
use crate::emt::{self, BusArrival, EmtCredentials, TokenCache};
use crate::error::{CoreError, Result};
use crate::fgv;
use crate::http::Http;
use crate::import::{self, ImportStats};
use crate::itineraries;
use crate::model::*;
use crate::queries;
use crate::realtime::{self, RtSnapshot};
use crate::timeutil::{date_to_int, local_date, now_epoch};
use crate::tmb::{self, TmbCredentials, TmbStation};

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
    /// Estaciones de metro de TMB con su código de tiempo real.
    tmb_stations: Vec<TmbStation>,
}

#[derive(uniffi::Object)]
pub struct EgTrans {
    data_dir: PathBuf,
    conn: Mutex<Connection>,
    http: Http,
    rt: Mutex<HashMap<RailNetwork, RtSnapshot>>,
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

    /// Instantánea de tiempo real; ante un fallo de red devuelve la última
    /// buena (si la hay) para no dejar la pantalla vacía.
    fn snapshot(&self, network: RailNetwork, force: bool) -> Result<RtSnapshot> {
        let t = now();
        if !force {
            if let Some(s) = lock(&self.rt).get(&network) {
                if t - s.fetched_at < RT_TTL {
                    return Ok(s.clone());
                }
            }
        }
        let mut snap = RtSnapshot {
            fetched_at: t,
            ..Default::default()
        };
        let mut last_err = None;
        let mut ok = 0;
        for url in network.urls() {
            match self
                .http
                .get_string(url, Duration::from_secs(25))
                .and_then(|b| realtime::parse(&b))
            {
                Ok(msg) => {
                    snap.merge(msg);
                    ok += 1;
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
                return Ok(old.clone());
            }
            return Err(last_err.unwrap_or_else(|| CoreError::data("sin datos")));
        }
        lock(&self.rt).insert(network, snap.clone());
        Ok(snap)
    }

    fn import_file(
        &self,
        feed_id: &str,
        path: &std::path::Path,
        days_ahead: u32,
        listener: &dyn SyncListener,
        keep: &Keep,
    ) -> Result<ImportStats> {
        let def = catalog::find(feed_id)
            .ok_or_else(|| CoreError::not_found(format!("feed {feed_id}")))?;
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
                itineraries::store_in(tx, feed_id, &keep.itineraries.0, &keep.itineraries.1)?;
                tmb::store_in(tx, feed_id, &keep.tmb_stations)
            },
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

    /// Estaciones de TMB que se guardarán con la importación: las descargadas ahora
    /// o, si no se puede (sin claves o sin red), las ya guardadas.
    fn tmb_stations_to_keep(
        &self,
        feed_id: &str,
        credentials: Option<&TmbCredentials>,
        listener: &dyn SyncListener,
    ) -> Vec<TmbStation> {
        if feed_id != tmb::FEED {
            return Vec::new();
        }
        let previous = tmb::load(&lock(&self.conn), feed_id).unwrap_or_default();
        let Some(url) = credentials.and_then(|c| tmb::stations_url(c).ok()) else {
            return previous;
        };
        listener.on_progress("estaciones".into(), 0, 1);
        match self
            .http
            .get_json_bounded(url.as_str(), TMB_STATIONS_TIMEOUT, TMB_STATIONS_MAX_BYTES)
            .map(|v| tmb::parse_stations(&v))
        {
            Ok(got) if !got.is_empty() => got,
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
        let conn = crate::db::open(&data_dir.join("egtrans.sqlite"))?;
        Ok(Arc::new(Self {
            data_dir,
            conn: Mutex::new(conn),
            http: Http::with_roots(system_roots),
            rt: Mutex::new(HashMap::new()),
            emt_token: Mutex::new(TokenCache::default()),
            crtm: Mutex::new(crtm::CrtmCache::default()),
        }))
    }

    /// Catálogo de fuentes con su estado de descarga.
    pub fn feeds(&self) -> Result<Vec<FeedInfo>> {
        let conn = lock(&self.conn);
        let mut st =
            conn.prepare("SELECT imported_at, approx_calendar FROM feeds WHERE feed = ?1")?;
        catalog::FEEDS
            .iter()
            .map(|f| {
                let mut info = f.info();
                if let Ok((at, approx)) =
                    st.query_row([f.id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?)))
                {
                    info.installed = true;
                    info.imported_at = Some(at);
                    info.approximate_calendar = approx;
                }
                Ok(info)
            })
            .collect()
    }

    /// Descarga e importa un feed. Operación larga: llamar fuera del hilo principal.
    /// `tmb_credentials`: claves del usuario en developer.tmb.cat (solo para TMB).
    pub fn sync_feed(
        &self,
        feed_id: String,
        nap_api_key: Option<String>,
        tmb_credentials: Option<TmbCredentials>,
        days_ahead: u32,
        listener: Box<dyn SyncListener>,
    ) -> Result<ImportStats> {
        let tmb_credentials = tmb_credentials.map(Zeroizing::new);
        let def = catalog::find(&feed_id)
            .ok_or_else(|| CoreError::not_found(format!("feed {feed_id}")))?;
        let key = nap_api_key
            .map(Zeroizing::new)
            .filter(|k| !k.trim().is_empty());
        if def.requires_nap_key && key.is_none() {
            return Err(CoreError::Auth {
                msg: "este feed requiere una clave gratuita del Punto de Acceso Nacional (nap.transportes.gob.es)".into(),
            });
        }
        // TMB pide las claves en la URL: se comprueban antes de tocar la red.
        let url: Zeroizing<String> = if def.requires_tmb_key {
            let c = tmb_credentials.as_deref().ok_or_else(|| CoreError::Auth {
                msg: "el Metro de Barcelona necesita el app_id y la app_key de tu aplicación de developer.tmb.cat (Ajustes → Datos)".into(),
            })?;
            tmb::gtfs_url(c)?
        } else {
            Zeroizing::new(def.url.to_string())
        };
        let redact = |e: CoreError| match tmb_credentials.as_deref() {
            Some(c) => tmb::redact(e, c),
            None => e,
        };
        let tmp = self.data_dir.join(format!("{feed_id}.download"));
        {
            let mut out = BufWriter::new(File::create(&tmp)?);
            let headers: Vec<(&str, &str)> = match (&key, def.requires_nap_key) {
                (Some(k), true) => vec![("ApiKey", k.as_str())],
                _ => vec![],
            };
            let res = self
                .http
                .download(url.as_str(), &headers, &mut out, |done, total| {
                    listener.on_progress("descargando".into(), done, total)
                });
            if let Err(e) = res {
                drop(out);
                let _ = std::fs::remove_file(&tmp);
                return Err(redact(e));
            }
        }
        let keep = Keep {
            itineraries: self.itineraries_to_keep(&feed_id, true, listener.as_ref()),
            tmb_stations: self.tmb_stations_to_keep(
                &feed_id,
                tmb_credentials.as_deref(),
                listener.as_ref(),
            ),
        };
        let res = self
            .import_file(&feed_id, &tmp, days_ahead, listener.as_ref(), &keep)
            .map_err(redact);
        let _ = std::fs::remove_file(&tmp);
        if res.is_ok() && feed_id == itineraries::METRO_FEED {
            // Primera descarga de Metro o una línea que acaba de quedarse sin viajes:
            // aún no tiene recorrido. Un fallo aquí no estropea la actualización.
            let fetch = |url: &str| {
                self.http
                    .get_json_bounded(url, ITINERARY_TIMEOUT, ITINERARY_MAX_BYTES)
            };
            let _ = crate::db::open(&self.db_path())
                .and_then(|conn| itineraries::refresh(&conn, &feed_id, keep.itineraries, &fetch));
        }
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
    ) -> Result<ImportStats> {
        // Sin red: se conserva lo guardado (recorridos de Metro, estaciones de TMB).
        let keep = Keep {
            itineraries: self.itineraries_to_keep(&feed_id, false, listener.as_ref()),
            tmb_stations: self.tmb_stations_to_keep(&feed_id, None, listener.as_ref()),
        };
        let res = self.import_file(
            &feed_id,
            std::path::Path::new(&path),
            days_ahead,
            listener.as_ref(),
            &keep,
        );
        listener.on_progress("listo".into(), 1, 1);
        res
    }

    pub fn delete_feed(&self, feed_id: String) -> Result<()> {
        let conn = lock(&self.conn);
        conn.execute_batch("BEGIN")?;
        crate::db::delete_feed(&conn, &feed_id)?;
        conn.execute_batch("COMMIT")?;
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
    /// lugar («Sol» junta la de Cercanías y la de Metro).
    pub fn search_places(
        &self,
        query: String,
        limit: u32,
    ) -> Result<Vec<crate::planner::PlaceHit>> {
        crate::planner::search_places(&lock(&self.conn), &query, limit)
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
    ) -> Result<Vec<crate::planner::Journey>> {
        crate::planner::plan(
            &lock(&self.conn),
            &origin,
            &destination,
            time,
            arrive_by,
            max_results,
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
            rt.as_ref(),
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
            rt.as_ref(),
        )
    }

    /// Trenes de Renfe circulando ahora mismo.
    pub fn live_trains(&self, network: RailNetwork, force_refresh: bool) -> Result<Vec<LiveTrain>> {
        let snap = self.snapshot(network, force_refresh)?;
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
    /// Metrovalencia o TMB (con las claves del usuario). Misma caché y mismos
    /// límites que [`Self::crtm_arrivals`]; si no responde, error (nunca una
    /// previsión vieja como si fuera actual).
    pub fn live_arrivals(
        &self,
        feed_id: String,
        stop_id: String,
        force: bool,
        tmb_credentials: Option<TmbCredentials>,
    ) -> Result<Vec<CrtmArrival>> {
        let tmb_credentials = tmb_credentials.map(Zeroizing::new);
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
            RealtimeKind::Tmb => {
                let c = tmb_credentials.as_deref().ok_or_else(|| CoreError::Auth {
                    msg: "pon tu app_id y app_key de developer.tmb.cat en Ajustes → Datos".into(),
                })?;
                tmb::auth_query(c)?;
                let codes = tmb::station_codes(&lock(&self.conn), &feed_id, &stop_id)?;
                if codes.is_empty() {
                    return Err(CoreError::data("esta parada no tiene tiempo real de TMB"));
                }
                let t = now();
                let mut lists = vec![];
                let mut last_err = None;
                for code in &codes {
                    let res = tmb::arrivals_url(code, c).and_then(|url| {
                        self.cached_live(&format!("tmb:{code}"), t, force, "TMB", || {
                            self.http
                                .get_json_bounded(url.as_str(), CRTM_TIMEOUT, CRTM_MAX_BYTES)
                                .map(|v| tmb::parse_arrivals(&v, t))
                                .map_err(tmb::live_error)
                        })
                    });
                    match res {
                        Ok(list) => lists.push(list),
                        Err(e) => last_err = Some(tmb::redact(e, c)),
                    }
                }
                match last_err {
                    Some(e) if lists.is_empty() => Err(e),
                    _ => Ok(crtm::merge_arrivals(lists)),
                }
            }
            _ => Err(CoreError::data("esta red no tiene tiempo real")),
        }
    }

    /// Comprueba las claves de TMB pidiendo la lista de estaciones de metro.
    pub fn tmb_check_credentials(&self, credentials: TmbCredentials) -> Result<()> {
        let c = Zeroizing::new(credentials);
        let url = tmb::stations_url(&c)?;
        let v = self
            .http
            .get_json_bounded(url.as_str(), TMB_STATIONS_TIMEOUT, TMB_STATIONS_MAX_BYTES)
            .map_err(|e| tmb::redact(e, &c))?;
        if tmb::parse_stations(&v).is_empty() {
            return Err(CoreError::data("TMB no ha devuelto estaciones de metro"));
        }
        Ok(())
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

    fn emt_token(&self, c: &EmtCredentials, force: bool) -> Result<String> {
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
