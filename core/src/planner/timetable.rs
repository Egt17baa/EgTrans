//! Horario de un intervalo: los viajes que pasan por las paradas elegidas.
// TEMPORAL: lo usa el RAPTOR (tarea 4); quitar entonces.
#![cfg_attr(not(test), allow(dead_code))]

use std::collections::{BTreeSet, HashSet};

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::Result;
use crate::timeutil::{Date, add_days, date_to_int, local_date, service_day_base};

/// Un viaje concreto con sus horas (epoch) en cada parada.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TripRun {
    pub feed: String,
    pub trip_id: String,
    pub route_id: String,
    pub headsign: Option<String>,
    /// `(stop_id, llegada, salida)` en orden.
    pub stops: Vec<(String, i64, i64)>,
    /// Horas calculadas a partir de frecuencias o de un calendario aproximado.
    pub approximate: bool,
}

/// Filtro de paradas: `(feed, stop_id, coordenadas)`.
pub(crate) type StopFilter<'a> = dyn Fn(&str, &str, Option<(f64, f64)>) -> bool + 'a;

/// Viajes de `feeds` que salen de alguna parada aceptada por `keep_stop` entre `from` y
/// `to` (epoch), sin contar la última parada de cada viaje. Cada viaje lleva todas sus
/// paradas. Se miran el día de servicio anterior (viajes pasada la medianoche) y los
/// del intervalo. Los viajes sin horas fiables (`untimed_trips`) no se usan.
pub(crate) fn load_runs(
    conn: &Connection,
    feeds: &[&str],
    from: i64,
    to: i64,
    keep_stop: &StopFilter<'_>,
) -> Result<Vec<TripRun>> {
    let mut out = Vec::new();
    if to < from {
        return Ok(out);
    }
    for feed in feeds {
        let kept = kept_stops(conn, feed, keep_stop)?;
        if kept.is_empty() {
            continue;
        }
        let approx_calendar: bool = conn
            .query_row(
                "SELECT approx_calendar FROM feeds WHERE feed = ?1",
                [feed],
                |r| r.get::<_, i64>(0),
            )
            .map(|v| v != 0)
            .unwrap_or(false);
        let mut date = add_days(local_date(from), -1);
        let last = local_date(to);
        while date <= last {
            load_day(conn, feed, date, from, to, &kept, approx_calendar, &mut out)?;
            date = add_days(date, 1);
        }
    }
    out.sort_by(|a, b| {
        (a.stops.first().map(|s| s.2), &a.feed, &a.trip_id).cmp(&(
            b.stops.first().map(|s| s.2),
            &b.feed,
            &b.trip_id,
        ))
    });
    Ok(out)
}

fn kept_stops(
    conn: &Connection,
    feed: &str,
    keep_stop: &StopFilter<'_>,
) -> Result<HashSet<String>> {
    let mut st = conn.prepare_cached(
        "SELECT stop_id, lat, lon FROM stops WHERE feed = ?1 AND location_type = 0",
    )?;
    let rows = st.query_map([feed], |r| {
        let lat: Option<f64> = r.get(1)?;
        let lon: Option<f64> = r.get(2)?;
        Ok((r.get::<_, String>(0)?, lat.zip(lon)))
    })?;
    let mut kept = HashSet::new();
    for row in rows {
        let (id, pos) = row?;
        if keep_stop(feed, &id, pos) {
            kept.insert(id);
        }
    }
    Ok(kept)
}

/// ¿Sale de una parada aceptada dentro del intervalo (sin contar la última parada)?
fn departs_in(stops: &[(String, i64, i64)], kept: &HashSet<String>, from: i64, to: i64) -> bool {
    let n = stops.len();
    n >= 2
        && stops[..n - 1]
            .iter()
            .any(|(s, _, dep)| (from..=to).contains(dep) && kept.contains(s))
}

#[allow(clippy::too_many_arguments)]
fn load_day(
    conn: &Connection,
    feed: &str,
    date: Date,
    from: i64,
    to: i64,
    kept: &HashSet<String>,
    approx_calendar: bool,
    out: &mut Vec<TripRun>,
) -> Result<()> {
    let base = service_day_base(date);
    let dint = date_to_int(date);
    let (lo, hi) = (from - base, to - base);
    if hi < 0 {
        return Ok(());
    }
    let mut services =
        conn.prepare_cached("SELECT service_id FROM service_dates WHERE feed = ?1 AND date = ?2")?;
    let active: HashSet<String> = services
        .query_map(params![feed, dint], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if active.is_empty() {
        return Ok(());
    }
    let mut info = conn.prepare_cached(
        "SELECT t.route_id, t.service_id, t.headsign,
                EXISTS (SELECT 1 FROM frequencies f WHERE f.feed = t.feed AND f.trip_id = t.trip_id),
                EXISTS (SELECT 1 FROM untimed_trips u WHERE u.feed = t.feed AND u.trip_id = t.trip_id)
         FROM trips t WHERE t.feed = ?1 AND t.trip_id = ?2",
    )?;

    // Viajes con horario fijo que pasan por una parada aceptada en el intervalo.
    let mut by_stop = conn.prepare_cached(
        "SELECT DISTINCT trip_id FROM stop_times WHERE feed = ?1 AND stop_id = ?2 AND dep BETWEEN ?3 AND ?4",
    )?;
    let mut candidates: BTreeSet<String> = BTreeSet::new();
    for stop in kept {
        for id in by_stop.query_map(params![feed, stop, lo, hi], |r| r.get::<_, String>(0))? {
            candidates.insert(id?);
        }
    }
    for trip_id in candidates {
        let Some((route_id, service, headsign, freq, untimed)) = info
            .query_row(params![feed, trip_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, bool>(3)?,
                    r.get::<_, bool>(4)?,
                ))
            })
            .optional()?
        else {
            continue;
        };
        if freq || untimed || !active.contains(&service) {
            continue;
        }
        let stops: Vec<(String, i64, i64)> = trip_times(conn, feed, &trip_id)?
            .into_iter()
            .map(|(s, a, d)| (s, base + a, base + d))
            .collect();
        if departs_in(&stops, kept, from, to) {
            out.push(TripRun {
                feed: feed.to_string(),
                trip_id,
                route_id,
                headsign,
                stops,
                approximate: approx_calendar,
            });
        }
    }

    // Viajes plantilla con frecuencias: una salida cada `headway` entre `start` y `end`.
    let mut freqs = conn.prepare_cached(
        "SELECT f.trip_id, f.start, f.end, f.headway, t.route_id, t.service_id, t.headsign
         FROM frequencies f JOIN trips t ON t.feed = f.feed AND t.trip_id = f.trip_id
         WHERE f.feed = ?1 AND f.headway > 0 ORDER BY f.trip_id, f.start",
    )?;
    let rows: Vec<FreqRow> = freqs
        .query_map([feed], |r| {
            Ok(FreqRow {
                trip_id: r.get(0)?,
                start: r.get(1)?,
                end: r.get(2)?,
                headway: r.get(3)?,
                route_id: r.get(4)?,
                service: r.get(5)?,
                headsign: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    for FreqRow {
        trip_id,
        start,
        end,
        headway,
        route_id,
        service,
        headsign,
    } in rows
    {
        if !active.contains(&service) {
            continue;
        }
        let template = trip_times(conn, feed, &trip_id)?;
        let Some(t0) = template.iter().map(|s| s.2).min() else {
            continue;
        };
        let offs: Vec<(String, i64, i64)> = template
            .into_iter()
            .map(|(s, a, d)| (s, a - t0, d - t0))
            .collect();
        let n = offs.len();
        if n < 2 || !offs[..n - 1].iter().any(|s| kept.contains(&s.0)) {
            continue;
        }
        let min_off = offs[..n - 1].iter().map(|s| s.2).min().unwrap_or(0);
        let max_off = offs[..n - 1].iter().map(|s| s.2).max().unwrap_or(0);
        // Salidas t con t + off dentro de [lo, hi] para alguna parada.
        let first_k = ((lo - max_off - start).max(0) + headway - 1) / headway;
        let mut k = first_k;
        loop {
            let t = start + k * headway;
            if t >= end || t + min_off > hi {
                break;
            }
            let stops: Vec<(String, i64, i64)> = offs
                .iter()
                .map(|(s, a, d)| (s.clone(), base + t + a, base + t + d))
                .collect();
            if departs_in(&stops, kept, from, to) {
                out.push(TripRun {
                    feed: feed.to_string(),
                    trip_id: trip_id.clone(),
                    route_id: route_id.clone(),
                    headsign: headsign.clone(),
                    stops,
                    approximate: true,
                });
            }
            k += 1;
        }
    }
    Ok(())
}

/// Fila de `frequencies` con los datos de su viaje plantilla.
struct FreqRow {
    trip_id: String,
    start: i64,
    end: i64,
    headway: i64,
    route_id: String,
    service: String,
    headsign: Option<String>,
}

/// Paradas de un viaje en orden, con horas en segundos del día de servicio.
fn trip_times(conn: &Connection, feed: &str, trip_id: &str) -> Result<Vec<(String, i64, i64)>> {
    let mut st = conn.prepare_cached(
        "SELECT stop_id, arr, dep FROM stop_times WHERE feed = ?1 AND trip_id = ?2 ORDER BY seq",
    )?;
    let rows = st
        .query_map(params![feed, trip_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeutil::{Date, local_epoch};

    fn db() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.sqlite")).unwrap();
        (dir, conn)
    }

    fn day() -> Date {
        Date::new(2026, 12, 11).unwrap()
    }

    fn at(d: Date, h: i8, m: i8) -> i64 {
        local_epoch(d, h, m)
    }

    fn hms(h: i64, m: i64) -> i64 {
        h * 3600 + m * 60
    }

    /// Red mínima: paradas A, B y C de la red `feed` y un servicio activo el día dado.
    fn network(conn: &Connection, feed: &str, dates: &[i64]) {
        for (id, lat) in [("A", 40.40), ("B", 40.41), ("C", 40.42)] {
            conn.execute(
                "INSERT INTO stops(feed, stop_id, name, norm, lat, lon) VALUES (?1, ?2, ?2, ?2, ?3, -3.7)",
                rusqlite::params![feed, id, lat],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO routes(feed, route_id, short_name, route_type) VALUES (?1, 'R', 'L1', 1)",
            [feed],
        )
        .unwrap();
        for d in dates {
            conn.execute(
                "INSERT INTO service_dates(feed, service_id, date) VALUES (?1, 'S', ?2)",
                rusqlite::params![feed, d],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO feeds(feed, imported_at, window_start, window_end) VALUES (?1, 0, 20261210, 20261214)",
            [feed],
        )
        .unwrap();
    }

    fn trip(conn: &Connection, feed: &str, id: &str, times: &[(&str, i64)]) {
        conn.execute(
            "INSERT INTO trips(feed, trip_id, route_id, service_id, headsign) VALUES (?1, ?2, 'R', 'S', 'C')",
            rusqlite::params![feed, id],
        )
        .unwrap();
        for (i, (stop, t)) in times.iter().enumerate() {
            conn.execute(
                "INSERT INTO stop_times(feed, trip_id, seq, stop_id, arr, dep) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
                rusqlite::params![feed, id, i as i64 + 1, stop, t],
            )
            .unwrap();
        }
    }

    fn all(_: &str, _: &str, _: Option<(f64, f64)>) -> bool {
        true
    }

    #[test]
    fn frequencies_are_expanded_inside_the_window() {
        let (_d, conn) = db();
        network(&conn, "crtm-metro", &[20261211]);
        trip(
            &conn,
            "crtm-metro",
            "T",
            &[("A", hms(6, 0)), ("B", hms(6, 5))],
        );
        conn.execute(
            "INSERT INTO frequencies(feed, trip_id, start, end, headway) VALUES ('crtm-metro', 'T', ?1, ?2, 600)",
            [hms(8, 0), hms(9, 0)],
        )
        .unwrap();
        let d = day();
        let runs = load_runs(&conn, &["crtm-metro"], at(d, 8, 5), at(d, 8, 35), &all).unwrap();
        let starts: Vec<i64> = runs.iter().map(|r| r.stops[0].2).collect();
        assert_eq!(starts, vec![at(d, 8, 10), at(d, 8, 20), at(d, 8, 30)]);
        assert!(runs.iter().all(|r| r.approximate));
        assert_eq!(runs[0].stops[1].1, at(d, 8, 15));
    }

    #[test]
    fn previous_service_day_trips_after_midnight() {
        let (_d, conn) = db();
        network(&conn, "renfe-cercanias", &[20261211]);
        trip(
            &conn,
            "renfe-cercanias",
            "N",
            &[("A", hms(24, 10)), ("B", hms(24, 20))],
        );
        let next = Date::new(2026, 12, 12).unwrap();
        let runs = load_runs(
            &conn,
            &["renfe-cercanias"],
            at(next, 0, 0),
            at(next, 0, 30),
            &all,
        )
        .unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].stops[0].2, at(next, 0, 10));
        assert!(!runs[0].approximate);
    }

    #[test]
    fn untimed_trip_is_never_used() {
        let (_d, conn) = db();
        network(&conn, "renfe-cercanias", &[20261211]);
        trip(
            &conn,
            "renfe-cercanias",
            "U",
            &[("A", hms(8, 10)), ("B", hms(8, 10)), ("C", hms(8, 10))],
        );
        conn.execute(
            "INSERT INTO untimed_trips(feed, trip_id, first_seq) VALUES ('renfe-cercanias', 'U', 1)",
            [],
        )
        .unwrap();
        let d = day();
        let runs = load_runs(&conn, &["renfe-cercanias"], at(d, 8, 0), at(d, 9, 0), &all).unwrap();
        assert!(runs.is_empty(), "{runs:?}");
    }

    #[test]
    fn stops_outside_keep_are_not_loaded() {
        let (_d, conn) = db();
        network(&conn, "renfe-cercanias", &[20261211]);
        trip(
            &conn,
            "renfe-cercanias",
            "X",
            &[("A", hms(8, 10)), ("B", hms(8, 20))],
        );
        trip(
            &conn,
            "renfe-cercanias",
            "Y",
            &[("B", hms(8, 30)), ("C", hms(8, 40))],
        );
        let d = day();
        let only_a = |_: &str, s: &str, _: Option<(f64, f64)>| s == "A";
        let runs = load_runs(
            &conn,
            &["renfe-cercanias"],
            at(d, 8, 0),
            at(d, 9, 0),
            &only_a,
        )
        .unwrap();
        let ids: Vec<&str> = runs.iter().map(|r| r.trip_id.as_str()).collect();
        assert_eq!(ids, vec!["X"]);
        // Un viaje lleva todas sus paradas, aunque alguna quede fuera del filtro.
        assert_eq!(runs[0].stops.len(), 2);
        assert_eq!(runs[0].headsign.as_deref(), Some("C"));
    }

    #[test]
    fn approximate_calendar_marks_every_run() {
        let (_d, conn) = db();
        network(&conn, "crtm-metro-ligero", &[20261211]);
        conn.execute(
            "UPDATE feeds SET approx_calendar = 1 WHERE feed = 'crtm-metro-ligero'",
            [],
        )
        .unwrap();
        trip(
            &conn,
            "crtm-metro-ligero",
            "Z",
            &[("A", hms(8, 10)), ("B", hms(8, 20))],
        );
        let d = day();
        let runs = load_runs(
            &conn,
            &["crtm-metro-ligero"],
            at(d, 8, 0),
            at(d, 9, 0),
            &all,
        )
        .unwrap();
        assert_eq!(runs.len(), 1);
        assert!(runs[0].approximate);
    }
}
