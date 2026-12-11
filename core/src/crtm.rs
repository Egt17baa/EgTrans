//! Llegadas en tiempo real del Consorcio Regional de Transportes de Madrid (CRTM).
//!
//! Usa el servicio de los widgets de crtm.es (`GetStopsTimes.php`), sin clave. No está
//! documentado como datos abiertos: puede cambiar, así que todo fallo se trata como
//! «sin datos» y nunca rompe el resto de la app. Licencia de uso: «Powered by CRTM».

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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
}
