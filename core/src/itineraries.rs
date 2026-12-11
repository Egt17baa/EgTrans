//! Itinerarios de los datos abiertos del CRTM (ArcGIS, servicio `M4_Red`).
//!
//! El GTFS de Metro del CRTM publica algunas líneas sin viajes (la línea 3 desde
//! su ampliación a El Casar en 2025). Para esas líneas se descarga el orden de
//! sus estaciones por sentido, sin horarios, y se guarda junto al feed.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

use crate::error::Result;
use crate::text::normalize;

/// Feed al que se aplican los itinerarios (capas `M4_*` del CRTM).
pub const METRO_FEED: &str = "crtm-metro";

/// Estación de un itinerario, en su orden.
#[derive(Debug, Clone, PartialEq)]
pub struct ItineraryStop {
    pub route_id: String,
    pub itinerary: String,
    pub direction: i64,
    pub seq: i64,
    /// Código CRTM de la estación: `<modo>_<código>`, p. ej. `4_43`.
    pub station: String,
    pub name: String,
}

/// Estación con coordenadas, para crear las que faltan en el GTFS.
#[derive(Debug, Clone, PartialEq)]
pub struct StationInfo {
    pub station: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

const BASE: &str =
    "https://services5.arcgis.com/UxADft6QPcvFyDU1/arcgis/rest/services/M4_Red/FeatureServer";
/// Máximo de filas que se aceptan de una respuesta (la L3 son 38).
const MAX_ROWS: usize = 1000;
/// Máximo de líneas o estaciones por consulta.
const MAX_IDS: usize = 50;

/// Identificador seguro para meterlo entre comillas en la consulta de ArcGIS.
fn safe_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Código de estación del CRTM: `<modo>_<código>` con cifras.
fn station_id(s: &str) -> bool {
    let digits = |p: &str| !p.is_empty() && p.len() <= 8 && p.bytes().all(|b| b.is_ascii_digit());
    matches!(s.split_once('_'), Some((m, c)) if digits(m) && digits(c))
}

/// `campo IN ('a','b')` ya codificado para la URL. `None` si algún valor no es seguro.
fn in_clause(field: &str, ids: &[String], ok: fn(&str) -> bool) -> Option<String> {
    if ids.is_empty() || ids.len() > MAX_IDS || !ids.iter().all(|i| ok(i)) {
        return None;
    }
    let list: Vec<String> = ids.iter().map(|i| format!("%27{i}%27")).collect();
    Some(format!("{field}%20IN%20%28{}%29", list.join("%2C")))
}

/// Consulta de las paradas por itinerario de las líneas dadas (`route_id` del GTFS).
pub fn itineraries_url(route_ids: &[String]) -> Option<String> {
    let clause = in_clause("IDFLINEA", route_ids, safe_id)?;
    Some(format!(
        "{BASE}/5/query?where={clause}&outFields=IDFLINEA,IDFITINERARIO,SENTIDO,NUMEROORDEN,IDFESTACION,DENOMINACION,FECHAFIN&returnGeometry=false&resultRecordCount={MAX_ROWS}&f=json"
    ))
}

/// Consulta del nombre y la posición (WGS84) de las estaciones dadas.
pub fn stations_url(stations: &[String]) -> Option<String> {
    let clause = in_clause("IDESTACION", stations, station_id)?;
    Some(format!(
        "{BASE}/0/query?where={clause}&outFields=IDESTACION,DENOMINACION&outSR=4326&resultRecordCount={MAX_ROWS}&f=json"
    ))
}

fn features(v: &Value) -> impl Iterator<Item = &Value> {
    v.get("features")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MAX_ROWS)
}

fn text(a: &Value, key: &str) -> Option<String> {
    let s = a.get(key)?.as_str()?.trim();
    (!s.is_empty() && s.chars().count() <= 100).then(|| s.to_string())
}

/// Entero que el CRTM puede dar como número o como texto ("2").
fn number(a: &Value, key: &str) -> Option<i64> {
    match a.get(key)? {
        Value::Number(n) => n.as_i64().or_else(|| {
            n.as_f64()
                .filter(|f| f.fract() == 0.0 && f.abs() < 1e6)
                .map(|f| f as i64)
        }),
        Value::String(s) if s.len() <= 4 => s.trim().parse().ok(),
        _ => None,
    }
}

/// Lee la tabla de paradas por itinerario. Nunca falla: las filas que no se
/// entienden, de otras líneas o dadas de baja (`FECHAFIN`) se ignoran.
pub fn parse_itineraries(v: &Value, wanted: &HashSet<String>) -> Vec<ItineraryStop> {
    // Respuesta cortada por el límite del servidor: un recorrido a medias no sirve.
    if v.get("exceededTransferLimit").and_then(Value::as_bool) == Some(true) {
        return vec![];
    }
    let mut out: Vec<ItineraryStop> = features(v)
        .filter_map(|f| {
            let a = f.get("attributes")?;
            if !a.get("FECHAFIN").is_none_or(Value::is_null) {
                return None;
            }
            let route_id = text(a, "IDFLINEA").filter(|r| wanted.contains(r))?;
            let itinerary = text(a, "IDFITINERARIO").filter(|i| safe_id(i))?;
            let station = text(a, "IDFESTACION").filter(|s| station_id(s))?;
            let direction = number(a, "SENTIDO").filter(|d| (1..=9).contains(d))?;
            let seq = number(a, "NUMEROORDEN").filter(|n| (1..=500).contains(n))?;
            let name = crate::text::pretty_name(&text(a, "DENOMINACION")?);
            Some(ItineraryStop {
                route_id,
                itinerary,
                direction,
                seq,
                station,
                name,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        (&a.route_id, a.direction, &a.itinerary, a.seq).cmp(&(
            &b.route_id,
            b.direction,
            &b.itinerary,
            b.seq,
        ))
    });
    out.dedup_by(|a, b| a.route_id == b.route_id && a.itinerary == b.itinerary && a.seq == b.seq);
    out
}

/// Lee la capa de estaciones (pedida en WGS84). Descarta puntos fuera de España.
pub fn parse_stations(v: &Value) -> Vec<StationInfo> {
    features(v)
        .filter_map(|f| {
            let a = f.get("attributes")?;
            let station = text(a, "IDESTACION").filter(|s| station_id(s))?;
            let name = crate::text::pretty_name(&text(a, "DENOMINACION")?);
            let g = f.get("geometry")?;
            let (lon, lat) = (g.get("x")?.as_f64()?, g.get("y")?.as_f64()?);
            ((27.0..=44.5).contains(&lat) && (-19.0..=5.0).contains(&lon)).then_some(StationInfo {
                station,
                name,
                lat,
                lon,
            })
        })
        .collect()
}

/// Líneas del feed que no tienen ningún viaje en el horario importado.
pub fn routes_without_trips(conn: &Connection, feed: &str) -> Result<Vec<String>> {
    let mut st = conn.prepare(
        "SELECT r.route_id FROM routes r WHERE r.feed = ?1
         AND NOT EXISTS (SELECT 1 FROM trips t WHERE t.feed = r.feed AND t.route_id = r.route_id)
         ORDER BY r.route_id",
    )?;
    let ids = st
        .query_map([feed], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

/// Parada del GTFS de una estación del CRTM: el andén `par_…` o, si no, la estación `est_…`.
fn existing_stop(conn: &Connection, feed: &str, station: &str) -> Result<Option<String>> {
    let mut st = conn.prepare_cached(
        "SELECT stop_id FROM stops WHERE feed = ?1 AND stop_id IN ('par_' || ?2, 'est_' || ?2)
         ORDER BY stop_id DESC LIMIT 1",
    )?;
    Ok(st
        .query_row(params![feed, station], |r| r.get(0))
        .optional()?)
}

/// Estaciones del itinerario que no están en el GTFS (p. ej. El Casar).
pub fn missing_stations(
    conn: &Connection,
    feed: &str,
    rows: &[ItineraryStop],
) -> Result<Vec<String>> {
    let mut out: Vec<String> = vec![];
    for r in rows {
        if !out.contains(&r.station) && existing_stop(conn, feed, &r.station)?.is_none() {
            out.push(r.station.clone());
        }
    }
    out.sort();
    Ok(out)
}

/// Guarda los itinerarios del feed (sustituye los anteriores). Solo se usan los de
/// líneas sin viajes; las estaciones que faltan se crean con `stations` (o sin
/// coordenadas si no vienen).
pub fn store(
    conn: &Connection,
    feed: &str,
    rows: &[ItineraryStop],
    stations: &[StationInfo],
) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    store_in(&tx, feed, rows, stations)?;
    tx.commit()?;
    Ok(())
}

/// Como [`store`], pero dentro de la transacción del llamante (p. ej. la de la
/// importación, para que la línea nunca se quede sin recorrido). Solo sustituye
/// el recorrido de las líneas que vienen en `rows`.
pub fn store_in(
    tx: &Connection,
    feed: &str,
    rows: &[ItineraryStop],
    stations: &[StationInfo],
) -> Result<()> {
    let without_trips: HashSet<String> = routes_without_trips(tx, feed)?.into_iter().collect();
    let empty: HashSet<String> = rows
        .iter()
        .map(|r| r.route_id.clone())
        .filter(|r| without_trips.contains(r))
        .collect();
    for route in &empty {
        tx.execute(
            "DELETE FROM line_itineraries WHERE feed = ?1 AND route_id = ?2",
            params![feed, route],
        )?;
    }
    let info: HashMap<&str, &StationInfo> =
        stations.iter().map(|s| (s.station.as_str(), s)).collect();
    {
        let mut new_stop = tx.prepare(
            "INSERT OR IGNORE INTO stops(feed, stop_id, code, name, norm, lat, lon, parent, location_type)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, 0)",
        )?;
        let mut ins = tx.prepare(
            "INSERT OR REPLACE INTO line_itineraries(feed, route_id, itinerary, direction, seq, stop_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        let mut link = tx.prepare(
            "INSERT OR IGNORE INTO stop_routes(feed, stop_id, route_id) VALUES (?1, ?2, ?3)",
        )?;
        for r in rows.iter().filter(|r| empty.contains(&r.route_id)) {
            let stop_id = match existing_stop(tx, feed, &r.station)? {
                Some(id) => id,
                None => {
                    let id = format!("par_{}", r.station);
                    let st = info.get(r.station.as_str());
                    let name = st.map_or(r.name.as_str(), |s| s.name.as_str());
                    let code = r.station.split_once('_').map(|(_, c)| c);
                    new_stop.execute(params![
                        feed,
                        id,
                        code,
                        name,
                        normalize(name),
                        st.map(|s| s.lat),
                        st.map(|s| s.lon),
                    ])?;
                    id
                }
            };
            ins.execute(params![
                feed,
                r.route_id,
                r.itinerary,
                r.direction,
                r.seq,
                stop_id
            ])?;
            link.execute(params![feed, stop_id, r.route_id])?;
        }
        // Nombre largo con los extremos del primer itinerario («El Casar - Moncloa»).
        let mut name =
            tx.prepare("UPDATE routes SET long_name = ?3 WHERE feed = ?1 AND route_id = ?2")?;
        for route in &empty {
            let mut first: Vec<&ItineraryStop> =
                rows.iter().filter(|r| &r.route_id == route).collect();
            first.sort_by(|a, b| {
                (a.direction, &a.itinerary, a.seq).cmp(&(b.direction, &b.itinerary, b.seq))
            });
            let Some(head) = first.first() else { continue };
            let Some(tail) = first.iter().rev().find(|r| r.itinerary == head.itinerary) else {
                continue;
            };
            if head.seq != tail.seq {
                name.execute(params![
                    feed,
                    route,
                    format!("{} - {}", head.name, tail.name)
                ])?;
            }
        }
    }
    Ok(())
}

/// Une lo descargado con lo guardado: las líneas que no vienen en la descarga
/// conservan su recorrido anterior.
pub fn merge(
    downloaded: (Vec<ItineraryStop>, Vec<StationInfo>),
    previous: (Vec<ItineraryStop>, Vec<StationInfo>),
) -> (Vec<ItineraryStop>, Vec<StationInfo>) {
    let (mut rows, mut stations) = downloaded;
    let fresh: HashSet<String> = rows.iter().map(|r| r.route_id.clone()).collect();
    rows.extend(
        previous
            .0
            .into_iter()
            .filter(|r| !fresh.contains(&r.route_id)),
    );
    for s in previous.1 {
        if !stations.iter().any(|x| x.station == s.station) {
            stations.push(s);
        }
    }
    (rows, stations)
}

/// Itinerarios guardados, para volver a guardarlos si una actualización no
/// puede descargarlos.
pub fn load(conn: &Connection, feed: &str) -> Result<(Vec<ItineraryStop>, Vec<StationInfo>)> {
    let mut st = conn.prepare(
        "SELECT li.route_id, li.itinerary, li.direction, li.seq, li.stop_id, s.name, s.lat, s.lon
         FROM line_itineraries li JOIN stops s ON s.feed = li.feed AND s.stop_id = li.stop_id
         WHERE li.feed = ?1 ORDER BY li.route_id, li.direction, li.itinerary, li.seq",
    )?;
    let mut rows = vec![];
    let mut stations: Vec<StationInfo> = vec![];
    let mut q = st.query([feed])?;
    while let Some(r) = q.next()? {
        let stop_id: String = r.get(4)?;
        let Some(station) = stop_id
            .strip_prefix("par_")
            .or_else(|| stop_id.strip_prefix("est_"))
            .map(str::to_string)
        else {
            continue;
        };
        let name: String = r.get(5)?;
        if let (Some(lat), Some(lon)) = (r.get::<_, Option<f64>>(6)?, r.get::<_, Option<f64>>(7)?) {
            if !stations.iter().any(|s| s.station == station) {
                stations.push(StationInfo {
                    station: station.clone(),
                    name: name.clone(),
                    lat,
                    lon,
                });
            }
        }
        rows.push(ItineraryStop {
            route_id: r.get(0)?,
            itinerary: r.get(1)?,
            direction: r.get(2)?,
            seq: r.get(3)?,
            station,
            name,
        });
    }
    Ok((rows, stations))
}

/// Resultado de [`refresh`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refresh {
    /// Todas las líneas tienen viajes: no hace falta nada.
    NotNeeded,
    /// Itinerarios descargados (número de filas).
    Downloaded(usize),
    /// La descarga falló: se guardaron los que había antes.
    Restored,
}

pub type Fetch<'a> = dyn Fn(&str) -> Result<Value> + 'a;

/// Descarga y guarda los itinerarios de las líneas del feed que no tienen viajes.
/// `previous` son los que había antes de importar (de [`load`]): si la descarga
/// falla o no trae nada, se vuelven a guardar para no perder el recorrido.
pub fn refresh(
    conn: &Connection,
    feed: &str,
    previous: (Vec<ItineraryStop>, Vec<StationInfo>),
    fetch: &Fetch<'_>,
) -> Result<Refresh> {
    // Las que ya tienen recorrido (guardado con la importación) no se vuelven a pedir.
    let with_route = routes_with_itinerary(conn, feed)?;
    let empty: Vec<String> = routes_without_trips(conn, feed)?
        .into_iter()
        .filter(|r| !with_route.contains(r))
        .collect();
    if empty.is_empty() {
        return Ok(Refresh::NotNeeded);
    }
    match download(conn, feed, &empty, fetch) {
        Ok(got) if !got.0.is_empty() => {
            let n = got.0.len();
            let (rows, stations) = merge(got, previous);
            store(conn, feed, &rows, &stations)?;
            Ok(Refresh::Downloaded(n))
        }
        _ => {
            let (rows, stations) = previous;
            store(conn, feed, &rows, &stations)?;
            Ok(Refresh::Restored)
        }
    }
}

fn routes_with_itinerary(conn: &Connection, feed: &str) -> Result<HashSet<String>> {
    let mut st = conn.prepare("SELECT DISTINCT route_id FROM line_itineraries WHERE feed = ?1")?;
    let ids = st
        .query_map([feed], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

/// Descarga el recorrido de las líneas dadas y las estaciones que faltan en el
/// feed. `conn` solo se lee (para saber qué estaciones faltan).
pub fn download(
    conn: &Connection,
    feed: &str,
    route_ids: &[String],
    fetch: &Fetch<'_>,
) -> Result<(Vec<ItineraryStop>, Vec<StationInfo>)> {
    let wanted: HashSet<String> = route_ids.iter().cloned().collect();
    let url = itineraries_url(route_ids)
        .ok_or_else(|| crate::error::CoreError::data("identificador de línea no válido"))?;
    let rows = parse_itineraries(&fetch(&url)?, &wanted);
    if rows.is_empty() {
        return Ok((rows, vec![]));
    }
    let missing = missing_stations(conn, feed, &rows)?;
    // Sin coordenadas la estación se crea igual (solo falta en el mapa).
    let stations = stations_url(&missing)
        .and_then(|url| fetch(&url).ok())
        .map(|v| parse_stations(&v))
        .unwrap_or_default();
    Ok((rows, stations))
}

/// Recorridos (paradas en orden) de las rutas dadas, por sentido e itinerario.
pub(crate) fn paths(
    conn: &Connection,
    feed: &str,
    route_ids: &[String],
) -> Result<Vec<Vec<String>>> {
    let mut st = conn.prepare_cached(
        "SELECT direction, itinerary, stop_id FROM line_itineraries
         WHERE feed = ?1 AND route_id = ?2 ORDER BY direction, itinerary, seq",
    )?;
    let mut out: Vec<Vec<String>> = vec![];
    for route in route_ids {
        let mut current: Option<(i64, String)> = None;
        let mut q = st.query(params![feed, route])?;
        while let Some(r) = q.next()? {
            let key = (r.get::<_, i64>(0)?, r.get::<_, String>(1)?);
            if current.as_ref() != Some(&key) {
                out.push(vec![]);
                current = Some(key);
            }
            if let Some(p) = out.last_mut() {
                p.push(r.get(2)?);
            }
        }
    }
    out.retain(|p| p.len() >= 2);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(route: &str, it: &str, dir: i64, seq: i64, st: &str, name: &str) -> Value {
        json!({"attributes": {
            // El CRTM da el sentido como texto ("1") y el orden como número.
            "IDFLINEA": route, "IDFITINERARIO": it, "SENTIDO": dir.to_string(), "NUMEROORDEN": seq,
            "IDFESTACION": st, "DENOMINACION": name, "FECHAFIN": null
        }})
    }

    #[test]
    fn itinerary_url_lists_valid_lines_only() {
        let url = itineraries_url(&["4__3___".into(), "4__12___".into()]).unwrap();
        assert!(url.starts_with(
            "https://services5.arcgis.com/UxADft6QPcvFyDU1/arcgis/rest/services/M4_Red/FeatureServer/5/query?"
        ));
        assert!(url.contains("where=IDFLINEA%20IN%20%28%274__3___%27%2C%274__12___%27%29"));
        assert!(url.contains("returnGeometry=false") && url.contains("f=json"));
        // Nada que no sea letra, cifra o guion bajo llega a la consulta.
        assert_eq!(itineraries_url(&["4__3___' OR '1'='1".into()]), None);
        assert_eq!(itineraries_url(&[]), None);
    }

    #[test]
    fn stations_url_asks_for_wgs84_points() {
        let url = stations_url(&["4_349".into()]).unwrap();
        assert!(url.contains("/M4_Red/FeatureServer/0/query?"));
        assert!(url.contains("where=IDESTACION%20IN%20%28%274_349%27%29"));
        assert!(url.contains("outSR=4326"));
        assert_eq!(stations_url(&["4_349;".into()]), None);
    }

    #[test]
    fn parses_itinerary_rows_and_skips_bad_ones() {
        let wanted: HashSet<String> = ["4__3___".to_string()].into();
        let mut ended = row("4__3___", "4__3_____1_IT_1", 1, 3, "4_272", "SAN CRISTOBAL");
        ended["attributes"]["FECHAFIN"] = json!("20250420");
        let v = json!({"features": [
            row("4__3___", "4__3_____1_IT_1", 1, 2, "4_273", "VILLAVERDE ALTO"),
            row("4__3___", "4__3_____1_IT_1", 1, 1, "4_349", "EL CASAR"),
            ended,
            row("4__6___", "4__6_____1_IT_1", 1, 1, "4_110", "LEGAZPI"),
            row("4__3___", "4__3_____1_IT_1", 1, 4, "4_x;", "MALA"),
            row("4__3___", "4__3_____1_IT_1", 1, 0, "4_271", "SIN ORDEN"),
            json!({"attributes": {"IDFLINEA": "4__3___"}}),
        ]});
        let rows = parse_itineraries(&v, &wanted);
        let got: Vec<(i64, &str, &str)> = rows
            .iter()
            .map(|r| (r.seq, r.station.as_str(), r.name.as_str()))
            .collect();
        assert_eq!(
            got,
            [(1, "4_349", "El Casar"), (2, "4_273", "Villaverde Alto")]
        );
        assert_eq!(rows[0].direction, 1);
        assert_eq!(rows[0].itinerary, "4__3_____1_IT_1");
        assert!(parse_itineraries(&json!({"error": {}}), &wanted).is_empty());
    }

    #[test]
    fn merge_keeps_previous_lines_missing_from_the_download() {
        let st = |route: &str, seq: i64, station: &str| ItineraryStop {
            route_id: route.into(),
            itinerary: format!("{route}_1"),
            direction: 1,
            seq,
            station: station.into(),
            name: station.into(),
        };
        let casar = StationInfo {
            station: "4_349".into(),
            name: "El Casar".into(),
            lat: 40.3,
            lon: -3.7,
        };
        let downloaded = (vec![st("A", 1, "4_1"), st("A", 2, "4_2")], vec![]);
        let previous = (
            vec![st("A", 1, "4_9"), st("B", 1, "4_349"), st("B", 2, "4_3")],
            vec![casar.clone()],
        );
        let (rows, stations) = merge(downloaded, previous);
        let got: Vec<(&str, &str)> = rows
            .iter()
            .map(|r| (r.route_id.as_str(), r.station.as_str()))
            .collect();
        // La línea A se toma de la descarga; la B, que no vino, de lo guardado.
        assert_eq!(
            got,
            [("A", "4_1"), ("A", "4_2"), ("B", "4_349"), ("B", "4_3")]
        );
        assert_eq!(stations, [casar]);
    }

    #[test]
    fn rejects_truncated_answers_and_accepts_decimal_numbers() {
        let wanted: HashSet<String> = ["4__3___".to_string()].into();
        let mut r = row("4__3___", "4__3_____1_IT_1", 1, 1, "4_349", "EL CASAR");
        r["attributes"]["NUMEROORDEN"] = json!(1.0);
        let ok = json!({"features": [r.clone()]});
        assert_eq!(parse_itineraries(&ok, &wanted).len(), 1);
        // Respuesta cortada por el límite del servidor: incompleta, no se usa.
        let cut = json!({"exceededTransferLimit": true, "features": [r]});
        assert!(parse_itineraries(&cut, &wanted).is_empty());
    }

    #[test]
    fn parses_stations_inside_spain_only() {
        let v = json!({"features": [
            {"attributes": {"IDESTACION": "4_349", "DENOMINACION": "EL CASAR"},
             "geometry": {"x": -3.7095, "y": 40.3185}},
            {"attributes": {"IDESTACION": "4_1", "DENOMINACION": "LEJOS"},
             "geometry": {"x": 120.0, "y": 40.0}},
            {"attributes": {"IDESTACION": "4_2", "DENOMINACION": "SIN PUNTO"}},
        ]});
        assert_eq!(
            parse_stations(&v),
            [StationInfo {
                station: "4_349".into(),
                name: "El Casar".into(),
                lat: 40.3185,
                lon: -3.7095
            }]
        );
    }
}
