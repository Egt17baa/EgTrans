//! Búsqueda de lugares: estaciones de varias redes del planificador agrupadas.

use std::collections::HashSet;

use rusqlite::{Connection, params};

use super::{PlaceHit, PlaceRef, PlaceStop, PlanNetwork, every_planner_feed, planner_feeds};
use crate::error::{CoreError, Result};
use crate::lines::{TransferLine, bbox};
use crate::queries::{feed_mode, haversine_m, natural_key, placeholders, words_condition};
use crate::text::{normalize, search_words};

/// Distancia máxima entre estaciones de un mismo lugar.
const GROUP_RADIUS_M: f64 = 300.0;

/// Estación visible (sin padre o con un padre que no está en el feed).
const STATION: &str = "s.location_type IN (0, 1)
    AND (s.parent IS NULL OR s.parent = ''
         OR NOT EXISTS (SELECT 1 FROM stops p WHERE p.feed = s.feed AND p.stop_id = s.parent))";

#[derive(Debug, Clone)]
struct Station {
    feed: String,
    stop_id: String,
    name: String,
    norm: String,
    lat: f64,
    lon: f64,
}

/// Lugares cuyo nombre coincide con `query`, uniendo estaciones cercanas de otras redes.
pub fn search_places(conn: &Connection, query: &str, limit: u32) -> Result<Vec<PlaceHit>> {
    search_places_in(conn, query, limit, PlanNetwork::All)
}

/// Como [`search_places`], pero solo con estaciones de las redes de `network`.
pub fn search_places_in(
    conn: &Connection,
    query: &str,
    limit: u32,
    network: PlanNetwork,
) -> Result<Vec<PlaceHit>> {
    let q = normalize(query);
    let words = search_words(query);
    if words.is_empty() || limit == 0 {
        return Ok(vec![]);
    }
    let chosen = planner_feeds(network);
    let n = chosen.len();
    if n == 0 {
        return Ok(vec![]);
    }
    // Se agrupa con todas las redes para que un lugar sea el mismo con cualquier selector.
    let all = every_planner_feed();
    let first_word = 3 + n;
    let all_words = words_condition("s.norm", first_word, words.len());
    let sql = format!(
        "SELECT s.feed, s.stop_id, s.name, s.norm, s.lat, s.lon FROM stops s
         WHERE s.feed IN ({feeds}) AND (({all_words}) OR s.norm LIKE '%' || ?1 || '%')
           AND s.lat IS NOT NULL AND s.lon IS NOT NULL AND {STATION}
         ORDER BY (s.norm LIKE ?1 || '%') DESC, (s.norm LIKE '% ' || ?1 || '%') DESC, length(s.name), s.feed
         LIMIT ?2",
        feeds = placeholders(n, 3),
    );
    let fetch = i64::from(limit).saturating_mul(4);
    let mut args: Vec<&dyn rusqlite::ToSql> = vec![&q, &fetch];
    args.extend(chosen.iter().map(|f| f as &dyn rusqlite::ToSql));
    args.extend(words.iter().map(|w| w as &dyn rusqlite::ToSql));
    let mut st = conn.prepare(&sql)?;
    let candidates: Vec<Station> = st
        .query_map(args.as_slice(), row_to_station)?
        .collect::<rusqlite::Result<_>>()?;

    let mut used: HashSet<(String, String)> = HashSet::new();
    let mut out = Vec::new();
    for c in candidates {
        if out.len() >= limit as usize {
            break;
        }
        if used.contains(&(c.feed.clone(), c.stop_id.clone())) {
            continue;
        }
        let mut group = vec![c.clone()];
        for other in neighbours(conn, &c, &all)? {
            if (other.feed != c.feed || other.stop_id != c.stop_id)
                && same_place(&c, &other)
                && !used.contains(&(other.feed.clone(), other.stop_id.clone()))
                && !group
                    .iter()
                    .any(|g| g.feed == other.feed && g.stop_id == other.stop_id)
            {
                group.push(other);
            }
        }
        for g in &group {
            used.insert((g.feed.clone(), g.stop_id.clone()));
        }
        out.push(hit(conn, &group, &chosen)?);
    }
    Ok(out)
}

/// Estaciones del planificador a menos de [`GROUP_RADIUS_M`] de `s`.
fn neighbours(conn: &Connection, s: &Station, feeds: &[&str]) -> Result<Vec<Station>> {
    let (dlat, dlon) = bbox(s.lat, GROUP_RADIUS_M);
    let sql = format!(
        "SELECT s.feed, s.stop_id, s.name, s.norm, s.lat, s.lon FROM stops s
         WHERE s.feed IN ({feeds}) AND s.lat BETWEEN ?1 AND ?2 AND s.lon BETWEEN ?3 AND ?4
           AND {STATION}
         ORDER BY s.feed, s.stop_id",
        feeds = placeholders(feeds.len(), 5),
    );
    let mut st = conn.prepare_cached(&sql)?;
    let (a, b, c, d) = (s.lat - dlat, s.lat + dlat, s.lon - dlon, s.lon + dlon);
    let mut args: Vec<&dyn rusqlite::ToSql> = vec![&a, &b, &c, &d];
    args.extend(feeds.iter().map(|f| f as &dyn rusqlite::ToSql));
    let rows: Vec<Station> = st
        .query_map(args.as_slice(), row_to_station)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter(|o| haversine_m(s.lat, s.lon, o.lat, o.lon) <= GROUP_RADIUS_M)
        .collect())
}

/// ¿Parada de un cruce de calles («Sol - Sevilla»)?
fn is_crossing(name: &str) -> bool {
    name.contains(" - ") || name.contains(" / ")
}

/// Mismo nombre, o todas las palabras de uno están en el otro («Atocha» y «Atocha Renfe»).
/// Un cruce («Sol - Sevilla») no se junta con una de sus calles sola («Sevilla»).
fn same_place(x: &Station, y: &Station) -> bool {
    let (a, b) = (x.norm.as_str(), y.norm.as_str());
    if a == b {
        return true;
    }
    if is_crossing(&x.name) != is_crossing(&y.name) {
        return false;
    }
    let wa: Vec<&str> = a.split_whitespace().collect();
    let wb: Vec<&str> = b.split_whitespace().collect();
    let (short, long) = if wa.len() <= wb.len() {
        (wa, wb)
    } else {
        (wb, wa)
    };
    !short.is_empty() && short.iter().all(|w| long.contains(w))
}

fn row_to_station(r: &rusqlite::Row<'_>) -> rusqlite::Result<Station> {
    Ok(Station {
        feed: r.get(0)?,
        stop_id: r.get(1)?,
        name: r.get(2)?,
        norm: r.get(3)?,
        lat: r.get(4)?,
        lon: r.get(5)?,
    })
}

/// Lugar del grupo; solo enseña las líneas de las redes `shown`.
fn hit(conn: &Connection, group: &[Station], shown: &[&str]) -> Result<PlaceHit> {
    let first = &group[0];
    // El nombre sale de la parada buscada si es de las redes elegidas; si no, de la
    // más corta de esas redes (no de un autobús cuando se busca en metro).
    let in_shown = |g: &&Station| shown.contains(&g.feed.as_str());
    let name = if in_shown(&first) {
        first.name.clone()
    } else {
        group
            .iter()
            .filter(in_shown)
            .map(|g| g.name.as_str())
            .min_by_key(|n| n.chars().count())
            .unwrap_or(&first.name)
            .to_string()
    };
    let mut lines: Vec<TransferLine> = vec![];
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut st = conn.prepare_cached(
        // `IN` con la parada y sus andenes usa el índice de `stop_routes`; un `OR`
        // recorría todas las paradas de la red (lento con los autobuses).
        "SELECT DISTINCT r.short_name, r.long_name, r.color, r.text_color FROM stop_routes sr
         JOIN routes r ON r.feed = sr.feed AND r.route_id = sr.route_id
         WHERE sr.feed = ?1 AND sr.stop_id IN (
             SELECT ?2 UNION ALL SELECT stop_id FROM stops WHERE feed = ?1 AND parent = ?2)",
    )?;
    for g in group.iter().filter(|g| shown.contains(&g.feed.as_str())) {
        let rows = st.query_map(params![g.feed, g.stop_id], |r| {
            let short: Option<String> = r.get(0)?;
            let long: Option<String> = r.get(1)?;
            Ok(TransferLine {
                feed_id: g.feed.clone(),
                short_name: short
                    .filter(|s| !s.trim().is_empty())
                    .or(long)
                    .unwrap_or_default(),
                color: r.get(2)?,
                text_color: r.get(3)?,
                mode: feed_mode(&g.feed),
            })
        })?;
        for l in rows {
            let l = l?;
            if seen.insert((l.feed_id.clone(), l.short_name.clone())) {
                lines.push(l);
            }
        }
    }
    lines.sort_by(|a, b| {
        (a.mode as u8, &a.feed_id, natural_key(&a.short_name)).cmp(&(
            b.mode as u8,
            &b.feed_id,
            natural_key(&b.short_name),
        ))
    });
    Ok(PlaceHit {
        name,
        place: PlaceRef {
            stops: group
                .iter()
                .map(|g| PlaceStop {
                    feed_id: g.feed.clone(),
                    stop_id: g.stop_id.clone(),
                })
                .collect(),
        },
        lines,
        lat: first.lat,
        lon: first.lon,
    })
}

/// Paradas con hora de un lugar: cada estación y sus andenes (`location_type` 0).
pub fn resolve(conn: &Connection, place: &PlaceRef) -> Result<Vec<(String, String)>> {
    if place.stops.is_empty() {
        return Err(CoreError::not_found("Elige el origen y el destino"));
    }
    let mut out: Vec<(String, String)> = vec![];
    let mut kind =
        conn.prepare_cached("SELECT location_type FROM stops WHERE feed = ?1 AND stop_id = ?2")?;
    let mut children = conn.prepare_cached(
        "SELECT stop_id FROM stops WHERE feed = ?1 AND parent = ?2 AND location_type = 0
         ORDER BY stop_id",
    )?;
    let mut found = false;
    for p in &place.stops {
        // Una red del lugar puede haberse borrado o actualizado: se usa lo que queda.
        let Ok(lt) = kind.query_row(params![p.feed_id, p.stop_id], |r| r.get::<_, i64>(0)) else {
            continue;
        };
        found = true;
        if lt == 0 {
            out.push((p.feed_id.clone(), p.stop_id.clone()));
        }
        for c in children.query_map(params![p.feed_id, p.stop_id], |r| r.get::<_, String>(0))? {
            out.push((p.feed_id.clone(), c?));
        }
    }
    if !found {
        return Err(CoreError::not_found(
            "Una de las estaciones elegidas ya no está en los horarios descargados; búscala de nuevo",
        ));
    }
    out.sort();
    out.dedup();
    Ok(out)
}
