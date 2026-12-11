//! Líneas: lista de líneas de cada red, sus paradas en orden por sentido
//! y los transbordos de cada parada (en la misma red y con otras redes).

use std::collections::{HashMap, HashSet};

use rusqlite::types::Value;
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};

use crate::catalog::TransportMode;
use crate::error::{CoreError, Result};
use crate::queries::{feed_mode, haversine_m, natural_key, placeholders};

const CERCANIAS: &str = "renfe-cercanias";
const LARGA_DISTANCIA: &str = "renfe-ld";
/// Redes que publican una ruta por variante (Metrovalencia) o pueden hacerlo (TMB):
/// sus líneas se agrupan por número.
const BY_NUMBER: [&str; 2] = ["fgv-metrovalencia", "tmb-metro"];
/// En Metrovalencia el tranvía va en el mismo feed que el metro: secciones aparte.
const METROVALENCIA: &str = "fgv-metrovalencia";
/// Distancia máxima para considerar transbordo entre redes distintas.
const TRANSFER_RADIUS_M: f64 = 250.0;
/// Máximo de recorridos (sentidos y variantes) que se muestran por línea.
const MAX_PATTERNS: usize = 10;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LineInfo {
    pub feed_id: String,
    /// Identificador estable de la línea para `line_details`.
    pub line_id: String,
    /// Agrupación: núcleo de Cercanías, tipo de tren en larga distancia o vacío.
    pub section: String,
    pub short_name: String,
    pub long_name: Option<String>,
    pub color: Option<String>,
    pub text_color: Option<String>,
    pub mode: TransportMode,
    /// `false` si la fuente oficial no publica horarios de esta línea (no se pueden listar sus paradas).
    pub has_schedule: bool,
    /// Sin horarios, pero con el recorrido de los itinerarios del CRTM.
    pub has_itinerary: bool,
}

/// Línea con la que se puede hacer transbordo.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TransferLine {
    pub feed_id: String,
    pub short_name: String,
    pub color: Option<String>,
    pub text_color: Option<String>,
    pub mode: TransportMode,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LineStop {
    pub feed_id: String,
    /// Estación (o parada si no tiene estación padre); vale para `departures`.
    pub stop_id: String,
    pub name: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub transfers: Vec<TransferLine>,
}

/// Un recorrido de la línea: un sentido o una variante (p. ej. un ramal).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LinePattern {
    pub origin: String,
    pub destination: String,
    /// Segunda parada, para distinguir los dos sentidos de una línea circular.
    pub via: Option<String>,
    /// Viajes programados que hacen este recorrido en la ventana descargada.
    pub trips: u32,
    pub stops: Vec<LineStop>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LineDetails {
    pub line: LineInfo,
    pub patterns: Vec<LinePattern>,
}

/// Nombre del núcleo de Cercanías a partir de los dos primeros dígitos del route_id de Renfe.
fn nucleo_name(code: &str) -> String {
    match code {
        "10" => "Madrid",
        "20" => "Asturias",
        "30" => "Sevilla",
        "31" => "Cádiz",
        "32" => "Málaga",
        "40" => "Valencia",
        "41" => "Murcia/Alicante",
        "45" => "Cartagena",
        "46" => "Ferrol",
        "47" => "León",
        "50" | "51" => "Rodalies de Catalunya",
        "60" => "Bilbao",
        "61" => "San Sebastián",
        "62" => "Santander",
        "70" => "Zaragoza",
        other => return format!("Núcleo {other}"),
    }
    .to_string()
}

/// Orden de las secciones: Madrid primero entre los núcleos; en larga distancia, de más
/// rápido a más lento. Dentro del mismo rango, orden alfabético.
fn section_rank(feed: &str, section: &str) -> u8 {
    const LD: [&str; 9] = [
        "AVE",
        "AVE Euromed",
        "AVLO",
        "Alvia",
        "Euromed",
        "Intercity",
        "AVANT",
        "AVANT EXP",
        "MD",
    ];
    match feed {
        CERCANIAS => u8::from(section != "Madrid"),
        METROVALENCIA => u8::from(section != "Metro"),
        LARGA_DISTANCIA => LD
            .iter()
            .position(|c| c.eq_ignore_ascii_case(section))
            .map_or(u8::MAX, |i| u8::try_from(i).unwrap_or(u8::MAX)),
        _ => 0,
    }
}

/// Rellena `stop_routes` en feeds importados con versiones anteriores de la app.
pub fn ensure_stop_routes(conn: &Connection) -> Result<()> {
    let mut st = conn.prepare(
        "SELECT f.feed FROM feeds f WHERE NOT EXISTS (SELECT 1 FROM stop_routes s WHERE s.feed = f.feed)",
    )?;
    let missing: Vec<String> = st
        .query_map([], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    for feed in missing {
        crate::db::build_stop_routes(conn, &feed)?;
    }
    Ok(())
}

struct RouteRow {
    route_id: String,
    short_name: String,
    long_name: Option<String>,
    color: Option<String>,
    text_color: Option<String>,
    route_type: i64,
    has_trips: bool,
    has_itinerary: bool,
}

fn all_routes(conn: &Connection, feed: &str) -> Result<Vec<RouteRow>> {
    let mut st = conn.prepare(
        "SELECT r.route_id, COALESCE(r.short_name, ''), r.long_name, r.color, r.text_color, r.route_type,
                EXISTS (SELECT 1 FROM trips t WHERE t.feed = r.feed AND t.route_id = r.route_id),
                EXISTS (SELECT 1 FROM line_itineraries i WHERE i.feed = r.feed AND i.route_id = r.route_id)
         FROM routes r WHERE r.feed = ?1",
    )?;
    let rows = st
        .query_map([feed], |r| {
            Ok(RouteRow {
                route_id: r.get(0)?,
                short_name: r.get(1)?,
                long_name: r.get(2)?,
                color: r.get(3)?,
                text_color: r.get(4)?,
                route_type: r.get(5)?,
                has_trips: r.get(6)?,
                has_itinerary: r.get(7)?,
            })
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(rows)
}

/// Clave de línea: en Cercanías se juntan los dos sentidos (route_id distintos) de cada línea y núcleo.
fn line_key(feed: &str, r: &RouteRow) -> (String, String) {
    if feed == CERCANIAS && r.route_id.len() >= 2 && r.route_id.is_char_boundary(2) {
        let code = &r.route_id[..2];
        (format!("{code}|{}", r.short_name), nucleo_name(code))
    } else if feed == LARGA_DISTANCIA {
        (r.route_id.clone(), r.short_name.clone())
    } else if BY_NUMBER.contains(&feed) && !r.short_name.is_empty() {
        (format!("n|{}", r.short_name), String::new())
    } else {
        (r.route_id.clone(), String::new())
    }
}

fn route_ids_for_line(conn: &Connection, feed: &str, line_id: &str) -> Result<Vec<String>> {
    let ids: Vec<String> = all_routes(conn, feed)?
        .into_iter()
        .filter(|r| line_key(feed, r).0 == line_id)
        .map(|r| r.route_id)
        .collect();
    if ids.is_empty() {
        return Err(CoreError::not_found(format!("línea {line_id}")));
    }
    Ok(ids)
}

/// Origen y destino del viaje más largo de cada grupo de rutas.
fn endpoints_by_route(
    conn: &Connection,
    feed: &str,
) -> Result<HashMap<String, (String, String, i64)>> {
    let mut st = conn.prepare(
        "SELECT t.route_id, t.trip_id, COUNT(*) FROM trips t
         JOIN stop_times st ON st.feed = t.feed AND st.trip_id = t.trip_id
         WHERE t.feed = ?1 GROUP BY t.trip_id",
    )?;
    let mut best: HashMap<String, (String, i64)> = HashMap::new();
    for row in st.query_map([feed], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })? {
        let (route, trip, n) = row?;
        let e = best.entry(route).or_insert_with(|| (trip.clone(), n));
        if n > e.1 {
            *e = (trip, n);
        }
    }
    let mut first = conn.prepare_cached(
        "SELECT s.name FROM stop_times x JOIN stops s ON s.feed = x.feed AND s.stop_id = x.stop_id
         WHERE x.feed = ?1 AND x.trip_id = ?2 ORDER BY x.seq ASC LIMIT 1",
    )?;
    let mut last = conn.prepare_cached(
        "SELECT s.name FROM stop_times x JOIN stops s ON s.feed = x.feed AND s.stop_id = x.stop_id
         WHERE x.feed = ?1 AND x.trip_id = ?2 ORDER BY x.seq DESC LIMIT 1",
    )?;
    let mut out = HashMap::new();
    for (route, (trip, n)) in best {
        let a: Option<String> = first
            .query_row(params![feed, trip], |r| r.get(0))
            .optional()?;
        let b: Option<String> = last
            .query_row(params![feed, trip], |r| r.get(0))
            .optional()?;
        if let (Some(a), Some(b)) = (a, b) {
            out.insert(route, (a, b, n));
        }
    }
    Ok(out)
}

/// Línea que pasa por una estación que coincide con la búsqueda.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LineStopMatch {
    pub line_id: String,
    /// Nombre de la estación encontrada, para mostrar «Pasa por …».
    pub stop_name: String,
}

/// Líneas de una red que pasan por alguna estación cuyo nombre coincide con `query`
/// (por palabras, sin «de», «la»...). Una entrada por línea, con la estación de nombre más corto.
pub fn lines_through_stops(
    conn: &Connection,
    feed: &str,
    query: &str,
) -> Result<Vec<LineStopMatch>> {
    let words = crate::text::search_words(query);
    if words.is_empty() {
        return Ok(vec![]);
    }
    ensure_stop_routes(conn)?;
    let cond = crate::queries::words_condition("s.norm", 2, words.len());
    let sql = format!(
        // Una fila por ruta, con su estación de nombre más corto (SQLite toma `s.name`
        // de la fila que da el mínimo).
        "SELECT sr.route_id, s.name, MIN(length(s.name)) AS len FROM stops s
         JOIN stop_routes sr ON sr.feed = s.feed AND sr.stop_id = s.stop_id
         WHERE s.feed = ?1 AND {cond}
         GROUP BY sr.route_id
         ORDER BY len, s.name"
    );
    let mut args: Vec<&dyn rusqlite::ToSql> = vec![&feed];
    args.extend(words.iter().map(|w| w as &dyn rusqlite::ToSql));
    let mut st = conn.prepare(&sql)?;
    let hits: Vec<(String, String)> = st
        .query_map(args.as_slice(), |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if hits.is_empty() {
        return Ok(vec![]);
    }
    let keys: HashMap<String, String> = all_routes(conn, feed)?
        .iter()
        .map(|r| (r.route_id.clone(), line_key(feed, r).0))
        .collect();
    let mut seen = std::collections::HashSet::new();
    Ok(hits
        .into_iter()
        .filter_map(|(route, stop_name)| {
            let line_id = keys.get(&route)?.clone();
            seen.insert(line_id.clone())
                .then_some(LineStopMatch { line_id, stop_name })
        })
        .collect())
}

/// Líneas de una red, ordenadas por sección y número.
/// Votos de las variantes de una línea agrupada por número.
#[derive(Default)]
struct Votes {
    color: HashMap<(Option<String>, Option<String>), u32>,
    tram: HashMap<bool, u32>,
}

/// La opción con más votos (empates: la menor, para que el resultado sea estable).
fn winner<K: Ord>(votes: HashMap<K, u32>) -> Option<(K, u32)> {
    votes
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
}

pub fn lines(conn: &Connection, feed: &str) -> Result<Vec<LineInfo>> {
    // Renfe publica muchas rutas sin servicio en los días descargados: se omiten. En el resto
    // se muestran todas, avisando si la fuente no trae horarios (p. ej. una línea cerrada por obras).
    let renfe = feed == CERCANIAS || feed == LARGA_DISTANCIA;
    let routes: Vec<RouteRow> = all_routes(conn, feed)?
        .into_iter()
        .filter(|r| r.has_trips || !renfe)
        .collect();
    // En Renfe el nombre largo falta o es poco útil: se calcula con el recorrido más largo.
    // En las redes agrupadas por número, el de cada variante tampoco sirve para la línea.
    let by_number = BY_NUMBER.contains(&feed);
    let endpoints = if feed == CERCANIAS || feed == LARGA_DISTANCIA || by_number {
        endpoints_by_route(conn, feed)?
    } else {
        HashMap::new()
    };
    let mode = feed_mode(feed);
    let mut by_key: HashMap<String, LineInfo> = HashMap::new();
    let mut order: Vec<String> = vec![];
    // Por línea: recorrido más largo visto y votos de color y de tipo (metro o tranvía).
    let mut longest: HashMap<String, i64> = HashMap::new();
    let mut votes: HashMap<String, Votes> = HashMap::new();
    for r in &routes {
        let (key, section) = line_key(feed, r);
        let ends = endpoints.get(&r.route_id);
        let long_name = ends
            .map(|(a, b, _)| {
                if feed == CERCANIAS || by_number {
                    format!("{a} ⇄ {b}")
                } else {
                    format!("{a} → {b}")
                }
            })
            .or_else(|| r.long_name.clone().filter(|n| !n.trim().is_empty()));
        if by_number {
            // Las variantes sin viajes no votan si la línea tiene alguna con viajes.
            let w = if r.has_trips { 1000 } else { 1 };
            let v = votes.entry(key.clone()).or_default();
            *v.color
                .entry((r.color.clone(), r.text_color.clone()))
                .or_default() += w;
            *v.tram.entry(r.route_type == 0).or_default() += w;
        }
        match by_key.get_mut(&key) {
            Some(existing) => {
                let len = ends.map_or(0, |e| e.2);
                if existing.long_name.is_none()
                    || (by_number && len > longest.get(&key).copied().unwrap_or(0))
                {
                    if long_name.is_some() {
                        existing.long_name = long_name;
                        longest.insert(key.clone(), len);
                    }
                }
                existing.has_schedule |= r.has_trips;
                existing.has_itinerary |= r.has_itinerary;
            }
            None => {
                order.push(key.clone());
                longest.insert(key.clone(), ends.map_or(0, |e| e.2));
                by_key.insert(
                    key.clone(),
                    LineInfo {
                        feed_id: feed.to_string(),
                        line_id: key,
                        section,
                        short_name: r.short_name.clone(),
                        long_name,
                        color: r.color.clone(),
                        text_color: r.text_color.clone(),
                        mode,
                        has_schedule: r.has_trips,
                        has_itinerary: r.has_itinerary,
                    },
                );
            }
        }
    }
    for (key, v) in votes {
        let Some(line) = by_key.get_mut(&key) else {
            continue;
        };
        if let Some(((color, text), _)) = winner(v.color) {
            line.color = color;
            line.text_color = text;
        }
        if feed == METROVALENCIA {
            let tram = winner(v.tram).is_some_and(|(t, _)| t);
            line.section = if tram { "Tranvía" } else { "Metro" }.to_string();
            if tram {
                line.mode = TransportMode::MetroLigero;
            }
        }
    }
    let mut out: Vec<LineInfo> = order
        .into_iter()
        .filter_map(|k| by_key.remove(&k))
        .map(|mut l| {
            // Con horarios, el itinerario no se usa.
            l.has_itinerary &= !l.has_schedule;
            l
        })
        .collect();
    out.sort_by(|a, b| {
        (
            section_rank(feed, &a.section),
            a.section.as_str(),
            natural_key(&a.short_name),
            a.long_name.as_deref(),
        )
            .cmp(&(
                section_rank(feed, &b.section),
                b.section.as_str(),
                natural_key(&b.short_name),
                b.long_name.as_deref(),
            ))
    });
    Ok(out)
}

#[derive(Clone)]
struct Station {
    id: String,
    name: String,
    lat: Option<f64>,
    lon: Option<f64>,
}

/// Radio para unir andenes sin estación padre con la estación del mismo nombre.
pub(crate) const SAME_STATION_RADIUS_M: f64 = 300.0;

/// Estación (padre) de cada parada, con su nombre y coordenadas.
///
/// Algunos feeds dejan andenes sin `parent_station` (p. ej. la línea 1 en Pacífico):
/// en ese caso se busca una estación del mismo nombre a poca distancia.
fn stations_for(
    conn: &Connection,
    feed: &str,
    stop_ids: &HashSet<String>,
) -> Result<HashMap<String, Station>> {
    let mut st = conn.prepare_cached(
        "SELECT COALESCE(p.stop_id, s.stop_id), COALESCE(p.name, s.name), COALESCE(p.lat, s.lat), COALESCE(p.lon, s.lon),
                s.parent IS NULL AND s.location_type = 0, s.norm
         FROM stops s LEFT JOIN stops p ON p.feed = s.feed AND p.stop_id = s.parent
         WHERE s.feed = ?1 AND s.stop_id = ?2",
    )?;
    let mut twin = conn.prepare_cached(
        "SELECT stop_id, name, lat, lon FROM stops
         WHERE feed = ?1 AND location_type = 1 AND norm = ?2 AND lat BETWEEN ?3 AND ?4 AND lon BETWEEN ?5 AND ?6",
    )?;
    let mut out = HashMap::new();
    for id in stop_ids {
        let row = st
            .query_row(params![feed, id], |r| {
                Ok((
                    Station {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        lat: r.get(2)?,
                        lon: r.get(3)?,
                    },
                    r.get::<_, bool>(4)?,
                    r.get::<_, String>(5)?,
                ))
            })
            .optional()?;
        let Some((mut station, orphan, norm)) = row else {
            continue;
        };
        if let (true, Some(lat), Some(lon)) = (orphan, station.lat, station.lon) {
            let (dlat, dlon) = bbox(lat, SAME_STATION_RADIUS_M);
            let found = twin
                .query_map(params![feed, norm, lat - dlat, lat + dlat, lon - dlon, lon + dlon], |r| {
                    Ok(Station { id: r.get(0)?, name: r.get(1)?, lat: r.get(2)?, lon: r.get(3)? })
                })?
                .filter_map(std::result::Result::ok)
                .filter(|t| matches!((t.lat, t.lon), (Some(a), Some(b)) if haversine_m(lat, lon, a, b) <= SAME_STATION_RADIUS_M))
                .min_by(|a, b| {
                    let da = haversine_m(lat, lon, a.lat.unwrap_or(lat), a.lon.unwrap_or(lon));
                    let db = haversine_m(lat, lon, b.lat.unwrap_or(lat), b.lon.unwrap_or(lon));
                    da.total_cmp(&db)
                });
            if let Some(t) = found {
                station = t;
            }
        }
        out.insert(id.clone(), station);
    }
    Ok(out)
}

/// Márgenes en grados de latitud y longitud para un radio en metros.
pub(crate) fn bbox(lat: f64, radius_m: f64) -> (f64, f64) {
    let dlat = radius_m / 111_000.0;
    (dlat, dlat / lat.to_radians().cos().max(0.2))
}

struct Transfers<'a> {
    conn: &'a Connection,
    feed: &'a str,
    own_routes: HashSet<String>,
    other_feeds: Vec<String>,
    cache: HashMap<String, Vec<TransferLine>>,
}

impl Transfers<'_> {
    fn badge(feed: &str, r: &rusqlite::Row<'_>) -> rusqlite::Result<(String, TransferLine)> {
        let route: String = r.get(0)?;
        Ok((
            route,
            TransferLine {
                feed_id: feed.to_string(),
                short_name: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                color: r.get(2)?,
                text_color: r.get(3)?,
                mode: feed_mode(feed),
            },
        ))
    }

    fn at(&mut self, station: &Station) -> Result<Vec<TransferLine>> {
        if let Some(t) = self.cache.get(&station.id) {
            return Ok(t.clone());
        }
        let mut seen: HashSet<(String, String)> = HashSet::new();
        let mut same: Vec<TransferLine> = vec![];
        let mut st = self.conn.prepare_cached(
            "SELECT DISTINCT r.route_id, r.short_name, r.color, r.text_color FROM stops s
             JOIN stop_routes sr ON sr.feed = s.feed AND sr.stop_id = s.stop_id
             JOIN routes r ON r.feed = sr.feed AND r.route_id = sr.route_id
             WHERE s.feed = ?1 AND (s.stop_id = ?2 OR s.parent = ?2)",
        )?;
        let mut rows: Vec<(String, TransferLine)> = st
            .query_map(params![self.feed, station.id], |r| {
                Self::badge(self.feed, r)
            })?
            .collect::<std::result::Result<_, _>>()?;
        // Andenes del mismo nombre cerca, aunque no cuelguen de la estación.
        if let (Some(lat), Some(lon)) = (station.lat, station.lon) {
            let (dlat, dlon) = bbox(lat, SAME_STATION_RADIUS_M);
            let mut twins = self.conn.prepare_cached(
                "SELECT DISTINCT r.route_id, r.short_name, r.color, r.text_color FROM stops s
                 JOIN stop_routes sr ON sr.feed = s.feed AND sr.stop_id = s.stop_id
                 JOIN routes r ON r.feed = sr.feed AND r.route_id = sr.route_id
                 WHERE s.feed = ?1 AND s.lat BETWEEN ?2 AND ?3 AND s.lon BETWEEN ?4 AND ?5
                   AND s.norm IN (SELECT c.norm FROM stops c WHERE c.feed = ?1 AND (c.stop_id = ?6 OR c.parent = ?6))",
            )?;
            for row in twins.query_map(
                params![
                    self.feed,
                    lat - dlat,
                    lat + dlat,
                    lon - dlon,
                    lon + dlon,
                    station.id
                ],
                |r| Self::badge(self.feed, r),
            )? {
                rows.push(row?);
            }
        }
        for (route, badge) in rows {
            if !self.own_routes.contains(&route)
                && !badge.short_name.is_empty()
                && seen.insert((badge.feed_id.clone(), badge.short_name.clone()))
            {
                same.push(badge);
            }
        }
        same.sort_by_key(|b| natural_key(&b.short_name));

        let mut other: Vec<TransferLine> = vec![];
        if let (Some(lat), Some(lon)) = (station.lat, station.lon) {
            let (dlat, dlon) = bbox(lat, TRANSFER_RADIUS_M);
            let mut near = self.conn.prepare_cached(
                "SELECT DISTINCT r.route_id, r.short_name, r.color, r.text_color, s.lat, s.lon FROM stops s
                 JOIN stop_routes sr ON sr.feed = s.feed AND sr.stop_id = s.stop_id
                 JOIN routes r ON r.feed = sr.feed AND r.route_id = sr.route_id
                 WHERE s.feed = ?1 AND s.lat BETWEEN ?2 AND ?3 AND s.lon BETWEEN ?4 AND ?5",
            )?;
            for feed in &self.other_feeds {
                let rows = near.query_map(
                    params![feed, lat - dlat, lat + dlat, lon - dlon, lon + dlon],
                    |r| {
                        Ok((
                            Self::badge(feed, r)?,
                            r.get::<_, f64>(4)?,
                            r.get::<_, f64>(5)?,
                        ))
                    },
                )?;
                let mut found: Vec<TransferLine> = vec![];
                for row in rows {
                    let ((_, badge), slat, slon) = row?;
                    if haversine_m(lat, lon, slat, slon) <= TRANSFER_RADIUS_M
                        && !badge.short_name.is_empty()
                        && seen.insert((badge.feed_id.clone(), badge.short_name.clone()))
                    {
                        found.push(badge);
                    }
                }
                found.sort_by_key(|b| natural_key(&b.short_name));
                other.extend(found);
            }
        }
        same.extend(other);
        self.cache.insert(station.id.clone(), same.clone());
        Ok(same)
    }
}

/// Orden de las redes al mostrar transbordos con otras redes.
fn mode_rank(m: TransportMode) -> u8 {
    match m {
        TransportMode::Metro => 0,
        TransportMode::MetroLigero => 1,
        TransportMode::Cercanias => 2,
        TransportMode::LargaDistancia => 3,
        TransportMode::BusUrbano => 4,
        TransportMode::BusInterurbano => 5,
    }
}

/// Origen, segunda parada y destino de un recorrido.
type PatternKey = (String, String, String);
/// Recorrido más frecuente, sus viajes y los viajes de todo el grupo.
type PatternGroup = (Vec<String>, u32, u32);

/// Paradas en orden de cada sentido o variante de una línea, con sus transbordos.
pub fn line_details(conn: &Connection, feed: &str, line_id: &str) -> Result<LineDetails> {
    ensure_stop_routes(conn)?;
    let line = lines(conn, feed)?
        .into_iter()
        .find(|l| l.line_id == line_id)
        .ok_or_else(|| CoreError::not_found(format!("línea {line_id}")))?;
    let route_ids = route_ids_for_line(conn, feed, line_id)?;

    // Secuencia de paradas de cada viaje.
    let sql = format!(
        "SELECT st.trip_id, st.stop_id FROM trips t
         JOIN stop_times st ON st.feed = t.feed AND st.trip_id = t.trip_id
         WHERE t.feed = ?1 AND t.route_id IN ({}) ORDER BY st.trip_id, st.seq",
        placeholders(route_ids.len(), 2)
    );
    let mut vals: Vec<Value> = vec![feed.to_string().into()];
    vals.extend(route_ids.iter().cloned().map(Value::from));
    let mut st = conn.prepare(&sql)?;
    let mut trips: Vec<Vec<String>> = vec![];
    let mut current: Option<String> = None;
    let mut all_stops: HashSet<String> = HashSet::new();
    for row in st.query_map(params_from_iter(vals), |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })? {
        let (trip, stop) = row?;
        if current.as_deref() != Some(trip.as_str()) {
            trips.push(vec![]);
            current = Some(trip);
        }
        all_stops.insert(stop.clone());
        if let Some(seq) = trips.last_mut() {
            seq.push(stop);
        }
    }
    // Sin viajes en el horario: recorrido de los itinerarios del CRTM, sin horarios.
    let itinerary_paths = if trips.is_empty() {
        crate::itineraries::paths(conn, feed, &route_ids)?
    } else {
        vec![]
    };
    all_stops.extend(itinerary_paths.iter().flatten().cloned());
    let stations = stations_for(conn, feed, &all_stops)?;
    let to_station = |s: &String| {
        stations
            .get(s)
            .map_or_else(|| s.clone(), |st| st.id.clone())
    };

    // Recorridos idénticos (a nivel de estación) agrupados y contados.
    let mut counts: HashMap<Vec<String>, u32> = HashMap::new();
    for seq in trips {
        let mut path: Vec<String> = seq.iter().map(&to_station).collect();
        path.dedup();
        if path.len() >= 2 {
            *counts.entry(path).or_default() += 1;
        }
    }
    // Por cada origen-destino, el recorrido más frecuente (y la suma de viajes). La segunda
    // parada distingue los dos sentidos de una línea circular, que empiezan y acaban igual.
    let mut groups: HashMap<PatternKey, PatternGroup> = HashMap::new();
    for (path, n) in counts {
        let key = (
            path[0].clone(),
            path[1].clone(),
            path[path.len() - 1].clone(),
        );
        let g = groups.entry(key).or_insert_with(|| (path.clone(), 0, 0));
        g.2 += n;
        if n > g.1 || (n == g.1 && path.len() > g.0.len()) {
            g.0 = path;
            g.1 = n;
        }
    }
    let total: u32 = groups.values().map(|g| g.2).sum();
    let mut chosen: Vec<(Vec<String>, u32)> =
        groups.into_values().map(|(p, _, n)| (p, n)).collect();
    let from_itinerary = chosen.is_empty() && !itinerary_paths.is_empty();
    chosen.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then(b.0.len().cmp(&a.0.len()))
            .then(a.0.cmp(&b.0))
    });
    let threshold = (total / 30).max(1);
    let main = chosen.first().map_or(0, |c| c.1);
    chosen.retain(|c| c.1 >= threshold || c.1 == main);
    if from_itinerary {
        // En el orden de los sentidos del CRTM; `trips = 0`: no hay horarios.
        chosen = itinerary_paths
            .iter()
            .map(|p| {
                let mut path: Vec<String> = p.iter().map(&to_station).collect();
                path.dedup();
                (path, 0)
            })
            .filter(|(p, _)| p.len() >= 2)
            .collect();
    }
    chosen.truncate(MAX_PATTERNS);

    let station_by_id: HashMap<String, Station> = stations
        .values()
        .map(|s| (s.id.clone(), s.clone()))
        .collect();
    let mut other_feeds: Vec<String> = {
        let mut st = conn.prepare("SELECT feed FROM feeds WHERE feed <> ?1")?;
        let feeds: Vec<String> = st
            .query_map([feed], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        feeds
    };
    // Con otras redes solo se muestran trenes, metro y tranvía: los autobuses llenarían la lista.
    other_feeds.retain(|f| {
        !matches!(
            feed_mode(f),
            TransportMode::BusUrbano | TransportMode::BusInterurbano
        )
    });
    other_feeds.sort_by_key(|f| mode_rank(feed_mode(f)));
    let mut transfers = Transfers {
        conn,
        feed,
        own_routes: route_ids.into_iter().collect(),
        other_feeds,
        cache: HashMap::new(),
    };

    let mut patterns = vec![];
    for (path, n) in chosen {
        let mut stops = vec![];
        for id in &path {
            let station = station_by_id.get(id).cloned().unwrap_or_else(|| Station {
                id: id.clone(),
                name: id.clone(),
                lat: None,
                lon: None,
            });
            stops.push(LineStop {
                feed_id: feed.to_string(),
                stop_id: station.id.clone(),
                name: station.name.clone(),
                lat: station.lat,
                lon: station.lon,
                transfers: transfers.at(&station)?,
            });
        }
        let origin = stops.first().map(|s| s.name.clone()).unwrap_or_default();
        let destination = stops.last().map(|s| s.name.clone()).unwrap_or_default();
        let via = (origin == destination)
            .then(|| stops.get(1).map(|s| s.name.clone()))
            .flatten();
        patterns.push(LinePattern {
            origin,
            destination,
            via,
            trips: n,
            stops,
        });
    }
    Ok(LineDetails { line, patterns })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nucleos() {
        assert_eq!(nucleo_name("10"), "Madrid");
        assert_eq!(nucleo_name("51"), "Rodalies de Catalunya");
        assert_eq!(nucleo_name("99"), "Núcleo 99");
    }

    #[test]
    fn cercanias_key_merges_directions() {
        let r = |id: &str| RouteRow {
            route_id: id.into(),
            short_name: "C1".into(),
            long_name: None,
            color: None,
            text_color: None,
            route_type: 2,
            has_trips: true,
            has_itinerary: false,
        };
        assert_eq!(
            line_key(CERCANIAS, &r("10T0001C1")),
            line_key(CERCANIAS, &r("10T0002C1"))
        );
        assert_ne!(
            line_key(CERCANIAS, &r("10T0001C1")),
            line_key(CERCANIAS, &r("40T0001C1"))
        );
        assert_eq!(line_key("crtm-metro", &r("4__6___")).0, "4__6___");
    }
}
