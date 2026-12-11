//! Metro de Barcelona (TMB).
//!
//! TMB publica sus horarios (GTFS) y su tiempo real (iTransit) solo para usuarios
//! registrados en developer.tmb.cat: cada usuario pone en la app su propio `app_id`
//! y `app_key`. TMB los pide en la URL, así que nunca se escriben en un mensaje de
//! error y solo se envían a `api.tmb.cat`.
//!
//! El código de estación de iTransit (`CODI_ESTACIO`) no es el `stop_id` del GTFS:
//! al sincronizar se descarga la lista de estaciones de metro con sus coordenadas
//! y, para una parada, se consultan las estaciones que tiene a menos de 150 m.

use std::fmt;

use rusqlite::{Connection, params};
use serde_json::Value;
use zeroize::{Zeroize, Zeroizing};

use crate::crtm::CrtmArrival;
use crate::error::{CoreError, Result};

/// Servicio de TMB (host fijo, solo HTTPS).
pub const BASE: &str = "https://api.tmb.cat/v1";
/// Feed del catálogo con el metro de TMB.
pub const FEED: &str = "tmb-metro";
/// Distancia máxima entre una parada del GTFS y una estación de iTransit.
pub const MATCH_RADIUS_M: f64 = 150.0;
/// Máximo de estaciones que se consultan para una parada.
pub const MAX_STATIONS: usize = 6;

/// Claves de la aplicación del usuario en developer.tmb.cat.
#[derive(Clone, uniffi::Record)]
pub struct TmbCredentials {
    pub app_id: String,
    pub app_key: String,
}

/// Nunca muestra la clave.
impl fmt::Debug for TmbCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TmbCredentials")
            .field("app_id", &self.app_id)
            .field("app_key", &"***")
            .finish()
    }
}

/// Permite borrar de memoria las claves al terminar de usarlas.
impl Zeroize for TmbCredentials {
    fn zeroize(&mut self) {
        self.app_id.zeroize();
        self.app_key.zeroize();
    }
}

/// Estación de metro de iTransit con sus coordenadas.
#[derive(Debug, Clone, PartialEq)]
pub struct TmbStation {
    pub code: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

/// Longitud máxima de cada clave.
const MAX_KEY_LEN: usize = 128;

/// Parte de la URL con las claves (`app_id=…&app_key=…`). Solo se aceptan letras,
/// cifras, `-` y `_`: así no hace falta codificarlas y no pueden alterar la URL.
pub fn auth_query(c: &TmbCredentials) -> Result<Zeroizing<String>> {
    let ok = |s: &str| {
        !s.is_empty()
            && s.len() <= MAX_KEY_LEN
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    let (id, key) = (c.app_id.trim(), c.app_key.trim());
    if !ok(id) || !ok(key) {
        return Err(CoreError::Auth {
            msg: "pon en Ajustes → Datos el app_id y la app_key de tu aplicación de developer.tmb.cat"
                .into(),
        });
    }
    Ok(Zeroizing::new(format!("app_id={id}&app_key={key}")))
}

fn with_auth(path: &str, sep: char, c: &TmbCredentials) -> Result<Zeroizing<String>> {
    let q = auth_query(c)?;
    Ok(Zeroizing::new(format!("{BASE}{path}{sep}{}", q.as_str())))
}

/// Dirección del GTFS de TMB.
pub fn gtfs_url(c: &TmbCredentials) -> Result<Zeroizing<String>> {
    with_auth("/static/datasets/gtfs.zip", '?', c)
}

/// Dirección de la lista de estaciones de metro (GeoJSON).
pub fn stations_url(c: &TmbCredentials) -> Result<Zeroizing<String>> {
    with_auth("/transit/linies/metro/estacions", '?', c)
}

/// Código de estación de iTransit: cifras, como mucho seis.
fn valid_code(code: &str) -> bool {
    !code.is_empty() && code.len() <= 6 && code.bytes().all(|b| b.is_ascii_digit())
}

/// Dirección de los próximos trenes de una estación.
pub fn arrivals_url(code: &str, c: &TmbCredentials) -> Result<Zeroizing<String>> {
    if !valid_code(code) {
        return Err(CoreError::data("código de estación de TMB no válido"));
    }
    with_auth(
        &format!("/itransit/metro/estacions?estacions={code}"),
        '&',
        c,
    )
}

/// Error del tiempo real de TMB tal como se muestra en la parada. Las claves rechazadas
/// se dicen claramente; una respuesta que no se entiende (página de mantenimiento) es un
/// fallo pasajero, no una parada sin tiempo real: así la app vuelve a intentarlo.
pub fn live_error(e: CoreError) -> CoreError {
    match e {
        CoreError::Auth { .. } => CoreError::Auth {
            msg: "TMB ha rechazado tu app_id o tu app_key. Revísalas en Ajustes → Datos.".into(),
        },
        CoreError::Data { .. } => CoreError::Network {
            msg: "TMB ha dado una respuesta que no se entiende".into(),
        },
        other => other,
    }
}

/// Quita las claves de un mensaje de error.
pub fn redact(e: CoreError, c: &TmbCredentials) -> CoreError {
    let clean = |msg: String| {
        let mut m = msg;
        for secret in [c.app_key.trim(), c.app_id.trim()] {
            if !secret.is_empty() {
                m = m.replace(secret, "***");
            }
        }
        m
    };
    match e {
        CoreError::Network { msg } => CoreError::Network { msg: clean(msg) },
        CoreError::Data { msg } => CoreError::Data { msg: clean(msg) },
        CoreError::Storage { msg } => CoreError::Storage { msg: clean(msg) },
        CoreError::NotFound { msg } => CoreError::NotFound { msg: clean(msg) },
        CoreError::Auth { msg } => CoreError::Auth { msg: clean(msg) },
    }
}

/// Texto o número de un campo JSON, como texto.
fn text_of(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(s) => Some(s.trim().to_string()),
        Value::Number(n) => n.as_u64().map(|n| n.to_string()),
        _ => None,
    }
}

/// Coordenadas dentro del área de Barcelona (con margen).
fn in_barcelona(lat: f64, lon: f64) -> bool {
    (40.9..=42.0).contains(&lat) && (1.5..=2.7).contains(&lon)
}

/// Máximo de estaciones que se leen (la red tiene unas 160).
const MAX_STATIONS_READ: usize = 2000;

/// Lee la lista de estaciones (GeoJSON). Nunca falla: lo que no se entiende se ignora.
pub fn parse_stations(v: &Value) -> Vec<TmbStation> {
    let Some(features) = v.get("features").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out: Vec<TmbStation> = features
        .iter()
        .take(MAX_STATIONS_READ)
        .filter_map(|f| {
            let p = f.get("properties")?;
            let code = text_of(p.get("CODI_ESTACIO"))?;
            if !valid_code(&code) {
                return None;
            }
            let c = f.pointer("/geometry/coordinates")?.as_array()?;
            let (lon, lat) = (c.first()?.as_f64()?, c.get(1)?.as_f64()?);
            if !in_barcelona(lat, lon) {
                return None;
            }
            let name = text_of(p.get("NOM_ESTACIO")).unwrap_or_default();
            Some(TmbStation {
                code,
                name,
                lat,
                lon,
            })
        })
        .collect();
    out.sort_by(|a, b| a.code.cmp(&b.code));
    out.dedup_by(|a, b| a.code == b.code);
    out
}

/// Lee la respuesta de iTransit. Nunca falla: lo que no se entiende se ignora.
pub fn parse_arrivals(v: &Value, now: i64) -> Vec<CrtmArrival> {
    let arr = |v: &Value, k: &str| {
        v.get(k)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let mut out = Vec::new();
    for linia in arr(v, "linies") {
        for estacio in arr(&linia, "estacions") {
            for trajecte in arr(&estacio, "linies_trajectes") {
                let line = text_of(trajecte.get("nom_linia"))
                    .or_else(|| text_of(linia.get("nom_linia")))
                    .unwrap_or_default();
                let destination = crate::text::pretty_name(
                    &text_of(trajecte.get("desti_trajecte")).unwrap_or_default(),
                );
                if line.is_empty() || line.len() > 8 || destination.is_empty() {
                    continue;
                }
                for tren in arr(&trajecte, "propers_trens") {
                    let Some(ms) = tren.get("temps_arribada").and_then(Value::as_i64) else {
                        continue;
                    };
                    let time = ms / 1000;
                    // Fuera de lo razonable (hace más de un minuto o dentro de más de 3 h).
                    if time < now - 60 || time > now + 3 * 3600 {
                        continue;
                    }
                    out.push(CrtmArrival {
                        route_id: String::new(),
                        line: line.clone(),
                        destination: destination.clone(),
                        time,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| (a.time, &a.line, &a.destination).cmp(&(b.time, &b.line, &b.destination)));
    out.dedup_by(|a, b| a.time == b.time && a.line == b.line && a.destination == b.destination);
    out
}

/// Sustituye las estaciones guardadas de un feed (dentro de la transacción de la
/// importación). Una lista vacía no borra nada.
pub fn store_in(conn: &Connection, feed: &str, stations: &[TmbStation]) -> Result<()> {
    if stations.is_empty() {
        return Ok(());
    }
    conn.execute("DELETE FROM tmb_stations WHERE feed = ?1", [feed])?;
    let mut ins = conn.prepare(
        "INSERT OR REPLACE INTO tmb_stations(feed, code, name, lat, lon) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?;
    for s in stations {
        ins.execute(params![feed, s.code, s.name, s.lat, s.lon])?;
    }
    Ok(())
}

/// Estaciones guardadas de un feed.
pub fn load(conn: &Connection, feed: &str) -> Result<Vec<TmbStation>> {
    let mut st = conn
        .prepare("SELECT code, name, lat, lon FROM tmb_stations WHERE feed = ?1 ORDER BY code")?;
    let rows = st
        .query_map([feed], |r| {
            Ok(TmbStation {
                code: r.get(0)?,
                name: r.get(1)?,
                lat: r.get(2)?,
                lon: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Distancia aproximada en metros (equirrectangular; basta para 150 m).
fn distance_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let k = std::f64::consts::PI / 180.0;
    let x = (lon2 - lon1) * k * ((lat1 + lat2) * 0.5 * k).cos();
    let y = (lat2 - lat1) * k;
    (x * x + y * y).sqrt() * 6_371_000.0
}

/// Códigos de iTransit que hay que consultar para una parada del GTFS de TMB: las
/// estaciones guardadas a menos de 150 m, la más cercana primero. Sin lista de
/// estaciones, el código de la parada si es numérico.
pub fn station_codes(conn: &Connection, feed: &str, stop_id: &str) -> Result<Vec<String>> {
    let stop: Option<(Option<String>, Option<f64>, Option<f64>)> = conn
        .query_row(
            "SELECT code, lat, lon FROM stops WHERE feed = ?1 AND stop_id = ?2",
            params![feed, stop_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok();
    let Some((code, lat, lon)) = stop else {
        return Ok(vec![]);
    };
    let stations = load(conn, feed)?;
    if stations.is_empty() {
        return Ok(code.filter(|c| valid_code(c)).into_iter().collect());
    }
    let (Some(lat), Some(lon)) = (lat, lon) else {
        return Ok(vec![]);
    };
    let mut near: Vec<(f64, String)> = stations
        .into_iter()
        .map(|s| (distance_m(lat, lon, s.lat, s.lon), s.code))
        .filter(|(d, _)| *d <= MATCH_RADIUS_M)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let mut codes: Vec<String> = near.into_iter().map(|(_, c)| c).collect();
    codes.dedup();
    codes.truncate(MAX_STATIONS);
    Ok(codes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn creds() -> TmbCredentials {
        TmbCredentials {
            app_id: "ab12cd34".into(),
            app_key: "0123456789abcdef0123456789abcdef".into(),
        }
    }

    #[test]
    fn live_errors_say_what_the_user_can_do() {
        // TMB rechaza las claves: se dice claramente, sin el código HTTP.
        let e = live_error(CoreError::Auth {
            msg: "http status: 401".into(),
        });
        match e {
            CoreError::Auth { msg } => {
                assert!(msg.contains("rechazado"), "{msg}");
                assert!(!msg.contains("401"), "{msg}");
            }
            other => panic!("{other:?}"),
        }
        // Una respuesta que no es JSON (mantenimiento) es un fallo pasajero, no «sin tiempo real».
        let e = live_error(CoreError::data("expected value at line 1 column 1"));
        assert!(matches!(e, CoreError::Network { .. }), "{e:?}");
        let e = live_error(CoreError::Network { msg: "x".into() });
        assert!(matches!(e, CoreError::Network { .. }));
    }

    #[test]
    fn urls_carry_the_user_keys_only_to_tmb() {
        let c = creds();
        assert_eq!(
            gtfs_url(&c).unwrap().as_str(),
            "https://api.tmb.cat/v1/static/datasets/gtfs.zip?app_id=ab12cd34&app_key=0123456789abcdef0123456789abcdef"
        );
        assert_eq!(
            stations_url(&c).unwrap().as_str(),
            "https://api.tmb.cat/v1/transit/linies/metro/estacions?app_id=ab12cd34&app_key=0123456789abcdef0123456789abcdef"
        );
        assert_eq!(
            arrivals_url("516", &c).unwrap().as_str(),
            "https://api.tmb.cat/v1/itransit/metro/estacions?estacions=516&app_id=ab12cd34&app_key=0123456789abcdef0123456789abcdef"
        );
    }

    #[test]
    fn rejects_keys_that_could_change_the_url() {
        for (id, key) in [
            ("", "k"),
            ("a", ""),
            ("a&b=c", "k"),
            ("a", "k#x"),
            ("a b", "k"),
            ("a", "k/../x"),
            ("a", &"k".repeat(200)),
        ] {
            let c = TmbCredentials {
                app_id: id.into(),
                app_key: key.into(),
            };
            assert!(
                matches!(auth_query(&c), Err(CoreError::Auth { .. })),
                "{id:?} {key:?}"
            );
        }
        // Los espacios de copiar y pegar no cuentan.
        let c = TmbCredentials {
            app_id: " ab12 ".into(),
            app_key: "xy\n".into(),
        };
        assert_eq!(auth_query(&c).unwrap().as_str(), "app_id=ab12&app_key=xy");
        assert!(matches!(
            arrivals_url("5a", &creds()),
            Err(CoreError::Data { .. })
        ));
    }

    #[test]
    fn errors_never_show_the_keys() {
        let c = creds();
        let e = CoreError::Network {
            msg: "conexión no segura rechazada: http://api.tmb.cat/v1/x?app_id=ab12cd34&app_key=0123456789abcdef0123456789abcdef".into(),
        };
        let text = redact(e, &c).to_string();
        assert!(
            !text.contains("ab12cd34") && !text.contains("0123456789abcdef"),
            "{text}"
        );
        assert!(text.contains("***"));
        assert!(!format!("{c:?}").contains("0123456789abcdef"));
    }

    #[test]
    fn reads_metro_stations_from_geojson() {
        let v = json!({"type": "FeatureCollection", "features": [
            {"geometry": {"type": "Point", "coordinates": [2.1917, 41.4086]},
             "properties": {"CODI_ESTACIO": 516, "NOM_ESTACIO": "Badal", "NOM_LINIA": "L5"}},
            {"geometry": {"type": "Point", "coordinates": [2.1917, 41.4086]},
             "properties": {"CODI_ESTACIO": "516", "NOM_ESTACIO": "Badal", "NOM_LINIA": "L5"}},
            {"geometry": {"type": "Point", "coordinates": [2.17, 41.38]},
             "properties": {"CODI_ESTACIO": 126, "NOM_ESTACIO": "Catalunya"}},
            {"geometry": {"type": "Point", "coordinates": [-3.7, 40.4]},
             "properties": {"CODI_ESTACIO": 1, "NOM_ESTACIO": "Fuera de Barcelona"}},
            {"geometry": {"type": "Point", "coordinates": [2.17, 41.38]},
             "properties": {"CODI_ESTACIO": "1;2", "NOM_ESTACIO": "Raro"}},
            {"properties": {"CODI_ESTACIO": 7, "NOM_ESTACIO": "Sin coordenadas"}}
        ]});
        let got = parse_stations(&v);
        let codes: Vec<&str> = got.iter().map(|s| s.code.as_str()).collect();
        assert_eq!(codes, vec!["126", "516"]);
        assert_eq!(got[1].name, "Badal");
        assert!((got[1].lat - 41.4086).abs() < 1e-9 && (got[1].lon - 2.1917).abs() < 1e-9);
    }

    #[test]
    fn reads_next_trains_from_itransit() {
        let now = 1_793_190_708;
        let v = json!({"timestamp": 1_793_190_708_960_i64, "linies": [
            {"codi_linia": 5, "nom_linia": "L5", "estacions": [
                {"codi_estacio": 516, "linies_trajectes": [
                    {"codi_linia": 5, "nom_linia": "L5", "codi_trajecte": "0051",
                     "desti_trajecte": "Vall d'Hebron",
                     "propers_trens": [
                        {"codi_servei": "515", "temps_arribada": 1_793_190_800_000_i64},
                        {"codi_servei": "516", "temps_arribada": 1_793_191_100_000_i64}]},
                    {"codi_linia": 5, "nom_linia": "L5", "codi_trajecte": "0052",
                     "desti_trajecte": "Cornellà Centre",
                     "propers_trens": [
                        {"codi_servei": "517", "temps_arribada": 1_793_190_500_000_i64},
                        {"codi_servei": "518", "temps_arribada": "x"}]}]}]}]});
        let got = parse_arrivals(&v, now);
        let rows: Vec<(&str, &str, i64)> = got
            .iter()
            .map(|a| (a.line.as_str(), a.destination.as_str(), a.time))
            .collect();
        // El de las 1_793_190_500 ya pasó hace más de un minuto.
        assert_eq!(
            rows,
            vec![
                ("L5", "Vall d'Hebron", 1_793_190_800),
                ("L5", "Vall d'Hebron", 1_793_191_100),
            ]
        );
        assert!(parse_arrivals(&json!({"error": "x"}), now).is_empty());
        assert!(parse_arrivals(&json!([]), now).is_empty());
    }

    fn db() -> Connection {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.sqlite")).unwrap();
        std::mem::forget(dir);
        conn.execute_batch(
            "INSERT INTO stops(feed, stop_id, code, name, norm, lat, lon, parent, location_type) VALUES
             ('tmb-metro', '1.516', '516', 'Badal', 'badal', 41.40865, 2.19175, NULL, 0),
             ('tmb-metro', 'P.6660126', NULL, 'Catalunya', 'catalunya', 41.3870, 2.1700, NULL, 1),
             ('tmb-metro', '1.126', '126', 'Catalunya', 'catalunya', 41.3871, 2.1701, 'P.6660126', 0),
             ('tmb-metro', 'lejos', 'x', 'Lejos', 'lejos', 41.50, 2.30, NULL, 0)",
        )
        .unwrap();
        conn
    }

    fn stations() -> Vec<TmbStation> {
        vec![
            TmbStation {
                code: "516".into(),
                name: "Badal".into(),
                lat: 41.4086,
                lon: 2.1917,
            },
            TmbStation {
                code: "126".into(),
                name: "Catalunya L1".into(),
                lat: 41.3871,
                lon: 2.1700,
            },
            TmbStation {
                code: "326".into(),
                name: "Catalunya L3".into(),
                lat: 41.3866,
                lon: 2.1702,
            },
            TmbStation {
                code: "999".into(),
                name: "Otra".into(),
                lat: 41.40,
                lon: 2.20,
            },
        ]
    }

    #[test]
    fn a_stop_asks_for_the_nearby_itransit_stations() {
        let conn = db();
        store_in(&conn, FEED, &stations()).unwrap();
        assert_eq!(load(&conn, FEED).unwrap().len(), 4);
        assert_eq!(station_codes(&conn, FEED, "1.516").unwrap(), vec!["516"]);
        // Estación con varias líneas: todas, la más cercana primero.
        assert_eq!(
            station_codes(&conn, FEED, "P.6660126").unwrap(),
            vec!["126", "326"]
        );
        // Sin estaciones cerca y un código que no es numérico: nada.
        assert!(station_codes(&conn, FEED, "lejos").unwrap().is_empty());
        // Una lista vacía no borra la guardada.
        store_in(&conn, FEED, &[]).unwrap();
        assert_eq!(load(&conn, FEED).unwrap().len(), 4);
    }

    #[test]
    fn without_the_station_list_the_stop_code_is_used() {
        let conn = db();
        assert_eq!(station_codes(&conn, FEED, "1.516").unwrap(), vec!["516"]);
        assert!(station_codes(&conn, FEED, "lejos").unwrap().is_empty());
        assert!(station_codes(&conn, FEED, "no-existe").unwrap().is_empty());
    }

    #[test]
    fn deleting_the_feed_forgets_its_stations() {
        let conn = db();
        store_in(&conn, FEED, &stations()).unwrap();
        crate::db::delete_feed(&conn, FEED).unwrap();
        assert!(load(&conn, FEED).unwrap().is_empty());
    }
}
