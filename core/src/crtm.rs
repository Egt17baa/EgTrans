//! Llegadas en tiempo real del Consorcio Regional de Transportes de Madrid (CRTM).
//!
//! Usa el servicio de los widgets de crtm.es (`GetStopsTimes.php`), sin clave. No está
//! documentado como datos abiertos: puede cambiar, así que todo fallo se trata como
//! «sin datos» y nunca rompe el resto de la app. Licencia de uso: «Powered by CRTM».
use std::collections::HashMap;

use serde_json::Value;

/// Dirección del servicio (host fijo, solo HTTPS).
pub const STOP_TIMES_URL: &str = "https://www.crtm.es/widgets/api/GetStopsTimes.php";

/// Una llegada prevista por el CRTM.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CrtmArrival {
    /// Identificador de línea, igual que el `route_id` del GTFS del CRTM (p. ej. `4__3___`).
    pub route_id: String,
    /// Número o nombre corto de la línea («3», «611», «C03»).
    pub line: String,
    pub destination: String,
    /// Hora prevista (epoch, segundos).
    pub time: i64,
}

/// Código de parada del CRTM (`<modo>_<código>`) para una parada de un feed, o `None`
/// si el feed no tiene tiempo real del CRTM o el identificador no se reconoce.
pub fn stop_code(feed_id: &str, stop_id: &str) -> Option<String> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    match feed_id {
        "crtm-metro" | "crtm-metro-ligero" | "crtm-interurbanos" | "crtm-urbanos" => {
            // par_<modo>_<código>, est_…, acc_<modo>_<código>_<acceso>, ent_…
            let mut parts = stop_id.split('_');
            if !matches!(parts.next(), Some("par" | "est" | "acc" | "ent")) {
                return None;
            }
            let mode = parts.next()?;
            let code = parts.next()?;
            // Los códigos de parada son alfanuméricos (p. ej. interurbanos con letras).
            let code_ok = !code.is_empty() && code.bytes().all(|b| b.is_ascii_alphanumeric());
            (digits(mode) && code_ok).then(|| format!("{mode}_{code}"))
        }
        "emt-madrid" => digits(stop_id).then(|| format!("6_{stop_id}")),
        _ => None,
    }
}

/// Máximo de andenes que se consultan para un intercambiador.
pub const MAX_PLATFORMS: usize = 6;

/// Códigos del CRTM que hay que consultar para una parada del feed. Los
/// intercambiadores (`est_90_…`) no tienen tiempo real con su propio código y
/// cada andén puede dar solo sus líneas: se devuelven los de todos sus andenes.
pub fn station_codes(
    conn: &rusqlite::Connection,
    feed_id: &str,
    stop_id: &str,
) -> crate::error::Result<Vec<String>> {
    let Some(code) = stop_code(feed_id, stop_id) else {
        return Ok(vec![]);
    };
    if !code.starts_with("90_") {
        return Ok(vec![code]);
    }
    let mut st = conn.prepare_cached(
        "SELECT stop_id FROM stops WHERE feed = ?1 AND parent = ?2 AND location_type = 0
         ORDER BY stop_id",
    )?;
    let children: Vec<String> = st
        .query_map(rusqlite::params![feed_id, stop_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut codes: Vec<String> = children
        .iter()
        .filter_map(|c| stop_code(feed_id, c))
        .filter(|c| !c.starts_with("90_"))
        .collect();
    codes.dedup();
    codes.truncate(MAX_PLATFORMS);
    Ok(codes)
}

/// Une las llegadas de varios andenes: sin repetidas y por hora.
pub fn merge_arrivals(lists: Vec<Vec<CrtmArrival>>) -> Vec<CrtmArrival> {
    let mut all: Vec<CrtmArrival> = lists.into_iter().flatten().collect();
    let key = |a: &CrtmArrival| {
        (
            a.time,
            a.route_id.clone(),
            a.line.clone(),
            a.destination.clone(),
        )
    };
    all.sort_by_key(key);
    all.dedup_by(|a, b| key(a) == key(b));
    all
}

/// Lee la respuesta de `GetStopsTimes.php`. Nunca falla: lo que no se entiende se ignora.
pub fn parse_stop_times(v: &Value, now: i64) -> Vec<CrtmArrival> {
    let list = match v.pointer("/stopTimes/times/Time") {
        Some(Value::Array(a)) => a.iter().collect::<Vec<_>>(),
        Some(o @ Value::Object(_)) => vec![o],
        _ => return Vec::new(),
    };
    let text = |t: &Value, path: &str| {
        t.pointer(path)
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let mut out: Vec<CrtmArrival> = list
        .into_iter()
        .filter_map(|t| {
            let time = t
                .get("time")?
                .as_str()?
                .parse::<jiff::Timestamp>()
                .ok()?
                .as_second();
            if time < now - 60 {
                return None;
            }
            let line = text(t, "/line/shortDescription");
            if line.is_empty() {
                return None;
            }
            Some(CrtmArrival {
                route_id: text(t, "/line/codLine"),
                line,
                destination: crate::text::pretty_name(&text(t, "/destination")),
                time,
            })
        })
        .collect();
    out.sort_by(|a, b| (a.time, &a.line, &a.destination).cmp(&(b.time, &b.line, &b.destination)));
    out.dedup_by(|a, b| a.time == b.time && a.line == b.line && a.destination == b.destination);
    out
}

/// Segundos que vale una respuesta guardada.
pub const CACHE_SECS: i64 = 30;
/// Mínimo entre dos peticiones a la misma parada, aunque se pida actualizar.
pub const MIN_GAP_SECS: i64 = 10;

/// Si hay que volver a preguntar al CRTM por una parada consultada en `last`.
pub fn needs_fetch(last: Option<i64>, now: i64, force: bool) -> bool {
    let Some(last) = last else { return true };
    let age = now - last;
    if age < 0 {
        return true; // el reloj ha ido hacia atrás
    }
    age >= if force { MIN_GAP_SECS } else { CACHE_SECS }
}

/// Lo que debe hacer el motor con una consulta al CRTM.
#[derive(Debug, PartialEq)]
pub enum CacheStep {
    /// Preguntar al CRTM; el turno queda reservado hasta `finish`.
    Fetch,
    /// Respuesta reciente (o vacía si hay otra petición en curso).
    Ready(Vec<CrtmArrival>),
    /// La última petición falló hace poco: no se vuelve a preguntar todavía.
    Failed,
}

struct CacheEntry {
    attempt: i64,
    arrivals: Option<Vec<CrtmArrival>>,
    failed: bool,
}

/// Caché por código de parada. Reserva el turno antes de preguntar, para que
/// dos llamadas seguidas no lancen dos peticiones, y tras un fallo no sirve la
/// respuesta anterior como si fuera actual.
#[derive(Default)]
pub struct CrtmCache {
    entries: HashMap<String, CacheEntry>,
}

const MAX_ENTRIES: usize = 200;

impl CrtmCache {
    pub fn begin(&mut self, code: &str, now: i64, force: bool) -> CacheStep {
        if let Some(e) = self.entries.get_mut(code) {
            if !needs_fetch(Some(e.attempt), now, force) {
                if e.failed {
                    return CacheStep::Failed;
                }
                let list = e.arrivals.as_deref().unwrap_or_default();
                return CacheStep::Ready(
                    list.iter()
                        .filter(|a| a.time >= now - 60)
                        .cloned()
                        .collect(),
                );
            }
            e.attempt = now;
            e.failed = false;
            return CacheStep::Fetch;
        }
        if self.entries.len() >= MAX_ENTRIES {
            self.entries
                .retain(|_, e| (0..CACHE_SECS).contains(&(now - e.attempt)));
        }
        self.entries.insert(
            code.to_owned(),
            CacheEntry {
                attempt: now,
                arrivals: None,
                failed: false,
            },
        );
        CacheStep::Fetch
    }

    /// Anota el resultado de la petición reservada con `begin` (`None` si falló).
    pub fn finish(&mut self, code: &str, result: Option<Vec<CrtmArrival>>) {
        if let Some(e) = self.entries.get_mut(code) {
            e.failed = result.is_none();
            e.arrivals = result;
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn trains_of_different_lines_at_the_same_time_are_kept() {
        // Metrovalencia y TMB no traen route_id: la línea es lo que distingue.
        let a = |line: &str| CrtmArrival {
            route_id: String::new(),
            line: line.into(),
            destination: "Paral·lel".into(),
            time: 100,
        };
        let merged = merge_arrivals(vec![vec![a("L2")], vec![a("L3"), a("L2")]]);
        let lines: Vec<&str> = merged.iter().map(|x| x.line.as_str()).collect();
        assert_eq!(lines, vec!["L2", "L3"]);
    }

    #[test]
    fn merges_platforms_without_duplicates_in_time_order() {
        let a = |line: &str, dest: &str, time: i64| CrtmArrival {
            route_id: format!("4__{line}___"),
            line: line.into(),
            destination: dest.into(),
            time,
        };
        let merged = merge_arrivals(vec![
            vec![a("3", "MONCLOA", 300), a("1", "VALDECARROS", 100)],
            vec![a("1", "VALDECARROS", 100), a("2", "LAS ROSAS", 200)],
        ]);
        let got: Vec<(&str, i64)> = merged.iter().map(|x| (x.line.as_str(), x.time)).collect();
        assert_eq!(got, [("1", 100), ("2", 200), ("3", 300)]);
    }

    #[test]
    fn stop_codes_for_each_network() {
        assert_eq!(
            stop_code("crtm-metro", "par_4_271").as_deref(),
            Some("4_271")
        );
        assert_eq!(
            stop_code("crtm-metro", "est_4_271").as_deref(),
            Some("4_271")
        );
        assert_eq!(
            stop_code("crtm-metro", "acc_4_43_127").as_deref(),
            Some("4_43")
        );
        assert_eq!(
            stop_code("crtm-metro-ligero", "par_10_1").as_deref(),
            Some("10_1")
        );
        assert_eq!(
            stop_code("crtm-interurbanos", "par_8_09568").as_deref(),
            Some("8_09568")
        );
        assert_eq!(
            stop_code("crtm-urbanos", "par_9_10500").as_deref(),
            Some("9_10500")
        );
        assert_eq!(stop_code("emt-madrid", "72").as_deref(), Some("6_72"));
    }

    #[test]
    fn unknown_feeds_and_odd_ids_have_no_code() {
        assert_eq!(stop_code("renfe-cercanias", "17000"), None);
        assert_eq!(stop_code("crtm-metro", "4_271"), None);
        assert_eq!(stop_code("crtm-metro", "par_x_271"), None);
        assert_eq!(stop_code("crtm-metro", "par_4_"), None);
        assert_eq!(stop_code("crtm-metro", "par_4_27&1"), None);
        assert_eq!(stop_code("emt-madrid", "A72"), None);
        assert_eq!(stop_code("emt-madrid", ""), None);
    }

    fn time(line: &str, route: &str, dest: &str, at: &str) -> Value {
        json!({"line": {"codLine": route, "shortDescription": line}, "destination": dest, "time": at})
    }

    // 11/12/2026 11:00:00 en Madrid.
    const NOW: i64 = 1_796_983_200;

    #[test]
    fn parses_a_real_response_sorted_without_repeats_or_past_times() {
        let v = json!({"stopTimes": {"times": {"Time": [
            time("3", "4__3___", "MONCLOA", "2026-12-11T11:09:00+01:00"),
            time("3", "4__3___", "MONCLOA", "2026-12-11T11:04:19+01:00"),
            time("3", "4__3___", "MONCLOA", "2026-12-11T11:04:19+01:00"),
            time("3", "4__3___", "EL CASAR", "2026-12-11T10:55:00+01:00"),
            time("3", "4__3___", "EL CASAR", "no es una hora"),
        ]}}});
        let a = parse_stop_times(&v, NOW);
        assert_eq!(a.len(), 2, "{a:?}");
        assert_eq!(a[0].line, "3");
        assert_eq!(a[0].route_id, "4__3___");
        assert_eq!(a[0].destination, "Moncloa");
        assert_eq!(a[0].time, NOW + 4 * 60 + 19);
        assert_eq!(a[1].time, NOW + 9 * 60);
    }

    #[test]
    fn a_single_arrival_can_come_as_an_object() {
        let v = json!({"stopTimes": {"times": {"Time": time("1", "10__1___", "VALDECARROS", "2026-12-11T11:03:00+01:00")}}});
        assert_eq!(parse_stop_times(&v, NOW).len(), 1);
    }

    #[test]
    fn empty_or_unexpected_responses_give_nothing() {
        for v in [
            json!({}),
            json!({"stopTimes": {"times": {}}}),
            json!({"error": 1, "message": "x"}),
            json!([1, 2]),
        ] {
            assert!(parse_stop_times(&v, NOW).is_empty(), "{v}");
        }
    }

    #[test]
    fn asks_again_only_when_the_cache_is_old_or_on_refresh_after_ten_seconds() {
        assert!(needs_fetch(None, NOW, false));
        assert!(!needs_fetch(Some(NOW - 29), NOW, false));
        assert!(needs_fetch(Some(NOW - 30), NOW, false));
        assert!(!needs_fetch(Some(NOW - 9), NOW, true));
        assert!(needs_fetch(Some(NOW - 10), NOW, true));
        // Un reloj que va hacia atrás no bloquea las consultas para siempre.
        assert!(needs_fetch(Some(NOW + 3600), NOW, false));
    }

    fn arrival(time: i64) -> CrtmArrival {
        CrtmArrival {
            route_id: "4__3___".into(),
            line: "3".into(),
            destination: "Moncloa".into(),
            time,
        }
    }

    #[test]
    fn cache_reserves_the_turn_while_a_request_is_in_flight() {
        let mut c = CrtmCache::default();
        assert_eq!(c.begin("4_271", 100, true), CacheStep::Fetch);
        // Otra llamada (p. ej. deslizar para actualizar) antes de que termine la primera.
        assert_eq!(c.begin("4_271", 101, true), CacheStep::Ready(vec![]));
        c.finish("4_271", Some(vec![arrival(400)]));
        assert_eq!(
            c.begin("4_271", 105, true),
            CacheStep::Ready(vec![arrival(400)])
        );
        assert_eq!(c.begin("4_271", 111, true), CacheStep::Fetch);
    }

    #[test]
    fn cache_never_serves_old_data_after_a_failure() {
        let mut c = CrtmCache::default();
        assert_eq!(c.begin("4_271", 100, false), CacheStep::Fetch);
        c.finish("4_271", Some(vec![arrival(400)]));
        assert_eq!(c.begin("4_271", 140, false), CacheStep::Fetch);
        c.finish("4_271", None);
        // Dentro del plazo se recuerda el fallo, no la respuesta de antes.
        assert_eq!(c.begin("4_271", 145, false), CacheStep::Failed);
        assert_eq!(c.begin("4_271", 171, false), CacheStep::Fetch);
    }

    #[test]
    fn cache_drops_arrivals_already_gone() {
        let mut c = CrtmCache::default();
        c.begin("4_271", 100, false);
        c.finish("4_271", Some(vec![arrival(30), arrival(300)]));
        assert_eq!(
            c.begin("4_271", 125, false),
            CacheStep::Ready(vec![arrival(300)])
        );
    }

    #[test]
    fn cache_prunes_old_entries() {
        let mut c = CrtmCache::default();
        for i in 0..250 {
            c.begin(&format!("8_{i}"), 0, false);
            c.finish(&format!("8_{i}"), Some(vec![]));
        }
        c.begin("4_271", 1000, false);
        assert!(c.len() <= 201, "{}", c.len());
    }
}
