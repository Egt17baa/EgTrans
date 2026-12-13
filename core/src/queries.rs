//! Consultas sobre la base de datos local combinadas con el tiempo real.
//! Todas las funciones reciben `now` para poder probarlas de forma determinista.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, params, params_from_iter, types::Value};

use crate::catalog::{self, TransportMode};
use crate::error::{CoreError, Result};
use crate::model::*;
use crate::realtime::{RtSnapshot, VehicleRt, platform_from_label};
use crate::text::normalize;
use crate::timeutil::{add_days, date_to_int, int_to_date, local_date, service_day_base};

pub(crate) fn feed_mode(feed: &str) -> TransportMode {
    catalog::find(feed)
        .map(|f| f.mode)
        .unwrap_or(TransportMode::BusUrbano)
}

pub(crate) fn placeholders(n: usize, first: usize) -> String {
    (0..n)
        .map(|i| format!("?{}", first + i))
        .collect::<Vec<_>>()
        .join(",")
}

/// Nº de tren legible a partir del viaje.
pub fn train_number(feed: &str, trip_id: &str, short_name: Option<&str>) -> Option<String> {
    if let Some(s) = short_name.map(str::trim).filter(|s| !s.is_empty()) {
        let t = s.trim_start_matches('0');
        return Some(if t.is_empty() {
            s.to_string()
        } else {
            t.to_string()
        });
    }
    if feed == "renfe-cercanias" {
        // "1043J19799C1" → "19799"
        let digits: String = trip_id
            .chars()
            .skip(5)
            .take_while(char::is_ascii_digit)
            .collect();
        return (!digits.is_empty()).then_some(digits);
    }
    None
}

/// La parada pedida y sus andenes. Si es una estación, también los andenes que
/// el feed dejó sin `parent_station` pero tienen su mismo nombre y están a
/// pocos metros (en el GTFS del CRTM pasa en Carabanchel, Laguna, Acacias...).
fn stop_and_children(conn: &Connection, feed: &str, stop_id: &str) -> Result<Vec<String>> {
    let mut st =
        conn.prepare_cached("SELECT stop_id FROM stops WHERE feed = ?1 AND parent = ?2")?;
    let mut ids: Vec<String> = st
        .query_map(params![feed, stop_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let station = conn
        .prepare_cached(
            "SELECT norm, lat, lon FROM stops WHERE feed = ?1 AND stop_id = ?2 AND location_type = 1",
        )?
        .query_row(params![feed, stop_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<f64>>(1)?, r.get::<_, Option<f64>>(2)?))
        })
        .optional()?;
    if let Some((norm, Some(lat), Some(lon))) = station {
        let (dlat, dlon) = crate::lines::bbox(lat, crate::lines::SAME_STATION_RADIUS_M);
        let mut orphans = conn.prepare_cached(
            "SELECT stop_id, lat, lon FROM stops
             WHERE feed = ?1 AND parent IS NULL AND location_type = 0 AND norm = ?2
               AND lat BETWEEN ?3 AND ?4 AND lon BETWEEN ?5 AND ?6",
        )?;
        let found = orphans
            .query_map(
                params![feed, norm, lat - dlat, lat + dlat, lon - dlon, lon + dlon],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, f64>(1)?,
                        r.get::<_, f64>(2)?,
                    ))
                },
            )?
            .collect::<Result<Vec<_>, _>>()?;
        ids.extend(
            found
                .into_iter()
                .filter(|(_, a, b)| {
                    haversine_m(lat, lon, *a, *b) <= crate::lines::SAME_STATION_RADIUS_M
                })
                .map(|(id, _, _)| id),
        );
    }
    ids.push(stop_id.to_string());
    Ok(ids)
}

fn lines_at(conn: &Connection, feed: &str, stop_id: &str) -> Result<Vec<String>> {
    let ids = stop_and_children(conn, feed, stop_id)?;
    let sql = format!(
        "SELECT DISTINCT r.short_name FROM stop_times st
         JOIN trips t ON t.feed = st.feed AND t.trip_id = st.trip_id
         JOIN routes r ON r.feed = t.feed AND r.route_id = t.route_id
         WHERE st.feed = ?1 AND st.stop_id IN ({}) AND r.short_name IS NOT NULL LIMIT 400",
        placeholders(ids.len(), 2)
    );
    let mut vals: Vec<Value> = vec![feed.to_string().into()];
    vals.extend(ids.into_iter().map(Value::from));
    let mut st = conn.prepare(&sql)?;
    let mut lines: Vec<String> = st
        .query_map(params_from_iter(vals), |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    lines.sort_by_key(|l| natural_key(l));
    lines.dedup();
    lines.truncate(16);
    Ok(lines)
}

pub(crate) fn natural_key(s: &str) -> (String, u64, String) {
    let prefix: String = s.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let rest = &s[prefix.len()..];
    let num: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (
        prefix,
        num.parse().unwrap_or(0),
        rest[num.len()..].to_string(),
    )
}

const VISIBLE_STOP: &str = "s.location_type IN (0, 1)
    AND (s.parent IS NULL OR NOT EXISTS (SELECT 1 FROM stops p WHERE p.feed = s.feed AND p.stop_id = s.parent))";

pub fn search_stops(conn: &Connection, query: &str, limit: u32) -> Result<Vec<StopInfo>> {
    let q = normalize(query);
    let words = crate::text::search_words(query);
    if words.is_empty() {
        return Ok(vec![]);
    }
    // Cada palabra (sin «de», «la»...) debe ser el principio de una palabra del nombre;
    // también vale, como antes, el texto entero dentro del nombre («martin» → Chamartín).
    let all_words = words_condition("s.norm", 4, words.len());
    let sql = format!(
        "SELECT s.feed, s.stop_id, s.code, s.name, s.lat, s.lon FROM stops s
         WHERE (({all_words}) OR s.norm LIKE '%' || ?1 || '%' OR s.code = ?2) AND {VISIBLE_STOP}
         ORDER BY (s.code = ?2) DESC, (s.norm LIKE ?1 || '%') DESC, (s.norm LIKE '% ' || ?1 || '%') DESC, length(s.name)
         LIMIT ?3"
    );
    let mut st = conn.prepare(&sql)?;
    let code = query.trim().to_owned();
    let limit = i64::from(limit);
    let mut args: Vec<&dyn rusqlite::ToSql> = vec![&q, &code, &limit];
    args.extend(words.iter().map(|w| w as &dyn rusqlite::ToSql));
    let rows = st.query_map(args.as_slice(), row_to_stop)?;
    let mut out = Vec::new();
    for r in rows {
        let mut s = r?;
        s.lines = lines_at(conn, &s.feed_id, &s.stop_id)?;
        out.push(s);
    }
    Ok(out)
}

/// `(' ' || col LIKE '% ' || ?n || '%') AND ...` con un parámetro por palabra desde `?first`.
/// Las palabras ya están normalizadas (solo letras y números), así que no traen comodines.
pub(crate) fn words_condition(column: &str, first: usize, count: usize) -> String {
    (first..first + count)
        .map(|i| format!("(' ' || {column}) LIKE '% ' || ?{i} || '%'"))
        .collect::<Vec<_>>()
        .join(" AND ")
}

fn row_to_stop(r: &rusqlite::Row<'_>) -> rusqlite::Result<StopInfo> {
    let feed: String = r.get(0)?;
    Ok(StopInfo {
        mode: feed_mode(&feed),
        feed_id: feed,
        stop_id: r.get(1)?,
        code: r.get(2)?,
        name: r.get(3)?,
        lat: r.get(4)?,
        lon: r.get(5)?,
        distance_m: None,
        lines: vec![],
    })
}

pub fn haversine_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = p2 - p1;
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    6_371_000.0 * 2.0 * a.sqrt().asin()
}

pub fn nearby_stops(
    conn: &Connection,
    lat: f64,
    lon: f64,
    radius_m: f64,
    limit: u32,
) -> Result<Vec<StopInfo>> {
    let dlat = radius_m / 111_320.0;
    let dlon = radius_m / (111_320.0 * lat.to_radians().cos().max(0.01));
    let sql = format!(
        "SELECT s.feed, s.stop_id, s.code, s.name, s.lat, s.lon FROM stops s
         WHERE s.lat BETWEEN ?1 AND ?2 AND s.lon BETWEEN ?3 AND ?4 AND {VISIBLE_STOP}"
    );
    let mut st = conn.prepare(&sql)?;
    let mut out: Vec<StopInfo> = st
        .query_map(
            params![lat - dlat, lat + dlat, lon - dlon, lon + dlon],
            row_to_stop,
        )?
        .filter_map(|r| r.ok())
        .filter_map(|mut s| {
            let d = haversine_m(lat, lon, s.lat?, s.lon?);
            (d <= radius_m).then(|| {
                s.distance_m = Some(d);
                s
            })
        })
        .collect();
    out.sort_by(|a, b| {
        a.distance_m
            .partial_cmp(&b.distance_m)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out.truncate(limit as usize);
    for s in &mut out {
        s.lines = lines_at(conn, &s.feed_id, &s.stop_id)?;
    }
    Ok(out)
}

pub fn get_stop(conn: &Connection, feed: &str, stop_id: &str) -> Result<StopInfo> {
    let mut s = conn
        .query_row(
            "SELECT s.feed, s.stop_id, s.code, s.name, s.lat, s.lon FROM stops s WHERE s.feed = ?1 AND s.stop_id = ?2",
            params![feed, stop_id],
            row_to_stop,
        )
        .optional()?
        .ok_or_else(|| CoreError::not_found("esa parada ya no está en los horarios descargados"))?;
    s.lines = lines_at(conn, feed, stop_id)?;
    Ok(s)
}

const ROUTE_COLS: &str = "r.short_name, r.long_name, r.color, r.text_color, r.route_type, t.short_name,
    COALESCE(t.headsign, (SELECT s.name FROM stop_times x JOIN stops s ON s.feed = x.feed AND s.stop_id = x.stop_id
        WHERE x.feed = st.feed AND x.trip_id = st.trip_id ORDER BY x.seq DESC LIMIT 1), '')";

struct RouteCols {
    line: String,
    line_name: Option<String>,
    color: Option<String>,
    text_color: Option<String>,
    route_type: i64,
    trip_short: Option<String>,
    headsign: String,
}

fn route_cols(r: &rusqlite::Row<'_>, i: usize) -> rusqlite::Result<RouteCols> {
    Ok(RouteCols {
        line: r.get::<_, Option<String>>(i)?.unwrap_or_default(),
        line_name: r.get(i + 1)?,
        color: r.get(i + 2)?,
        text_color: r.get(i + 3)?,
        route_type: r.get(i + 4)?,
        trip_short: r.get(i + 5)?,
        headsign: r.get(i + 6)?,
    })
}

/// Próximas salidas en una parada (y sus andenes hijos).
pub fn departures(
    conn: &Connection,
    feed: &str,
    stop_id: &str,
    now: i64,
    limit: u32,
    horizon_secs: i64,
    rt: Option<&RtSnapshot>,
) -> Result<Vec<Departure>> {
    let ids = stop_and_children(conn, feed, stop_id)?;
    let fmode = feed_mode(feed);
    let today = local_date(now);
    let vehicles: HashMap<&str, &VehicleRt> = rt
        .map(|r| r.vehicles.iter().map(|v| (v.trip_id.as_str(), v)).collect())
        .unwrap_or_default();
    let mut out: Vec<Departure> = Vec::new();

    for date in [add_days(today, -1), today] {
        let base = service_day_base(date);
        let dint = date_to_int(date);
        // Una hora hacia atrás para recoger trenes con retraso.
        let from = now - base - 3600;
        let to = now - base + horizon_secs;
        if to < 0 {
            continue;
        }
        let n = ids.len();
        let in_ids = placeholders(n, 5);
        let not_last = "st.seq < (SELECT MAX(y.seq) FROM stop_times y WHERE y.feed = st.feed AND y.trip_id = st.trip_id)";

        // Viajes con horario fijo.
        let sql = format!(
            "SELECT st.trip_id, st.stop_id, st.dep, {ROUTE_COLS}
             FROM stop_times st
             JOIN trips t ON t.feed = st.feed AND t.trip_id = st.trip_id
             JOIN service_dates sd ON sd.feed = t.feed AND sd.service_id = t.service_id AND sd.date = ?2
             JOIN routes r ON r.feed = t.feed AND r.route_id = t.route_id
             WHERE st.feed = ?1 AND st.dep BETWEEN ?3 AND ?4 AND st.stop_id IN ({in_ids})
               AND {not_last}
               AND NOT EXISTS (SELECT 1 FROM frequencies f WHERE f.feed = st.feed AND f.trip_id = st.trip_id)
               AND NOT EXISTS (SELECT 1 FROM untimed_trips u WHERE u.feed = st.feed AND u.trip_id = st.trip_id AND st.seq > u.first_seq)
             ORDER BY st.dep LIMIT 300"
        );
        let mut vals: Vec<Value> =
            vec![feed.to_string().into(), dint.into(), from.into(), to.into()];
        vals.extend(ids.iter().cloned().map(Value::from));
        let mut stmt = conn.prepare_cached(&sql)?;
        let rows = stmt.query_map(params_from_iter(vals.iter()), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                route_cols(r, 3)?,
            ))
        })?;
        for row in rows {
            let (trip_id, sid, dep, rc) = row?;
            let mut d = make_departure(feed, fmode, &trip_id, &sid, dint, base + dep, rc, None);
            apply_rt(&mut d, rt, &vehicles);
            out.push(d);
        }

        // Viajes por frecuencias (Metro): se generan las salidas de la ventana.
        let sql = format!(
            "SELECT st.trip_id, st.stop_id,
                    st.dep - (SELECT MIN(x.dep) FROM stop_times x WHERE x.feed = st.feed AND x.trip_id = st.trip_id),
                    f.start, f.end, f.headway, {ROUTE_COLS}
             FROM frequencies f
             JOIN stop_times st ON st.feed = f.feed AND st.trip_id = f.trip_id
             JOIN trips t ON t.feed = st.feed AND t.trip_id = st.trip_id
             JOIN service_dates sd ON sd.feed = t.feed AND sd.service_id = t.service_id AND sd.date = ?2
             JOIN routes r ON r.feed = t.feed AND r.route_id = t.route_id
             WHERE f.feed = ?1 AND f.headway BETWEEN 30 AND 86400 AND f.end > f.start
               AND ?3 = ?3 AND ?4 = ?4 AND st.stop_id IN ({in_ids}) AND {not_last}"
        );
        let mut stmt = conn.prepare_cached(&sql)?;
        let rows = stmt.query_map(params_from_iter(vals.iter()), |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                route_cols(r, 6)?,
            ))
        })?;
        let from_now = now - base;
        for row in rows {
            let (trip_id, sid, off, start, end, headway, rc) = row?;
            let first_k = ((from_now - off - start) as f64 / headway as f64)
                .ceil()
                .max(0.0) as i64;
            for k in first_k..first_k + 12 {
                let t0 = start + k * headway;
                if t0 >= end || t0 + off > to {
                    break;
                }
                let rc = RouteCols {
                    line: rc.line.clone(),
                    line_name: rc.line_name.clone(),
                    color: rc.color.clone(),
                    text_color: rc.text_color.clone(),
                    route_type: rc.route_type,
                    trip_short: None,
                    headsign: rc.headsign.clone(),
                };
                out.push(make_departure(
                    feed,
                    fmode,
                    &trip_id,
                    &sid,
                    dint,
                    base + t0 + off,
                    rc,
                    Some(headway),
                ));
            }
        }
    }

    out.retain(|d| d.best_time() >= now - 30);
    // Las líneas circulares (Metro 6 y 12) llevan el mismo destino en los dos
    // sentidos: se indica la siguiente estación para distinguirlos.
    let mut circular: HashMap<(String, String), Option<String>> = HashMap::new();
    for d in &mut out {
        let key = (d.trip_id.clone(), d.stop_id.clone());
        let next = match circular.get(&key) {
            Some(v) => v.clone(),
            None => {
                let v = circular_next_stop(conn, feed, &d.trip_id, &d.stop_id)?;
                circular.insert(key, v.clone());
                v
            }
        };
        if let Some(next) = next {
            d.headsign = format!("Circular → {next}");
        }
    }
    out.sort_by_key(|d| (d.best_time(), d.line.clone()));
    // Los tramos de frecuencias de distintos viajes plantilla pueden solaparse.
    let mut seen = std::collections::HashSet::new();
    out.retain(|d| {
        let key = if d.headway_secs.is_some() {
            (
                d.line.clone(),
                d.headsign.clone(),
                d.scheduled,
                String::new(),
            )
        } else if let Some(num) = &d.train_number {
            // Renfe publica a veces el mismo tren dos veces (el recorrido entero
            // y un tramo con el mismo número y horario).
            (
                format!("tren:{num}"),
                d.stop_id.clone(),
                d.scheduled,
                d.service_date.to_string(),
            )
        } else {
            (
                d.trip_id.clone(),
                String::new(),
                d.scheduled,
                d.service_date.to_string(),
            )
        };
        seen.insert(key)
    });
    out.truncate(limit as usize);
    Ok(out)
}

/// Si el viaje empieza y acaba en la misma estación (línea circular), nombre de
/// la parada siguiente a `stop_id`.
fn circular_next_stop(
    conn: &Connection,
    feed: &str,
    trip_id: &str,
    stop_id: &str,
) -> Result<Option<String>> {
    let ends: Option<(String, String)> = conn
        .prepare_cached(
            "SELECT
               (SELECT s.norm FROM stop_times x JOIN stops s ON s.feed = x.feed AND s.stop_id = x.stop_id
                 WHERE x.feed = ?1 AND x.trip_id = ?2 ORDER BY x.seq LIMIT 1),
               (SELECT s.norm FROM stop_times x JOIN stops s ON s.feed = x.feed AND s.stop_id = x.stop_id
                 WHERE x.feed = ?1 AND x.trip_id = ?2 ORDER BY x.seq DESC LIMIT 1)",
        )?
        .query_row(params![feed, trip_id], |r| {
            Ok(match (r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?) {
                (Some(a), Some(b)) => Some((a, b)),
                _ => None,
            })
        })?;
    match ends {
        Some((first, last)) if first == last => {}
        _ => return Ok(None),
    }
    Ok(conn
        .prepare_cached(
            "SELECT s.name FROM stop_times x JOIN stops s ON s.feed = x.feed AND s.stop_id = x.stop_id
             WHERE x.feed = ?1 AND x.trip_id = ?2
               AND x.seq > (SELECT MIN(y.seq) FROM stop_times y WHERE y.feed = ?1 AND y.trip_id = ?2 AND y.stop_id = ?3)
             ORDER BY x.seq LIMIT 1",
        )?
        .query_row(params![feed, trip_id, stop_id], |r| r.get::<_, String>(0))
        .optional()?
)
}

#[allow(clippy::too_many_arguments)]
fn make_departure(
    feed: &str,
    fmode: TransportMode,
    trip_id: &str,
    stop_id: &str,
    service_date: i64,
    scheduled: i64,
    rc: RouteCols,
    headway: Option<i64>,
) -> Departure {
    Departure {
        feed_id: feed.to_string(),
        trip_id: trip_id.to_string(),
        stop_id: stop_id.to_string(),
        service_date,
        train_number: train_number(feed, trip_id, rc.trip_short.as_deref()),
        line: rc.line,
        line_name: rc.line_name,
        color: rc.color,
        text_color: rc.text_color,
        mode: catalog::mode_for(fmode, rc.route_type),
        headsign: rc.headsign,
        scheduled,
        estimated: None,
        delay_secs: None,
        cancelled: false,
        realtime: false,
        headway_secs: headway,
        platform: None,
    }
}

fn apply_rt(d: &mut Departure, rt: Option<&RtSnapshot>, vehicles: &HashMap<&str, &VehicleRt>) {
    let Some(rt) = rt else { return };
    if let Some(trip) = rt.trips.get(&d.trip_id) {
        d.realtime = true;
        d.cancelled = trip.cancelled;
        if let Some(delay) = trip.delay_at(&d.stop_id) {
            d.delay_secs = Some(delay);
            d.estimated = Some(d.scheduled + delay);
        }
    }
    if let Some(v) = vehicles.get(d.trip_id.as_str()) {
        d.realtime = true;
        if v.stop_id.as_deref() == Some(d.stop_id.as_str()) {
            d.platform = v.label.as_deref().and_then(platform_from_label);
        }
    }
}

/// Fecha de servicio más probable para un viaje en curso o próximo.
fn guess_service_date(conn: &Connection, feed: &str, trip_id: &str, now: i64) -> Result<i64> {
    let (first, last): (Option<i64>, Option<i64>) = conn.query_row(
        "SELECT MIN(dep), MAX(arr) FROM stop_times WHERE feed = ?1 AND trip_id = ?2",
        params![feed, trip_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let (Some(first), Some(last)) = (first, last) else {
        return Err(CoreError::not_found(
            "ese tren ya no está en los horarios descargados",
        ));
    };
    let mut st = conn.prepare_cached(
        "SELECT sd.date FROM service_dates sd JOIN trips t ON t.feed = sd.feed AND t.service_id = sd.service_id
         WHERE t.feed = ?1 AND t.trip_id = ?2 ORDER BY sd.date",
    )?;
    let dates: Vec<i64> = st
        .query_map(params![feed, trip_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let today = date_to_int(local_date(now));
    // 1) el día en el que `now` cae dentro del recorrido (con margen);
    // 2) el siguiente día con servicio; 3) el último conocido.
    let in_progress = dates.iter().copied().find(|d| {
        int_to_date(*d).is_some_and(|date| {
            let b = service_day_base(date);
            now >= b + first - 3600 && now <= b + last + 7200
        })
    });
    Ok(in_progress
        .or_else(|| dates.iter().copied().find(|d| *d >= today))
        .or_else(|| dates.last().copied())
        .unwrap_or(today))
}

pub fn trip_details(
    conn: &Connection,
    feed: &str,
    trip_id: &str,
    service_date: Option<i64>,
    now: i64,
    rt: Option<&RtSnapshot>,
) -> Result<TripDetails> {
    let sdate = match service_date {
        Some(d) => d,
        None => guess_service_date(conn, feed, trip_id, now)?,
    };
    let base = int_to_date(sdate)
        .map(service_day_base)
        .ok_or_else(|| CoreError::data("fecha no válida"))?;
    let fmode = feed_mode(feed);

    let rc = conn
        .query_row(
            &format!(
                "SELECT {ROUTE_COLS} FROM trips t JOIN routes r ON r.feed = t.feed AND r.route_id = t.route_id
                 JOIN (SELECT ?1 AS feed, ?2 AS trip_id) st WHERE t.feed = ?1 AND t.trip_id = ?2"
            ),
            params![feed, trip_id],
            |r| route_cols(r, 0),
        )
        .optional()?
        .ok_or_else(|| CoreError::not_found("ese tren ya no está en los horarios descargados"))?;

    let first_timed_only: Option<i64> = conn
        .query_row(
            "SELECT first_seq FROM untimed_trips WHERE feed = ?1 AND trip_id = ?2",
            params![feed, trip_id],
            |r| r.get(0),
        )
        .optional()?;
    let mut st = conn.prepare_cached(
        "SELECT st.stop_id, COALESCE(s.name, st.stop_id), s.lat, s.lon, st.seq, st.arr, st.dep
         FROM stop_times st LEFT JOIN stops s ON s.feed = st.feed AND s.stop_id = st.stop_id
         WHERE st.feed = ?1 AND st.trip_id = ?2 ORDER BY st.seq",
    )?;
    let mut stops: Vec<TripStop> = st
        .query_map(params![feed, trip_id], |r| {
            Ok(TripStop {
                stop_id: r.get(0)?,
                name: r.get(1)?,
                lat: r.get(2)?,
                lon: r.get(3)?,
                seq: r.get(4)?,
                time_known: first_timed_only
                    .is_none_or(|f| r.get::<_, i64>(4).is_ok_and(|q| q <= f)),
                scheduled_arrival: base + r.get::<_, i64>(5)?,
                scheduled_departure: base + r.get::<_, i64>(6)?,
                estimated_arrival: None,
                estimated_departure: None,
                status: StopStatus::Upcoming,
            })
        })?
        .collect::<Result<_, _>>()?;

    let trip_rt = rt.and_then(|r| r.trips.get(trip_id));
    let vehicle = rt.and_then(|r| r.vehicles.iter().find(|v| v.trip_id == trip_id));

    // Propaga el último retraso conocido a las paradas siguientes.
    let mut delay = trip_rt.and_then(|t| t.delay);
    if let Some(t) = trip_rt {
        // Si hay un retraso por parada, se aplica desde esa parada en adelante.
        let first_specific = stops
            .iter()
            .position(|s| t.stops.get(&s.stop_id).is_some_and(|x| x.0.is_some()));
        for (i, s) in stops.iter_mut().enumerate() {
            if let Some((Some(d), _)) = t.stops.get(&s.stop_id) {
                delay = Some(*d);
            }
            if first_specific.is_none_or(|f| i >= f) {
                if let Some(d) = delay {
                    s.estimated_arrival = Some(s.scheduled_arrival + d);
                    s.estimated_departure = Some(s.scheduled_departure + d);
                }
            }
        }
    }

    let vehicle_idx = vehicle
        .and_then(|v| v.stop_id.as_deref())
        .and_then(|sid| stops.iter().position(|s| s.stop_id == sid));
    match (vehicle, vehicle_idx) {
        (Some(v), Some(idx)) => {
            let at = v.status.as_deref() == Some("STOPPED_AT");
            for (i, s) in stops.iter_mut().enumerate() {
                s.status = match i.cmp(&idx) {
                    std::cmp::Ordering::Less => StopStatus::Passed,
                    std::cmp::Ordering::Equal if at => StopStatus::AtStop,
                    std::cmp::Ordering::Equal => StopStatus::Next,
                    std::cmp::Ordering::Greater => StopStatus::Upcoming,
                };
            }
        }
        _ => {
            let mut next_marked = false;
            for s in &mut stops {
                let dep = s.estimated_departure.unwrap_or(s.scheduled_departure);
                let arr = s.estimated_arrival.unwrap_or(s.scheduled_arrival);
                s.status = if dep < now {
                    StopStatus::Passed
                } else if arr <= now {
                    next_marked = true;
                    StopStatus::AtStop
                } else if !next_marked {
                    next_marked = true;
                    StopStatus::Next
                } else {
                    StopStatus::Upcoming
                };
            }
        }
    }

    Ok(TripDetails {
        feed_id: feed.to_string(),
        trip_id: trip_id.to_string(),
        service_date: sdate,
        train_number: train_number(feed, trip_id, rc.trip_short.as_deref()),
        mode: catalog::mode_for(fmode, rc.route_type),
        line: rc.line,
        line_name: rc.line_name,
        color: rc.color,
        text_color: rc.text_color,
        headsign: rc.headsign,
        delay_secs: delay.or(trip_rt.and_then(|t| t.delay)),
        cancelled: trip_rt.is_some_and(|t| t.cancelled),
        realtime: trip_rt.is_some() || vehicle.is_some(),
        stops,
        vehicle: vehicle.map(|v| VehicleState {
            lat: v.lat,
            lon: v.lon,
            bearing: v.bearing,
            status: v.status.clone(),
            stop_id: v.stop_id.clone(),
            updated: v.timestamp,
        }),
    })
}

/// Trenes circulando ahora, enriquecidos con los horarios si están descargados.
pub fn live_trains(
    conn: &Connection,
    network: RailNetwork,
    rt: &RtSnapshot,
) -> Result<Vec<LiveTrain>> {
    let feed = network.feed_id();
    let mut info = conn.prepare_cached(
        "SELECT r.short_name, r.color, r.text_color, t.short_name,
            (SELECT s.name FROM stop_times x JOIN stops s ON s.feed = x.feed AND s.stop_id = x.stop_id
               WHERE x.feed = t.feed AND x.trip_id = t.trip_id ORDER BY x.seq ASC LIMIT 1),
            COALESCE(t.headsign, (SELECT s.name FROM stop_times x JOIN stops s ON s.feed = x.feed AND s.stop_id = x.stop_id
               WHERE x.feed = t.feed AND x.trip_id = t.trip_id ORDER BY x.seq DESC LIMIT 1))
         FROM trips t JOIN routes r ON r.feed = t.feed AND r.route_id = t.route_id
         WHERE t.feed = ?1 AND t.trip_id = ?2",
    )?;
    let mut stop_name =
        conn.prepare_cached("SELECT name FROM stops WHERE feed = ?1 AND stop_id = ?2")?;
    let mut out = Vec::with_capacity(rt.vehicles.len());
    for v in &rt.vehicles {
        type Info = (
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        );
        let row: Option<Info> = info
            .query_row(params![feed, v.trip_id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })
            .optional()?;
        let label = v.label.as_deref().unwrap_or("");
        let label_line = label
            .split('-')
            .next()
            .filter(|l| l.chars().any(|c| c.is_ascii_alphabetic()))
            .map(str::to_string);
        let has_schedule = row.is_some();
        let (line, color, text_color, short, origin, dest) = row.unwrap_or_default();
        let sname = match &v.stop_id {
            Some(s) => stop_name
                .query_row(params![feed, s], |r| r.get::<_, String>(0))
                .optional()?,
            None => None,
        };
        let trip = rt.trips.get(&v.trip_id);
        out.push(LiveTrain {
            network,
            trip_id: v.trip_id.clone(),
            train_number: train_number(feed, &v.trip_id, short.as_deref())
                .or_else(|| v.vehicle_id.clone()),
            line: line.or(label_line).unwrap_or_else(|| match network {
                RailNetwork::Cercanias => "Cercanías".into(),
                RailNetwork::LargaDistancia => "Renfe".into(),
            }),
            color,
            text_color,
            lat: v.lat,
            lon: v.lon,
            bearing: v.bearing,
            status: v.status.clone(),
            stop_id: v.stop_id.clone(),
            stop_name: sname,
            origin,
            destination: dest,
            delay_secs: trip.and_then(|t| t.delay),
            platform: platform_from_label(label),
            updated: v.timestamp,
            has_schedule,
        });
    }
    // Renfe publica a veces un mismo tren con varios viajes (el recorrido
    // completo y tramos): se deja uno por vehículo, el que tiene horario y más
    // paradas.
    let mut stops_count =
        conn.prepare_cached("SELECT COUNT(*) FROM stop_times WHERE feed = ?1 AND trip_id = ?2")?;
    let mut best: HashMap<String, (bool, i64, usize)> = HashMap::new();
    let mut keep = vec![true; out.len()];
    for (i, (t, v)) in out.iter().zip(&rt.vehicles).enumerate() {
        let Some(vid) = v.vehicle_id.clone().or_else(|| t.train_number.clone()) else {
            continue;
        };
        let n: i64 = stops_count.query_row(params![feed, t.trip_id], |r| r.get(0))?;
        let score = (t.has_schedule, n);
        match best.get(&vid) {
            Some(&(h, m, _)) if (h, m) >= score => keep[i] = false,
            Some(&(_, _, j)) => {
                keep[j] = false;
                best.insert(vid, (score.0, score.1, i));
            }
            None => {
                best.insert(vid, (score.0, score.1, i));
            }
        }
    }
    let mut keep = keep.into_iter();
    out.retain(|_| keep.next().unwrap_or(true));
    out.sort_by(|a, b| {
        natural_key(&a.line)
            .cmp(&natural_key(&b.line))
            .then(a.train_number.cmp(&b.train_number))
    });
    Ok(out)
}

/// Enlaza los viajes del tiempo real con los del horario descargado.
///
/// Renfe termina los `trip_id` de AVE y larga distancia con una fecha
/// ("0306212026-12-10") que cambia cada vez que regenera el fichero de horarios,
/// así que en cuanto el horario descargado tiene un día deja de coincidir con el
/// tiempo real. Si un viaje no existe tal cual, se busca el mismo tren y variante
/// con otra fecha, prefiriendo el que circula hoy o ayer.
pub fn match_static_trips(
    conn: &Connection,
    feed: &str,
    rt: &mut RtSnapshot,
    now: i64,
) -> Result<()> {
    let today = local_date(now);
    let days = [date_to_int(today), date_to_int(add_days(today, -1))];
    let mut exists = conn.prepare_cached("SELECT 1 FROM trips WHERE feed = ?1 AND trip_id = ?2")?;
    let mut similar = conn.prepare_cached(
        "SELECT t.trip_id FROM trips t
         WHERE t.feed = ?1 AND t.trip_id > ?2 AND t.trip_id < ?2 || '~' AND length(t.trip_id) = length(?2) + 10
         ORDER BY EXISTS (SELECT 1 FROM service_dates sd WHERE sd.feed = t.feed AND sd.service_id = t.service_id
                          AND sd.date IN (?3, ?4)) DESC, t.trip_id DESC
         LIMIT 1",
    )?;
    let mut cache: HashMap<String, Option<String>> = HashMap::new();
    let mut resolve = |id: &str| -> Result<Option<String>> {
        if let Some(v) = cache.get(id) {
            return Ok(v.clone());
        }
        let found = if exists.exists(params![feed, id])? {
            None
        } else {
            match dated_prefix(id) {
                Some(prefix) => similar
                    .query_row(params![feed, prefix, days[0], days[1]], |r| {
                        r.get::<_, String>(0)
                    })
                    .optional()?,
                None => None,
            }
        };
        cache.insert(id.to_string(), found.clone());
        Ok(found)
    };
    for v in &mut rt.vehicles {
        if let Some(id) = resolve(&v.trip_id)? {
            v.trip_id = id;
        }
    }
    let ids: Vec<String> = rt.trips.keys().cloned().collect();
    for old in ids {
        if let Some(new) = resolve(&old)? {
            if !rt.trips.contains_key(&new) {
                if let Some(t) = rt.trips.remove(&old) {
                    rt.trips.insert(new, t);
                }
            }
        }
    }
    Ok(())
}

/// "0306212026-12-10" → "030621": quita la fecha AAAA-MM-DD del final.
fn dated_prefix(id: &str) -> Option<&str> {
    let cut = id.len().checked_sub(10)?;
    let tail = id.get(cut..)?.as_bytes();
    let ok = tail.iter().enumerate().all(|(i, c)| {
        if i == 4 || i == 7 {
            *c == b'-'
        } else {
            c.is_ascii_digit()
        }
    });
    (ok && cut > 0).then(|| &id[..cut])
}

pub fn alerts(network: RailNetwork, rt: &RtSnapshot, now: i64) -> Vec<ServiceAlert> {
    rt.alerts
        .iter()
        .filter(|a| a.start.is_none_or(|s| s <= now + 86_400) && a.end.is_none_or(|e| e >= now))
        .map(|a| ServiceAlert {
            id: a.id.clone(),
            network,
            header: a.header.clone(),
            description: a.description.clone(),
            start: a.start,
            end: a.end,
            stop_ids: a.stop_ids.clone(),
            route_ids: a.route_ids.clone(),
            trip_ids: a.trip_ids.clone(),
        })
        .collect()
}
