//! Importación en streaming de un ZIP GTFS a SQLite.
//!
//! Los feeds de Renfe Cercanías superan los 270 MB descomprimidos, así que se
//! leen fila a fila y solo se guardan los viajes que circulan dentro de la
//! ventana de días pedida.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek};
use std::rc::Rc;
use std::sync::Arc;

use rusqlite::{Connection, params};

use crate::cancel::{self, CancelToken};
use crate::error::{CoreError, Result};
use crate::text::{normalize, pretty_name};
use crate::timeutil::{
    Date, add_days, date_to_int, now_epoch, parse_gtfs_date, parse_gtfs_time, weekday_index,
};

/// Avisos de progreso de la importación.
pub trait Progress {
    fn report(&self, stage: &str, done: u64, total: u64);
}

impl<F: Fn(&str, u64, u64)> Progress for F {
    fn report(&self, stage: &str, done: u64, total: u64) {
        self(stage, done, total)
    }
}

#[derive(Debug, Clone, Default, uniffi::Record)]
pub struct ImportStats {
    pub stops: u64,
    pub routes: u64,
    pub trips: u64,
    pub stop_times: u64,
    pub approximate_calendar: bool,
    /// Filas de la fuente que no se han importado por no ser válidas.
    pub skipped_rows: u64,
}

/// Límites frente a feeds manipulados. Los feeds reales quedan muy por debajo:
/// filas de menos de 400 bytes, nombres de menos de 100 caracteres y ficheros
/// de menos de 300 MB.
const MAX_RECORD_BYTES: u64 = 256 * 1024;
const MAX_FIELD_BYTES: usize = 16 * 1024;
/// Identificadores (paradas, líneas, viajes, servicios): los reales miden menos
/// de 64 bytes. Uno más largo deja la fila fuera.
const MAX_ID_BYTES: usize = 255;
const ID_COLUMNS: [&str; 6] = [
    "stop_id",
    "parent_station",
    "route_id",
    "trip_id",
    "service_id",
    "agency_id",
];
const MAX_ENTRY_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Bytes descomprimidos de todo el zip.
const MAX_ZIP_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const CSV_BUFFER: usize = 64 * 1024;
/// Largo máximo de los nombres que se guardan (paradas, líneas, destinos).
pub(crate) const MAX_NAME_CHARS: usize = 200;

/// Límite frente a feeds manipulados, con su mensaje para el usuario.
#[derive(Debug)]
pub(crate) struct FeedLimit(pub &'static str);

impl std::fmt::Display for FeedLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for FeedLimit {}

/// Estado compartido por todos los ficheros de una importación.
#[derive(Default)]
struct Shared {
    /// Bytes descomprimidos leídos de todo el zip.
    zip_read: Cell<u64>,
    /// Filas que se han dejado fuera por no ser válidas.
    skipped: Cell<u64>,
    /// Filas leídas, para mirar la cancelación de vez en cuando.
    rows: Cell<u64>,
    cancel: Option<Arc<CancelToken>>,
}

impl Shared {
    fn skip(&self) {
        self.skipped.set(self.skipped.get() + 1);
    }
}

/// Cada cuántas filas se mira si se ha cancelado.
const CANCEL_EVERY: u64 = 4096;

/// Lector que corta un fichero del zip demasiado grande o una fila demasiado
/// larga antes de que el lector CSV la acumule en memoria.
struct Guarded<R> {
    inner: R,
    /// Bytes leídos desde la última fila completa.
    since_record: Rc<Cell<u64>>,
    /// Bytes descomprimidos leídos en total de este fichero.
    total: u64,
    shared: Rc<Shared>,
    entry_limit: u64,
    zip_limit: u64,
}

impl<R: Read> Read for Guarded<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.total += n as u64;
        let since = self.since_record.get() + n as u64;
        self.since_record.set(since);
        let zip_read = self.shared.zip_read.get() + n as u64;
        self.shared.zip_read.set(zip_read);
        if self.total > self.entry_limit || zip_read > self.zip_limit {
            return Err(std::io::Error::other(FeedLimit(
                "el feed es demasiado grande",
            )));
        }
        if since > MAX_RECORD_BYTES + CSV_BUFFER as u64 {
            return Err(std::io::Error::other(FeedLimit(
                "una fila del feed es demasiado larga",
            )));
        }
        Ok(n)
    }
}

/// Lector CSV con acceso a columnas por nombre (tolera BOM y espacios).
struct Table<R: Read> {
    rdr: csv::Reader<Guarded<R>>,
    cols: HashMap<String, usize>,
    rec: csv::StringRecord,
    since_record: Rc<Cell<u64>>,
    shared: Rc<Shared>,
    /// Columnas con identificadores.
    ids: Vec<usize>,
}

impl<R: Read> Table<R> {
    fn new(r: R, shared: &Rc<Shared>) -> Result<Self> {
        let since_record = Rc::new(Cell::new(0));
        let guarded = Guarded {
            inner: r,
            since_record: Rc::clone(&since_record),
            total: 0,
            shared: Rc::clone(shared),
            entry_limit: MAX_ENTRY_BYTES,
            zip_limit: MAX_ZIP_BYTES,
        };
        let mut rdr = csv::ReaderBuilder::new()
            .flexible(true)
            .trim(csv::Trim::All)
            .buffer_capacity(CSV_BUFFER)
            .from_reader(guarded);
        let cols: HashMap<String, usize> = rdr
            .headers()?
            .iter()
            .enumerate()
            .map(|(i, h)| (h.trim_start_matches('\u{feff}').trim().to_string(), i))
            .collect();
        since_record.set(0);
        let ids = ID_COLUMNS
            .iter()
            .filter_map(|c| cols.get(*c).copied())
            .collect();
        Ok(Self {
            rdr,
            cols,
            rec: csv::StringRecord::new(),
            since_record,
            shared: Rc::clone(shared),
            ids,
        })
    }

    /// Siguiente fila; se saltan las que traen un campo o un identificador
    /// absurdamente largo.
    fn next(&mut self) -> Result<bool> {
        loop {
            if !self.rdr.read_record(&mut self.rec)? {
                return Ok(false);
            }
            self.since_record.set(0);
            let rows = self.shared.rows.get() + 1;
            self.shared.rows.set(rows);
            if rows % CANCEL_EVERY == 0 {
                cancel::check(self.shared.cancel.as_ref())?;
            }
            let fields_ok = self.rec.iter().all(|f| f.len() <= MAX_FIELD_BYTES);
            let ids_ok = self
                .ids
                .iter()
                .all(|&i| self.rec.get(i).is_none_or(|f| f.len() <= MAX_ID_BYTES));
            if fields_ok && ids_ok {
                return Ok(true);
            }
            self.shared.skip();
        }
    }

    /// Bytes descomprimidos leídos hasta ahora.
    fn bytes_read(&self) -> u64 {
        self.rdr.get_ref().total
    }

    fn idx(&self, name: &str) -> Option<usize> {
        self.cols.get(name).copied()
    }

    fn get(&self, idx: Option<usize>) -> &str {
        idx.and_then(|i| self.rec.get(i)).unwrap_or("").trim()
    }

    /// Nombre para mostrar, recortado a [`MAX_NAME_CHARS`].
    fn name(&self, idx: Option<usize>) -> String {
        cut(pretty_name(self.get(idx)))
    }
}

/// Recorta un texto a [`MAX_NAME_CHARS`] caracteres.
fn cut(mut s: String) -> String {
    if let Some((i, _)) = s.char_indices().nth(MAX_NAME_CHARS) {
        s.truncate(i);
        s.truncate(s.trim_end().len());
    }
    s
}

fn open_entry<'a, R: Read + Seek>(
    zip: &'a mut zip::ZipArchive<R>,
    name: &str,
) -> Result<Option<zip::read::ZipFile<'a, R>>> {
    // Algunos feeds guardan los ficheros dentro de una carpeta.
    let suffix = format!("/{name}");
    let found = zip
        .file_names()
        .filter_map(|n| n.ok().map(|c| c.into_owned()))
        .find(|n| n == name || n.ends_with(&suffix));
    match found {
        Some(n) => Ok(Some(zip.by_name(&n)?)),
        None => Ok(None),
    }
}

fn opt(s: &str) -> Option<&str> {
    if s.is_empty() { None } else { Some(s) }
}

/// Filas máximas de `calendar.txt` y de `calendar_dates.txt`. Los feeds reales
/// tienen unos pocos miles.
pub(crate) const MAX_PERIODS: usize = 100_000;
pub(crate) const MAX_EXCEPTIONS: usize = 2_000_000;
/// Pares (servicio, día) que se guardan: los feeds reales, unos 100 000.
pub(crate) const MAX_SERVICE_DAYS: usize = 1_000_000;
/// Días de horarios que se importan como mucho (la app ofrece hasta 14).
pub(crate) const MAX_DAYS_AHEAD: u32 = 60;

/// Calendario del feed con los servicios numerados.
#[derive(Default)]
struct Calendar {
    ids: Vec<String>,
    /// (servicio, días de la semana, desde, hasta) de `calendar.txt`.
    periods: Vec<(u32, [bool; 7], Date, Date)>,
    /// Fecha → servicio → se añade, de `calendar_dates.txt`. Si un servicio se
    /// repite en una fecha, manda la última fila, como al aplicarlas en orden.
    exceptions: HashMap<i64, HashMap<u32, bool>>,
    first: Option<Date>,
    last: Option<Date>,
}

impl Calendar {
    fn intern(&mut self, index: &mut HashMap<String, u32>, id: &str) -> u32 {
        if let Some(&n) = index.get(id) {
            return n;
        }
        let n = self.ids.len() as u32;
        self.ids.push(id.to_string());
        index.insert(id.to_string(), n);
        n
    }

    fn widen(&mut self, from: Date, to: Date) {
        self.first = Some(self.first.map_or(from, |f| f.min(from)));
        self.last = Some(self.last.map_or(to, |l| l.max(to)));
    }

    /// Servicios que circulan el día `d`, ordenados.
    fn on(&self, d: Date) -> Vec<u32> {
        let wd = weekday_index(d);
        let ex = self.exceptions.get(&date_to_int(d));
        let mut set: Vec<u32> = self
            .periods
            .iter()
            .filter(|(id, mask, s, e)| {
                *s <= d && d <= *e && mask[wd] && ex.is_none_or(|x| x.get(id) != Some(&false))
            })
            .map(|p| p.0)
            .chain(
                ex.into_iter()
                    .flatten()
                    .filter(|(_, added)| **added)
                    .map(|(id, _)| *id),
            )
            .collect();
        set.sort_unstable();
        set.dedup();
        set
    }
}

/// Fechas activas por servicio dentro de [start, end].
fn read_calendar<R: Read + Seek>(
    zip: &mut zip::ZipArchive<R>,
    shared: &Rc<Shared>,
    start: Date,
    end: Date,
) -> Result<(HashMap<String, HashSet<i64>>, bool)> {
    let mut cal = Calendar::default();
    let mut index: HashMap<String, u32> = HashMap::new();
    let too_big = || CoreError::data("el calendario del feed tiene demasiadas filas");

    if let Some(f) = open_entry(zip, "calendar.txt")? {
        let mut t = Table::new(f, shared)?;
        let (sid, sd, ed) = (t.idx("service_id"), t.idx("start_date"), t.idx("end_date"));
        let days = [
            "monday",
            "tuesday",
            "wednesday",
            "thursday",
            "friday",
            "saturday",
            "sunday",
        ]
        .map(|d| t.idx(d));
        while t.next()? {
            let mut mask = [false; 7];
            for (i, d) in days.iter().enumerate() {
                mask[i] = t.get(*d) == "1";
            }
            if let (Some(s), Some(e)) = (parse_gtfs_date(t.get(sd)), parse_gtfs_date(t.get(ed))) {
                if cal.periods.len() >= MAX_PERIODS {
                    return Err(too_big());
                }
                let id = cal.intern(&mut index, t.get(sid));
                cal.periods.push((id, mask, s, e));
                cal.widen(s, e);
            }
        }
    }
    if let Some(f) = open_entry(zip, "calendar_dates.txt")? {
        let mut t = Table::new(f, shared)?;
        let (sid, dt, ex) = (t.idx("service_id"), t.idx("date"), t.idx("exception_type"));
        let mut rows = 0usize;
        while t.next()? {
            if let Some(date) = parse_gtfs_date(t.get(dt)) {
                rows += 1;
                if rows > MAX_EXCEPTIONS {
                    return Err(too_big());
                }
                let id = cal.intern(&mut index, t.get(sid));
                cal.exceptions
                    .entry(date_to_int(date))
                    .or_default()
                    .insert(id, t.get(ex) == "1");
                cal.widen(date, date);
            }
        }
    }
    drop(index);

    let mut active: HashMap<String, HashSet<i64>> = HashMap::new();
    let mut service_days = 0usize;
    let mut fill = |active: &mut HashMap<String, HashSet<i64>>, d: Date, set: &[u32]| {
        service_days += set.len();
        if service_days > MAX_SERVICE_DAYS {
            return Err(too_big());
        }
        for &id in set {
            active
                .entry(cal.ids[id as usize].clone())
                .or_default()
                .insert(date_to_int(d));
        }
        Ok(())
    };
    let mut d = start;
    while d <= end {
        fill(&mut active, d, &cal.on(d))?;
        d = add_days(d, 1);
    }
    if !active.is_empty() {
        return Ok((active, false));
    }
    // El feed está caducado o aún no ha empezado: horarios aproximados por día
    // de la semana para no dejar al usuario sin información. Para cada día se
    // toma el conjunto de servicios más habitual de ese día en todo el feed
    // (así un festivo que cayó en jueves no añade su horario a todos los jueves).
    let (Some(first), Some(last)) = (cal.first, cal.last) else {
        return Ok((active, true));
    };
    // Como mucho los dos últimos años del feed. Cada día se resume en una huella
    // de su conjunto de servicios, para no guardar dos años de listas.
    let first = first.max(add_days(last, -730));
    // Huella con clave aleatoria: un feed no puede buscar colisiones a propósito.
    let seed = std::collections::hash_map::RandomState::new();
    let mut counts: [HashMap<u64, (usize, Date)>; 7] = Default::default();
    let mut d = first;
    while d <= last {
        let set = cal.on(d);
        if !set.is_empty() {
            let e = counts[weekday_index(d)]
                .entry(std::hash::BuildHasher::hash_one(&seed, &set))
                .or_insert((0, d));
            e.0 += 1;
            e.1 = e.1.max(d);
        }
        d = add_days(d, 1);
    }
    // El más frecuente; en caso de empate, el más reciente.
    let usual: Vec<Vec<u32>> = counts
        .iter()
        .map(|c| {
            c.values()
                .max_by_key(|(n, last)| (*n, *last))
                .map(|(_, example)| cal.on(*example))
                .unwrap_or_default()
        })
        .collect();
    let mut d = start;
    while d <= end {
        fill(&mut active, d, &usual[weekday_index(d)])?;
        d = add_days(d, 1);
    }
    Ok((active, true))
}

pub fn import_zip<R: Read + Seek>(
    conn: &mut Connection,
    feed: &str,
    reader: R,
    today: Date,
    days_ahead: u32,
    progress: &dyn Progress,
) -> Result<ImportStats> {
    import_zip_then(conn, feed, reader, today, days_ahead, progress, &|_| Ok(()))
}

/// Como [`import_zip`], y `before_commit` se ejecuta dentro de la misma
/// transacción justo antes de confirmarla (datos que dependen del feed nuevo).
pub fn import_zip_then<R: Read + Seek>(
    conn: &mut Connection,
    feed: &str,
    reader: R,
    today: Date,
    days_ahead: u32,
    progress: &dyn Progress,
    before_commit: &dyn Fn(&Connection) -> Result<()>,
) -> Result<ImportStats> {
    import_zip_filtered(
        conn,
        feed,
        reader,
        today,
        days_ahead,
        progress,
        &[],
        before_commit,
        None,
    )
}

/// Frecuencias que se aceptan (`headway_secs`).
pub(crate) const MIN_HEADWAY_S: i64 = 30;
pub(crate) const MAX_HEADWAY_S: i64 = 86_400;

/// Como [`import_zip_then`], pero solo con las líneas de los `route_types` dados
/// (vacío: todas). Las paradas que no usa ninguna línea importada se quitan, salvo
/// las estaciones de las que sí se usan y sus accesos.
#[allow(clippy::too_many_arguments)]
pub fn import_zip_filtered<R: Read + Seek>(
    conn: &mut Connection,
    feed: &str,
    reader: R,
    today: Date,
    days_ahead: u32,
    progress: &dyn Progress,
    route_types: &[i64],
    before_commit: &dyn Fn(&Connection) -> Result<()>,
    cancel: Option<Arc<CancelToken>>,
) -> Result<ImportStats> {
    let mut zip = zip::ZipArchive::new(reader)?;
    let start = add_days(today, -1);
    let end = add_days(today, i64::from(days_ahead.clamp(1, MAX_DAYS_AHEAD)));
    let shared = &Rc::new(Shared {
        cancel,
        ..Shared::default()
    });
    let mut stats = ImportStats::default();

    progress.report("calendario", 0, 1);
    let (services, approx) = read_calendar(&mut zip, shared, start, end)?;
    stats.approximate_calendar = approx;

    let tx = conn.transaction()?;
    crate::db::delete_feed(&tx, feed)?;

    {
        let mut ins = tx.prepare(
            "INSERT OR IGNORE INTO service_dates(feed, service_id, date) VALUES (?1, ?2, ?3)",
        )?;
        for (sid, dates) in &services {
            for d in dates {
                ins.execute(params![feed, sid, d])?;
            }
        }
    }

    progress.report("paradas", 0, 1);
    if let Some(f) = open_entry(&mut zip, "stops.txt")? {
        let mut t = Table::new(f, shared)?;
        let (id, code, name, lat, lon, parent, lt) = (
            t.idx("stop_id"),
            t.idx("stop_code"),
            t.idx("stop_name"),
            t.idx("stop_lat"),
            t.idx("stop_lon"),
            t.idx("parent_station"),
            t.idx("location_type"),
        );
        let mut ins = tx.prepare(
            "INSERT OR REPLACE INTO stops(feed, stop_id, code, name, norm, lat, lon, parent, location_type)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        while t.next()? {
            let nm = t.name(name);
            ins.execute(params![
                feed,
                t.get(id),
                opt(&cut(t.get(code).to_string())),
                nm,
                normalize(&nm),
                t.get(lat).parse::<f64>().ok(),
                t.get(lon).parse::<f64>().ok(),
                opt(t.get(parent)),
                t.get(lt).parse::<i64>().unwrap_or(0),
            ])?;
            stats.stops += 1;
        }
    } else {
        return Err(CoreError::data("el feed no contiene stops.txt"));
    }

    progress.report("líneas", 0, 1);
    let mut kept_routes: HashSet<String> = HashSet::new();
    if let Some(f) = open_entry(&mut zip, "routes.txt")? {
        let mut t = Table::new(f, shared)?;
        let (id, sn, ln, rt, c, tc) = (
            t.idx("route_id"),
            t.idx("route_short_name"),
            t.idx("route_long_name"),
            t.idx("route_type"),
            t.idx("route_color"),
            t.idx("route_text_color"),
        );
        let mut ins = tx.prepare(
            "INSERT OR REPLACE INTO routes(feed, route_id, short_name, long_name, route_type, color, text_color)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        while t.next()? {
            let route_type = t.get(rt).parse::<i64>().unwrap_or(3);
            if !route_types.is_empty() && !route_types.contains(&route_type) {
                continue;
            }
            kept_routes.insert(t.get(id).to_string());
            // Renfe Cercanías rellena con espacios internos ("Principe Pio   -Aeropuerto").
            let long = cut(t
                .get(ln)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .replace(" -", " - "));
            let short = cut(t.get(sn).to_string());
            ins.execute(params![
                feed,
                t.get(id),
                opt(&short),
                opt(&long),
                route_type,
                opt(&cut(t.get(c).to_string())),
                opt(&cut(t.get(tc).to_string())),
            ])?;
            stats.routes += 1;
        }
    }
    // Un filtro que no deja ninguna línea no puede instalar una red vacía como si fuera buena.
    if !route_types.is_empty() && kept_routes.is_empty() {
        return Err(CoreError::data(
            "el fichero no trae ninguna línea del tipo esperado",
        ));
    }

    progress.report("viajes", 0, 1);
    let mut kept: HashSet<String> = HashSet::new();
    if let Some(f) = open_entry(&mut zip, "trips.txt")? {
        let mut t = Table::new(f, shared)?;
        let (rid, sid, tid, hs, sn) = (
            t.idx("route_id"),
            t.idx("service_id"),
            t.idx("trip_id"),
            t.idx("trip_headsign"),
            t.idx("trip_short_name"),
        );
        let mut ins = tx.prepare(
            "INSERT OR REPLACE INTO trips(feed, trip_id, route_id, service_id, headsign, short_name)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        while t.next()? {
            if !services.contains_key(t.get(sid)) {
                continue;
            }
            if !route_types.is_empty() && !kept_routes.contains(t.get(rid)) {
                continue;
            }
            let headsign = t.name(hs);
            let short = cut(t.get(sn).to_string());
            ins.execute(params![
                feed,
                t.get(tid),
                t.get(rid),
                t.get(sid),
                opt(&headsign),
                opt(&short)
            ])?;
            kept.insert(t.get(tid).to_string());
            stats.trips += 1;
        }
    }

    if let Some(f) = open_entry(&mut zip, "stop_times.txt")? {
        let total = f.size();
        let mut t = Table::new(f, shared)?;
        let (tid, arr, dep, sid, seq) = (
            t.idx("trip_id"),
            t.idx("arrival_time"),
            t.idx("departure_time"),
            t.idx("stop_id"),
            t.idx("stop_sequence"),
        );
        let mut ins = tx.prepare(
            "INSERT OR REPLACE INTO stop_times(feed, trip_id, seq, stop_id, arr, dep) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        let mut rows: u64 = 0;
        while t.next()? {
            rows += 1;
            if rows % 200_000 == 0 {
                progress.report("horarios", t.bytes_read(), total);
            }
            let trip = t.get(tid);
            if !kept.contains(trip) {
                continue;
            }
            let a = parse_gtfs_time(t.get(arr));
            let d = parse_gtfs_time(t.get(dep));
            let (Some(a), Some(d)) = (a.or(d), d.or(a)) else {
                shared.skip();
                continue;
            };
            let Ok(s) = t.get(seq).parse::<i64>() else {
                shared.skip();
                continue;
            };
            ins.execute(params![feed, trip, s, t.get(sid), a, d])?;
            stats.stop_times += 1;
        }
        progress.report("horarios", total, total);
    }

    repair_constant_times(&tx, feed)?;
    if !route_types.is_empty() {
        drop_unused_stops(&tx, feed)?;
    }

    if let Some(f) = open_entry(&mut zip, "frequencies.txt")? {
        let mut t = Table::new(f, shared)?;
        let (tid, st, et, hw) = (
            t.idx("trip_id"),
            t.idx("start_time"),
            t.idx("end_time"),
            t.idx("headway_secs"),
        );
        let mut ins = tx.prepare("INSERT INTO frequencies(feed, trip_id, start, end, headway) VALUES (?1, ?2, ?3, ?4, ?5)")?;
        while t.next()? {
            if !kept.contains(t.get(tid)) {
                continue;
            }
            let (Some(s), Some(e), Ok(h)) = (
                parse_gtfs_time(t.get(st)),
                parse_gtfs_time(t.get(et)),
                t.get(hw).parse::<i64>(),
            ) else {
                shared.skip();
                continue;
            };
            // Frecuencias razonables: entre 30 s y un día, y un intervalo que avanza.
            if (MIN_HEADWAY_S..=MAX_HEADWAY_S).contains(&h) && e > s {
                ins.execute(params![feed, t.get(tid), s, e, h])?;
            }
        }
    }

    drop_informative_frequencies(&tx, feed)?;

    tx.execute(
        "INSERT OR REPLACE INTO feeds(feed, imported_at, window_start, window_end, approx_calendar, skipped_rows) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![feed, now_epoch(), date_to_int(start), date_to_int(end), approx, shared.skipped.get() as i64],
    )?;
    progress.report("guardando", 0, 1);
    crate::db::build_stop_routes(&tx, feed)?;
    before_commit(&tx)?;
    // Último momento para cancelar: después ya se han sustituido los horarios.
    cancel::check(shared.cancel.as_ref())?;
    tx.commit()?;
    stats.skipped_rows = shared.skipped.get();
    Ok(stats)
}

/// Quita las paradas que no usa ningún viaje importado. Se conservan las estaciones
/// de las paradas usadas y los demás elementos de esas estaciones (accesos, andenes).
fn drop_unused_stops(conn: &Connection, feed: &str) -> Result<()> {
    conn.execute_batch(
        "DROP TABLE IF EXISTS temp.used_stations;
         CREATE TEMP TABLE used_stations(stop_id TEXT PRIMARY KEY) WITHOUT ROWID;",
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO temp.used_stations(stop_id)
         SELECT s.parent FROM stops s
         WHERE s.feed = ?1 AND s.parent IS NOT NULL
           AND EXISTS (SELECT 1 FROM stop_times st WHERE st.feed = s.feed AND st.stop_id = s.stop_id)",
        [feed],
    )?;
    conn.execute(
        "DELETE FROM stops WHERE feed = ?1
           AND NOT EXISTS (SELECT 1 FROM stop_times st WHERE st.feed = stops.feed AND st.stop_id = stops.stop_id)
           AND stop_id NOT IN (SELECT stop_id FROM temp.used_stations)
           AND (parent IS NULL OR parent NOT IN (SELECT stop_id FROM temp.used_stations))",
        [feed],
    )?;
    conn.execute_batch("DROP TABLE temp.used_stations;")?;
    Ok(())
}

/// Hora de salida escrita en el identificador del viaje ("…_09:35:00_…"), como
/// hace el CRTM en los interurbanos.
fn start_from_trip_id(trip_id: &str) -> Option<i64> {
    let b = trip_id.as_bytes();
    (0..b.len().saturating_sub(7)).find_map(|i| {
        let w = &b[i..i + 8];
        let digits = [0, 1, 3, 4, 6, 7].iter().all(|&k| w[k].is_ascii_digit());
        if !(digits && w[2] == b':' && w[5] == b':') {
            return None;
        }
        let n = |k: usize| i64::from(w[k] - b'0') * 10 + i64::from(w[k + 1] - b'0');
        (n(3) < 60 && n(6) < 60).then(|| n(0) * 3600 + n(3) * 60 + n(6))
    })
}

/// El GTFS de interurbanos del CRTM trae miles de viajes con la misma hora en
/// todas las paradas (casi siempre 01:00, un relleno). Si otro viaje de la misma
/// línea hace las mismas paradas con horas reales, se copian sus tiempos desde la
/// hora de salida del viaje; si no, solo se conserva la salida de cabecera.
fn repair_constant_times(conn: &Connection, feed: &str) -> Result<()> {
    let bad: Vec<(String, String, i64)> = conn
        .prepare(
            "SELECT st.trip_id, t.route_id, MIN(st.dep) FROM stop_times st
             JOIN trips t ON t.feed = st.feed AND t.trip_id = st.trip_id
             WHERE st.feed = ?1 GROUP BY st.trip_id
             HAVING COUNT(*) > 2 AND MIN(st.dep) = MAX(st.dep) AND MIN(st.arr) = MAX(st.arr)",
        )?
        .query_map(params![feed], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<std::result::Result<_, _>>()?;
    if bad.is_empty() {
        return Ok(());
    }
    let bad_ids: HashSet<&str> = bad.iter().map(|b| b.0.as_str()).collect();
    let routes: HashSet<&str> = bad.iter().map(|b| b.1.as_str()).collect();

    // Recorridos con horas reales de esas líneas: (línea, paradas) → tiempos
    // relativos (llegada, salida) de cada parada.
    type Pattern = (String, Vec<String>);
    let mut timed: HashMap<Pattern, Vec<(i64, i64)>> = HashMap::new();
    let mut stops_of: HashMap<String, Vec<(i64, String)>> = HashMap::new();
    {
        let mut st = conn.prepare(
            "SELECT st.trip_id, t.route_id, st.seq, st.stop_id, st.arr, st.dep FROM stop_times st
             JOIN trips t ON t.feed = st.feed AND t.trip_id = st.trip_id
             WHERE st.feed = ?1 ORDER BY st.trip_id, st.seq",
        )?;
        let mut rows = st.query(params![feed])?;
        let mut cur: Option<(String, String)> = None;
        let mut seq_stops: Vec<(i64, String)> = Vec::new();
        let mut times: Vec<(i64, i64)> = Vec::new();
        let mut flush = |cur: &Option<(String, String)>,
                         seq_stops: &mut Vec<(i64, String)>,
                         times: &mut Vec<(i64, i64)>| {
            if let Some((trip, route)) = cur {
                if bad_ids.contains(trip.as_str()) {
                    stops_of.insert(trip.clone(), std::mem::take(seq_stops));
                } else if let Some(&(_, d0)) = times.first() {
                    let key = (
                        route.clone(),
                        seq_stops.iter().map(|s| s.1.clone()).collect(),
                    );
                    let rel = times.iter().map(|&(a, d)| (a - d0, d - d0)).collect();
                    timed.entry(key).or_insert(rel);
                }
            }
            seq_stops.clear();
            times.clear();
        };
        while let Some(r) = rows.next()? {
            let route: String = r.get(1)?;
            if !routes.contains(route.as_str()) {
                continue;
            }
            let trip: String = r.get(0)?;
            if cur.as_ref().is_none_or(|c| c.0 != trip) {
                flush(&cur, &mut seq_stops, &mut times);
                cur = Some((trip, route));
            }
            seq_stops.push((r.get(2)?, r.get(3)?));
            times.push((r.get(4)?, r.get(5)?));
        }
        flush(&cur, &mut seq_stops, &mut times);
    }

    let mut upd = conn.prepare(
        "UPDATE stop_times SET arr = ?4, dep = ?5 WHERE feed = ?1 AND trip_id = ?2 AND seq = ?3",
    )?;
    let mut untimed = conn.prepare(
        "INSERT OR REPLACE INTO untimed_trips(feed, trip_id, first_seq) VALUES (?1, ?2, ?3)",
    )?;
    for (trip, route, constant) in &bad {
        let Some(stops) = stops_of.get(trip) else {
            continue;
        };
        let start = start_from_trip_id(trip).unwrap_or(*constant);
        let key = (route.clone(), stops.iter().map(|s| s.1.clone()).collect());
        if let Some(rel) = timed.get(&key) {
            for ((seq, _), (a, d)) in stops.iter().zip(rel) {
                upd.execute(params![feed, trip, seq, start + a, start + d])?;
            }
        } else {
            for (seq, _) in stops {
                upd.execute(params![feed, trip, seq, start, start])?;
            }
            untimed.execute(params![feed, trip, stops[0].0])?;
        }
    }
    Ok(())
}

/// Algunos feeds (EMT Madrid) publican cada autobús como un viaje con su hora
/// real y además una fila de `frequencies.txt` que solo describe el intervalo
/// de esa franja. Si se trataran como plantillas saldrían decenas de autobuses
/// inexistentes. Se reconocen porque varios viajes del mismo recorrido comparten
/// la misma franja y cada uno empieza dentro de ella; en ese caso se usan las
/// horas de `stop_times` y se descartan las frecuencias del feed.
fn drop_informative_frequencies(conn: &Connection, feed: &str) -> Result<()> {
    let (total, informative): (i64, i64) = conn.query_row(
        "WITH f AS (
           SELECT f.start, f.end, t.route_id, t.service_id, COALESCE(t.headsign, '') AS hs,
                  (SELECT MIN(s.dep) FROM stop_times s WHERE s.feed = f.feed AND s.trip_id = f.trip_id) AS d0
           FROM frequencies f JOIN trips t ON t.feed = f.feed AND t.trip_id = f.trip_id
           WHERE f.feed = ?1),
         g AS (SELECT route_id, service_id, hs, start, end, COUNT(*) AS n FROM f GROUP BY 1, 2, 3, 4, 5)
         SELECT COUNT(*), COALESCE(SUM(g.n > 1 AND f.d0 BETWEEN f.start AND f.end), 0)
         FROM f JOIN g USING (route_id, service_id, hs, start, end)",
        params![feed],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if total > 0 && informative * 2 > total {
        conn.execute("DELETE FROM frequencies WHERE feed = ?1", params![feed])?;
    }
    Ok(())
}

#[cfg(test)]
mod guard_tests {
    use super::*;

    fn guarded(data: &'static [u8], shared: &Rc<Shared>) -> Guarded<&'static [u8]> {
        Guarded {
            inner: data,
            since_record: Rc::new(Cell::new(0)),
            total: 0,
            shared: Rc::clone(shared),
            entry_limit: 100,
            zip_limit: 150,
        }
    }

    #[test]
    fn the_whole_zip_shares_one_size_limit() {
        let shared = Rc::new(Shared::default());
        let mut buf = Vec::new();
        guarded(&[b'a'; 90], &shared).read_to_end(&mut buf).unwrap();
        // Cada fichero cabe en su límite, pero los dos juntos no.
        assert!(guarded(&[b'b'; 90], &shared).read_to_end(&mut buf).is_err());
        assert!(
            guarded(&[b'c'; 101], &Rc::new(Shared::default()))
                .read_to_end(&mut buf)
                .is_err()
        );
    }
}
