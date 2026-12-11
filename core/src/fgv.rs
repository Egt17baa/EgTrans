//! Próximas salidas de Metrovalencia (FGV).
//!
//! Las publica el Ajuntament de València en datos abiertos (CC BY 4.0, conjunto
//! «FGV estacions / estaciones»): una página HTML por estación con hasta diez
//! salidas (línea, destino y hora). El código de estación es el `stop_id` del GTFS
//! de Metrovalencia. Es una página pensada para personas: lo que no se entiende se
//! ignora y nunca rompe el resto de la app.

use crate::crtm::CrtmArrival;

/// Dirección del servicio (host fijo, solo HTTPS).
pub const SALIDAS_URL: &str =
    "https://geoportal.valencia.es/geoportal-services/api/v1/salidas-metro.html";

/// Código de estación del servicio de salidas para una parada del GTFS de FGV
/// (cifras, como mucho cuatro).
pub fn station_code(stop_id: &str) -> Option<&str> {
    (!stop_id.is_empty() && stop_id.len() <= 4 && stop_id.bytes().all(|b| b.is_ascii_digit()))
        .then_some(stop_id)
}

/// Dirección de las salidas de una estación (código ya validado).
pub fn salidas_url(code: &str) -> String {
    format!("{SALIDAS_URL}?estacion={code}&lang=es")
}

/// Máximo de salidas que se leen de una página (el servicio da diez).
const MAX_ROWS: usize = 30;

/// Lee la página de salidas. Nunca falla: lo que no se entiende se ignora.
///
/// Cada salida tiene la forma
/// `<span>1 - Bétera - Torrent</span>, <span>Destino</span> <b>Torrent</b> - <span>20:07:00</span>`.
pub fn parse_salidas(html: &str, now: i64) -> Vec<CrtmArrival> {
    const MARK: &str = "<span>Destino</span>";
    let parts: Vec<&str> = html.split(MARK).collect();
    let mut out = Vec::new();
    for pair in parts.windows(2).take(MAX_ROWS) {
        let (before, after) = (pair[0], pair[1]);
        let Some(line) = last_span(before)
            .and_then(|route| route.split(" - ").next())
            .map(str::trim)
            .filter(|l| valid_line(l))
        else {
            continue;
        };
        let Some(destination) = between(after, "<b>", "</b>")
            .map(|d| crate::text::pretty_name(&decode_entities(d.trim())))
            .filter(|d| !d.is_empty())
        else {
            continue;
        };
        let Some(time) = after
            .find("</b>")
            .and_then(|i| between(&after[i..], "<span>", "</span>"))
            .and_then(|t| departure_time(t.trim(), now))
        else {
            continue;
        };
        if time < now - 60 {
            continue;
        }
        out.push(CrtmArrival {
            route_id: String::new(),
            line: line.to_string(),
            destination,
            time,
        });
    }
    out.sort_by(|a, b| (a.time, &a.line, &a.destination).cmp(&(b.time, &b.line, &b.destination)));
    out.dedup_by(|a, b| a.time == b.time && a.line == b.line && a.destination == b.destination);
    out
}

/// Número de línea: cifras o letras, corto.
fn valid_line(l: &str) -> bool {
    !l.is_empty() && l.len() <= 4 && l.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Texto del último `<span>…</span>` de un trozo.
fn last_span(s: &str) -> Option<&str> {
    let start = s.rfind("<span>")? + "<span>".len();
    let len = s[start..].find("</span>")?;
    Some(&s[start..start + len])
}

/// Texto entre la primera aparición de `open` y el siguiente `close`.
fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let start = s.find(open)? + open.len();
    let len = s[start..].find(close)?;
    Some(&s[start..start + len])
}

/// Hora «HH:MM:SS» (o «HH:MM») de hoy en Madrid; pasada la medianoche, de mañana.
fn departure_time(t: &str, now: i64) -> Option<i64> {
    let mut it = t.split(':');
    let h: i8 = it.next()?.parse().ok()?;
    let m: i8 = it.next()?.parse().ok()?;
    let s: i8 = it.next().map_or(Some(0), |x| x.parse().ok())?;
    if it.next().is_some()
        || !(0..24).contains(&h)
        || !(0..60).contains(&m)
        || !(0..60).contains(&s)
    {
        return None;
    }
    let today = crate::timeutil::local_date(now);
    let at = |d| {
        let z = crate::timeutil::local_epoch(d, h, m) + i64::from(s);
        Some(z)
    };
    let t = at(today)?;
    // Lista de las 23:55 con un tren a las 00:04: es de mañana.
    if t < now - 6 * 3600 {
        return at(crate::timeutil::add_days(today, 1));
    }
    // Lista de las 00:01 con un tren de las 23:59: es de ayer (y ya salió).
    if t > now + 18 * 3600 {
        return at(crate::timeutil::add_days(today, -1));
    }
    Some(t)
}

/// `&#233;` o `&#xE9;` al principio de `s`: el carácter y la longitud de la entidad.
/// Se ignoran los caracteres de control y los códigos fuera de rango.
fn numeric_entity(s: &str) -> Option<(char, usize)> {
    let body = s.strip_prefix("&#")?;
    let end = body.find(';')?;
    let digits = &body[..end];
    let code = match digits.strip_prefix(['x', 'X']) {
        Some(hex) if (1..=6).contains(&hex.len()) => u32::from_str_radix(hex, 16).ok()?,
        None if (1..=7).contains(&digits.len()) => digits.parse().ok()?,
        _ => return None,
    };
    let c = char::from_u32(code).filter(|c| !c.is_control())?;
    Some((c, 2 + end + 1))
}

/// Entidades HTML más comunes en nombres de estaciones.
fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    const NAMED: &[(&str, &str)] = &[
        ("&amp;", "&"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&apos;", "'"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&aacute;", "á"),
        ("&eacute;", "é"),
        ("&iacute;", "í"),
        ("&oacute;", "ó"),
        ("&uacute;", "ú"),
        ("&agrave;", "à"),
        ("&egrave;", "è"),
        ("&ograve;", "ò"),
        ("&ntilde;", "ñ"),
        ("&ccedil;", "ç"),
        ("&iuml;", "ï"),
        ("&uuml;", "ü"),
        ("&middot;", "·"),
        ("&Aacute;", "Á"),
        ("&Eacute;", "É"),
        ("&Iacute;", "Í"),
        ("&Oacute;", "Ó"),
        ("&Uacute;", "Ú"),
        ("&Agrave;", "À"),
        ("&Egrave;", "È"),
        ("&Ograve;", "Ò"),
        ("&Ntilde;", "Ñ"),
        ("&Ccedil;", "Ç"),
    ];
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        if let Some((k, v)) = NAMED.iter().find(|(k, _)| rest.starts_with(k)) {
            out.push_str(v);
            rest = &rest[k.len()..];
        } else if let Some((c, len)) = numeric_entity(rest) {
            out.push(c);
            rest = &rest[len..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timeutil::{int_to_date, local_epoch};

    /// Fragmento real de la página (Pl. Espanya, 11/12/2026).
    const PAGE: &str = r#"<div style="background: grey; color: white;">Pl. Espanya</div>
				<div style="padding-left: 5px;">
					<span class="imagenParada"><img
						src="/geoportal-services/images/linea_metro_1.png"
						title="1" width="25px" height="25px" /></span><span
						style="position: relative; top: -5px; margin-left: 10px"> <span>1 - Bétera - Torrent</span>, <span>Destino</span> <b>Torrent</b> - <span>20:07:00</span></span>
				</div>
				<div style="padding-left: 5px;">
					<span class="imagenParada"><img
						src="/geoportal-services/images/linea_metro_2.png"
						title="1" width="25px" height="25px" /></span><span
						style="position: relative; top: -5px; margin-left: 10px"> <span>2 - Torrent Avinguda - Llíria</span>, <span>Destino</span> <b>Llíria</b> - <span>20:12:00</span></span>
				</div>
				<div style="padding-left: 5px;">
					<span class="imagenParada"><img
						src="/geoportal-services/images/linea_metro_1.png"
						title="1" width="25px" height="25px" /></span><span
						style="position: relative; top: -5px; margin-left: 10px"> <span>1 - Torrent - Seminari - CEU</span>, <span>Destino</span> <b>Seminari - CEU</b> - <span>20:15:00</span></span>
				</div>"#;

    fn at(date: i64, h: i8, m: i8) -> i64 {
        local_epoch(int_to_date(date).unwrap(), h, m)
    }

    #[test]
    fn reads_line_destination_and_time() {
        let now = at(20261211, 20, 5);
        let got = parse_salidas(PAGE, now);
        let rows: Vec<(&str, &str, i64)> = got
            .iter()
            .map(|a| (a.line.as_str(), a.destination.as_str(), a.time))
            .collect();
        assert_eq!(
            rows,
            vec![
                ("1", "Torrent", at(20261211, 20, 7)),
                ("2", "Llíria", at(20261211, 20, 12)),
                ("1", "Seminari - CEU", at(20261211, 20, 15)),
            ]
        );
        // Sin route_id propio: se busca el color por el número de línea.
        assert!(got.iter().all(|a| a.route_id.is_empty()));
    }

    #[test]
    fn a_time_after_midnight_is_tomorrow() {
        let page = "<span>3 - Rafelbunyol - Aeroport</span>, <span>Destino</span> <b>Aeroport</b> - <span>00:04:00</span>";
        let now = at(20261211, 23, 55);
        let got = parse_salidas(page, now);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].time, at(20261212, 0, 4));
    }

    #[test]
    fn past_departures_and_garbage_are_ignored() {
        let page = "<span>1 - A - B</span>, <span>Destino</span> <b>B</b> - <span>19:00:00</span>\
                    <span>x</span>, <span>Destino</span> <b>C</b> - <span>no</span>\
                    <span>5 - Marítim - Aeroport</span>, <span>Destino</span> <b></b> - <span>20:30:00</span>";
        assert!(parse_salidas(page, at(20261211, 20, 5)).is_empty());
        // Respuesta de error del servidor (estación inexistente).
        let err = r#"{"status":500,"error":"Internal Server Error"}"#;
        assert!(parse_salidas(err, at(20261211, 20, 5)).is_empty());
    }

    #[test]
    fn decodes_html_entities_in_names() {
        let page = "<span>9 - Riba-roja - Alboraia</span>, <span>Destino</span> <b>Alboraia &amp; Peris Arag&oacute;</b> - <span>20:20:00</span>";
        let got = parse_salidas(page, at(20261211, 20, 5));
        assert_eq!(got[0].destination, "Alboraia & Peris Aragó");
    }

    #[test]
    fn a_late_train_read_after_midnight_is_from_yesterday() {
        let page = "<span>1 - Bétera - Torrent</span>, <span>Destino</span> <b>Torrent</b> - <span>23:59:30</span>";
        let got = parse_salidas(page, at(20261212, 0, 0));
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].time, at(20261211, 23, 59) + 30);
        // Ya salió hace rato: no aparece como si fuera dentro de 24 h.
        assert!(parse_salidas(page, at(20261212, 0, 5)).is_empty());
    }

    #[test]
    fn decodes_numeric_entities() {
        let page = "<span>1 - A - B</span>, <span>Destino</span> <b>B&#233;tera &#x26; Ll&#xED;ria &#0; &#9999999999;</b> - <span>20:20:00</span>";
        let got = parse_salidas(page, at(20261211, 20, 5));
        assert_eq!(got[0].destination, "Bétera & Llíria &#0; &#9999999999;");
    }

    #[test]
    fn only_numeric_station_codes_are_used() {
        assert_eq!(station_code("24"), Some("24"));
        assert_eq!(station_code("198"), Some("198"));
        for bad in ["", "24a", "../1", "12345", "1 2"] {
            assert_eq!(station_code(bad), None, "{bad:?}");
        }
        assert_eq!(
            salidas_url("24"),
            "https://geoportal.valencia.es/geoportal-services/api/v1/salidas-metro.html?estacion=24&lang=es"
        );
    }
}
