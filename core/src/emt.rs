//! Cliente de la API MobilityLabs de la EMT de Madrid (tiempos de llegada).
//!
//! Cada usuario usa su propia cuenta gratuita de MobilityLabs: la app no
//! incluye ninguna clave. Doc: https://apidocs.emtmadrid.es

use serde_json::{Value, json};

use crate::error::{CoreError, Result};

pub const BASE: &str = "https://openapi.emtmadrid.es";

#[derive(Debug, Clone, uniffi::Record)]
pub struct EmtCredentials {
    /// Opción A: correo y contraseña de la cuenta de MobilityLabs.
    pub email: Option<String>,
    pub password: Option<String>,
    /// Opción B: X-ClientId y passKey de una aplicación registrada.
    pub client_id: Option<String>,
    pub pass_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BusArrival {
    pub line: String,
    pub destination: String,
    pub seconds: i64,
    pub distance_m: Option<i64>,
    pub bus_id: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

pub fn login_headers(c: &EmtCredentials) -> Result<Vec<(&'static str, String)>> {
    match c {
        EmtCredentials {
            client_id: Some(id),
            pass_key: Some(k),
            ..
        } if !id.is_empty() && !k.is_empty() => {
            Ok(vec![("X-ClientId", id.clone()), ("passKey", k.clone())])
        }
        EmtCredentials {
            email: Some(e),
            password: Some(p),
            ..
        } if !e.is_empty() && !p.is_empty() => {
            Ok(vec![("email", e.clone()), ("password", p.clone())])
        }
        _ => Err(CoreError::Auth {
            msg: "configura tu cuenta de EMT MobilityLabs en Ajustes".into(),
        }),
    }
}

fn check_code(v: &Value) -> Result<()> {
    let code = v.get("code").and_then(Value::as_str).unwrap_or("");
    if code == "00" || code == "01" {
        return Ok(());
    }
    let desc = v
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("respuesta inesperada")
        .to_string();
    // 80: token caducado/no encontrado; 9x: usuario o clave incorrectos.
    if code == "80" || code.starts_with('9') {
        Err(CoreError::Auth { msg: desc })
    } else {
        Err(CoreError::Network {
            msg: format!("EMT {code}: {desc}"),
        })
    }
}

/// Devuelve (token, segundos de validez).
pub fn parse_login(v: &Value) -> Result<(String, i64)> {
    check_code(v)?;
    let d = v
        .get("data")
        .and_then(|d| d.get(0))
        .ok_or_else(|| CoreError::data("login EMT sin datos"))?;
    let token = d
        .get("accessToken")
        .and_then(Value::as_str)
        .ok_or_else(|| CoreError::data("login EMT sin accessToken"))?
        .to_string();
    let ttl = d
        .get("tokenSecExpiration")
        .and_then(Value::as_i64)
        .unwrap_or(3600);
    Ok((token, ttl))
}

pub fn arrivals_body(date_yyyymmdd: &str) -> Value {
    json!({
        "cultureInfo": "ES",
        "Text_StopRequired_YN": "N",
        "Text_EstimationsRequired_YN": "Y",
        "Text_IncidencesRequired_YN": "N",
        "DateTime_Referenced_Incidencies_YYYYMMDD": date_yyyymmdd
    })
}

pub fn parse_arrivals(v: &Value) -> Result<Vec<BusArrival>> {
    check_code(v)?;
    let arrives = v
        .get("data")
        .and_then(|d| d.get(0))
        .and_then(|d| d.get("Arrive"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut out: Vec<BusArrival> = arrives
        .iter()
        .map(|a| {
            let coords = a
                .get("geometry")
                .and_then(|g| g.get("coordinates"))
                .and_then(Value::as_array);
            BusArrival {
                line: a.get("line").map(value_to_string).unwrap_or_default(),
                destination: crate::text::pretty_name(
                    &a.get("destination")
                        .map(value_to_string)
                        .unwrap_or_default(),
                ),
                seconds: a.get("estimateArrive").and_then(Value::as_i64).unwrap_or(0),
                distance_m: a.get("DistanceBus").and_then(Value::as_i64),
                bus_id: a.get("bus").map(value_to_string),
                lon: coords.and_then(|c| c.first()).and_then(Value::as_f64),
                lat: coords.and_then(|c| c.get(1)).and_then(Value::as_f64),
            }
        })
        .collect();
    out.sort_by_key(|a| a.seconds);
    Ok(out)
}

fn value_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_string(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_login() {
        let v = json!({"code":"01","data":[{"accessToken":"abc","tokenSecExpiration":86399}]});
        assert_eq!(parse_login(&v).unwrap(), ("abc".into(), 86399));
        let bad = json!({"code":"92","description":"Error: User not found","data":[]});
        assert!(matches!(parse_login(&bad), Err(CoreError::Auth { .. })));
    }

    #[test]
    fn parses_arrivals_sorted() {
        let v = json!({"code":"00","data":[{"Arrive":[
            {"line":"27","stop":"72","destination":"PLAZA CASTILLA","estimateArrive":420,"DistanceBus":1500,"bus":4521,
             "geometry":{"type":"Point","coordinates":[-3.69,40.42]}},
            {"line":"5","stop":"72","destination":"CHAMARTIN","estimateArrive":60,"DistanceBus":200,"bus":"4600"}
        ]}]});
        let a = parse_arrivals(&v).unwrap();
        assert_eq!(a[0].line, "5");
        assert_eq!(a[1].destination, "Plaza Castilla");
        assert_eq!(a[1].bus_id.as_deref(), Some("4521"));
        assert_eq!(a[1].lat, Some(40.42));
    }

    #[test]
    fn needs_credentials() {
        let c = EmtCredentials {
            email: None,
            password: None,
            client_id: None,
            pass_key: None,
        };
        assert!(login_headers(&c).is_err());
    }
}
