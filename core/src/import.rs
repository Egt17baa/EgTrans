//! Importación en streaming de un ZIP GTFS a SQLite.
//!
//! Los feeds de Renfe Cercanías superan los 270 MB descomprimidos, así que se
//! leen fila a fila y solo se guardan los viajes que circulan dentro de la
//! ventana de días pedida.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek};

use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{Connection, params};

use crate::error::{CoreError, Result};
use crate::text::{normalize, pretty_name};
use crate::timeutil::{date_to_int, parse_gtfs_date, parse_gtfs_time};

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
}

/// Lector CSV con acceso a columnas por nombre (tolera BOM y espacios).
struct Table<R: Read> {
    rdr: csv::Reader<R>,
    cols: HashMap<String, usize>,
    rec: csv::StringRecord,
}

impl<R: Read> Table<R> {
    fn new(r: R) -> Result<Self> {
        let mut rdr = csv::ReaderBuilder::new()
            .flexible(true)
            .trim(csv::Trim::All)
            .from_reader(r);
        let cols = rdr
            .headers()?
            .iter()
            .enumerate()
            .map(|(i, h)| (h.trim_start_matches('\u{feff}').trim().to_string(), i))
            .collect();
        Ok(Self {
            rdr,
            cols,
            rec: csv::StringRecord::new(),
        })
    }

    fn next(&mut self) -> Result<bool> {
        Ok(self.rdr.read_record(&mut self.rec)?)
    }

    fn idx(&self, name: &str) -> Option<usize> {
        self.cols.get(name).copied()
    }

    fn get(&self, idx: Option<usize>) -> &str {
        idx.and_then(|i| self.rec.get(i)).unwrap_or("").trim()
    }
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

/// Fechas activas por servicio dentro de [start, end].
fn read_calendar<R: Read + Seek>(
    zip: &mut zip::ZipArchive<R>,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<(HashMap<String, HashSet<i64>>, bool)> {
    let mut active: HashMap<String, HashSet<i64>> = HashMap::new();
    // Patrón semanal por servicio, para el modo aproximado.
    let mut weekly: HashMap<String, [bool; 7]> = HashMap::new();
    let mut added_by_weekday: HashMap<String, [bool; 7]> = HashMap::new();

    if let Some(f) = open_entry(zip, "calendar.txt")? {
        let mut t = Table::new(f)?;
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
            let id = t.get(sid).to_string();
            let mut mask = [false; 7];
            for (i, d) in days.iter().enumerate() {
                mask[i] = t.get(*d) == "1";
            }
            let (Some(s), Some(e)) = (parse_gtfs_date(t.get(sd)), parse_gtfs_date(t.get(ed)))
            else {
                continue;
            };
            let mut d = start.max(s);
            while d <= end.min(e) {
                if mask[d.weekday().num_days_from_monday() as usize] {
                    active.entry(id.clone()).or_default().insert(date_to_int(d));
                }
                d += Duration::days(1);
            }
            weekly.insert(id, mask);
        }
    }
    if let Some(f) = open_entry(zip, "calendar_dates.txt")? {
        let mut t = Table::new(f)?;
        let (sid, dt, ex) = (t.idx("service_id"), t.idx("date"), t.idx("exception_type"));
        while t.next()? {
            let Some(date) = parse_gtfs_date(t.get(dt)) else {
                continue;
            };
            let id = t.get(sid);
            let added = t.get(ex) == "1";
            if added {
                added_by_weekday.entry(id.to_string()).or_default()
                    [date.weekday().num_days_from_monday() as usize] = true;
            }
            if date < start || date > end {
                continue;
            }
            if added {
                active
                    .entry(id.to_string())
                    .or_default()
                    .insert(date_to_int(date));
            } else if let Some(set) = active.get_mut(id) {
                set.remove(&date_to_int(date));
            }
        }
    }
    active.retain(|_, v| !v.is_empty());
    if !active.is_empty() {
        return Ok((active, false));
    }
    // El feed está caducado o aún no ha empezado: horarios aproximados por
    // día de la semana para no dejar al usuario sin información.
    for (id, mask) in weekly.into_iter().chain(added_by_weekday) {
        let mut d = start;
        while d <= end {
            if mask[d.weekday().num_days_from_monday() as usize] {
                active.entry(id.clone()).or_default().insert(date_to_int(d));
            }
            d += Duration::days(1);
        }
    }
    Ok((active, true))
}

pub fn import_zip<R: Read + Seek>(
    conn: &mut Connection,
    feed: &str,
    reader: R,
    today: NaiveDate,
    days_ahead: u32,
    progress: &dyn Progress,
) -> Result<ImportStats> {
    let mut zip = zip::ZipArchive::new(reader)?;
    let start = today - Duration::days(1);
    let end = today + Duration::days(i64::from(days_ahead.max(1)));
    let mut stats = ImportStats::default();

    progress.report("calendario", 0, 1);
    let (services, approx) = read_calendar(&mut zip, start, end)?;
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
        let mut t = Table::new(f)?;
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
            let nm = pretty_name(t.get(name));
            ins.execute(params![
                feed,
                t.get(id),
                opt(t.get(code)),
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
    if let Some(f) = open_entry(&mut zip, "routes.txt")? {
        let mut t = Table::new(f)?;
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
            // Renfe Cercanías rellena con espacios internos ("Principe Pio   -Aeropuerto").
            let long = t
                .get(ln)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .replace(" -", " - ");
            ins.execute(params![
                feed,
                t.get(id),
                opt(t.get(sn)),
                opt(&long),
                t.get(rt).parse::<i64>().unwrap_or(3),
                opt(t.get(c)),
                opt(t.get(tc)),
            ])?;
            stats.routes += 1;
        }
    }

    progress.report("viajes", 0, 1);
    let mut kept: HashSet<String> = HashSet::new();
    if let Some(f) = open_entry(&mut zip, "trips.txt")? {
        let mut t = Table::new(f)?;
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
            let headsign = pretty_name(t.get(hs));
            ins.execute(params![
                feed,
                t.get(tid),
                t.get(rid),
                t.get(sid),
                opt(&headsign),
                opt(t.get(sn))
            ])?;
            kept.insert(t.get(tid).to_string());
            stats.trips += 1;
        }
    }

    if let Some(f) = open_entry(&mut zip, "stop_times.txt")? {
        let total = f.size();
        let counter = CountingReader { inner: f, read: 0 };
        let mut t = Table::new(counter)?;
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
                progress.report("horarios", t.rdr.get_ref().read, total);
            }
            let trip = t.get(tid);
            if !kept.contains(trip) {
                continue;
            }
            let a = parse_gtfs_time(t.get(arr));
            let d = parse_gtfs_time(t.get(dep));
            let (Some(a), Some(d)) = (a.or(d), d.or(a)) else {
                continue;
            };
            let Ok(s) = t.get(seq).parse::<i64>() else {
                continue;
            };
            ins.execute(params![feed, trip, s, t.get(sid), a, d])?;
            stats.stop_times += 1;
        }
        progress.report("horarios", total, total);
    }

    if let Some(f) = open_entry(&mut zip, "frequencies.txt")? {
        let mut t = Table::new(f)?;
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
                continue;
            };
            if h > 0 {
                ins.execute(params![feed, t.get(tid), s, e, h])?;
            }
        }
    }

    tx.execute(
        "INSERT OR REPLACE INTO feeds(feed, imported_at, window_start, window_end, approx_calendar) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![feed, chrono::Utc::now().timestamp(), date_to_int(start), date_to_int(end), approx],
    )?;
    progress.report("guardando", 0, 1);
    tx.commit()?;
    Ok(stats)
}

struct CountingReader<R> {
    inner: R,
    read: u64,
}

impl<R: Read> Read for CountingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.read += n as u64;
        Ok(n)
    }
}
