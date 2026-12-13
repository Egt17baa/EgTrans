//! Cliente de la API MobilityLabs de la EMT de Madrid (tiempos de llegada).
//!
//! Cada usuario usa su propia cuenta gratuita de MobilityLabs: la app no
//! incluye ninguna clave. Doc: https://apidocs.emtmadrid.es

use std::fmt;

use ring::digest::{SHA256, digest};
use serde_json::{Value, json};
use zeroize::{Zeroize, Zeroizing};

use crate::error::{CoreError, Result};

pub const BASE: &str = "https://openapi.emtmadrid.es";

#[derive(Clone, uniffi::Record)]
pub struct EmtCredentials {
    /// Opción A: correo y contraseña de la cuenta de MobilityLabs.
    pub email: Option<String>,
    pub password: Option<String>,
    /// Opción B: X-ClientId y passKey de una aplicación registrada.
    pub client_id: Option<String>,
    pub pass_key: Option<String>,
}

/// Nunca muestra la contraseña ni la passKey.
impl fmt::Debug for EmtCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hidden = |s: &Option<String>| s.as_ref().map(|_| "***");
        f.debug_struct("EmtCredentials")
            .field("email", &self.email)
            .field("password", &hidden(&self.password))
            .field("client_id", &self.client_id)
            .field("pass_key", &hidden(&self.pass_key))
            .finish()
    }
}

/// Permite borrar de memoria las credenciales al terminar de usarlas.
impl Zeroize for EmtCredentials {
    fn zeroize(&mut self) {
        self.email.zeroize();
        self.password.zeroize();
        self.client_id.zeroize();
        self.pass_key.zeroize();
    }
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

/// Cabeceras de inicio de sesión; se borran de memoria al soltarse.
pub type LoginHeaders = Vec<(&'static str, Zeroizing<String>)>;

pub fn login_headers(c: &EmtCredentials) -> Result<LoginHeaders> {
    match c {
        EmtCredentials {
            client_id: Some(id),
            pass_key: Some(k),
            ..
        } if !id.is_empty() && !k.is_empty() => Ok(vec![
            ("X-ClientId", Zeroizing::new(id.clone())),
            ("passKey", Zeroizing::new(k.clone())),
        ]),
        EmtCredentials {
            email: Some(e),
            password: Some(p),
            ..
        } if !e.is_empty() && !p.is_empty() => Ok(vec![
            ("email", Zeroizing::new(e.clone())),
            ("password", Zeroizing::new(p.clone())),
        ]),
        _ => Err(CoreError::Auth {
            msg: "configura tu cuenta de EMT MobilityLabs en Ajustes".into(),
        }),
    }
}

/// Huella de la cuenta con la que se obtuvo un token (SHA-256 de las
/// cabeceras de inicio de sesión). Solo sirve para saber si las credenciales
/// han cambiado; no se guarda en ningún sitio.
pub fn fingerprint(headers: &LoginHeaders) -> [u8; 32] {
    let mut buf = Zeroizing::new(Vec::new());
    for (k, v) in headers {
        buf.extend_from_slice(k.as_bytes());
        buf.push(0);
        buf.extend_from_slice(v.as_bytes());
        buf.push(0);
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(digest(&SHA256, &buf).as_ref());
    out
}

/// Validez máxima que se acepta para un token, diga lo que diga el servidor.
pub const MAX_TOKEN_TTL: i64 = 24 * 3600;

/// Token de la EMT en memoria, ligado a las credenciales que lo obtuvieron.
#[derive(Default)]
pub struct TokenCache {
    entry: Option<(Zeroizing<String>, i64, [u8; 32])>,
}

impl TokenCache {
    /// Token vigente (con un minuto de margen) para esas credenciales.
    pub fn get(&self, owner: &[u8; 32], now: i64) -> Option<Zeroizing<String>> {
        match &self.entry {
            Some((tok, exp, o)) if o == owner && *exp > now + 60 => Some(tok.clone()),
            _ => None,
        }
    }

    pub fn put(&mut self, owner: [u8; 32], token: Zeroizing<String>, ttl: i64, now: i64) {
        let ttl = ttl.clamp(0, MAX_TOKEN_TTL);
        self.entry = Some((token, now + ttl, owner));
    }

    pub fn clear(&mut self) {
        self.entry = None;
    }
}

fn check_code(v: &Value) -> Result<()> {
    let code = v.get("code").and_then(Value::as_str).unwrap_or("");
    if code == "00" || code == "01" {
        return Ok(());
    }
    // La descripción de la EMT no se muestra: el texto es siempre propio.
    // 80: token caducado/no encontrado; 9x: usuario o clave incorrectos.
    if code == "80" {
        Err(CoreError::Auth {
            msg: "la sesión de la EMT ha caducado; vuelve a intentarlo".into(),
        })
    } else if code.starts_with('9') {
        Err(CoreError::Auth {
            msg: "la EMT no acepta el usuario, la contraseña o las claves de MobilityLabs".into(),
        })
    } else {
        let code: String = code.chars().filter(char::is_ascii_digit).take(4).collect();
        Err(CoreError::Network {
            msg: if code.is_empty() {
                "la EMT ha respondido con un error".into()
            } else {
                format!("la EMT ha respondido con un error (código {code})")
            },
        })
    }
}

/// Devuelve (token, segundos de validez).
pub fn parse_login(v: &Value) -> Result<(Zeroizing<String>, i64)> {
    check_code(v)?;
    let d = v
        .get("data")
        .and_then(|d| d.get(0))
        .ok_or_else(|| CoreError::data("login EMT sin datos"))?;
    let token = d
        .get("accessToken")
        .and_then(Value::as_str)
        .ok_or_else(|| CoreError::data("login EMT sin accessToken"))?;
    let token = Zeroizing::new(token.to_string());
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
        let (tok, ttl) = parse_login(&v).unwrap();
        assert_eq!((tok.as_str(), ttl), ("abc", 86399));
        let bad = json!({"code":"92","description":"Error: User not found","data":[]});
        assert!(matches!(parse_login(&bad), Err(CoreError::Auth { .. })));
    }

    #[test]
    fn emt_description_is_not_shown() {
        let auth = json!({"code":"98","description":"SECRETO"});
        assert!(
            matches!(check_code(&auth), Err(CoreError::Auth { msg }) if !msg.contains("SECRETO") && msg.contains("EMT"))
        );
        let other = json!({"code":"20","description":"SECRETO"});
        assert!(
            matches!(check_code(&other), Err(CoreError::Network { msg }) if msg == "la EMT ha respondido con un error (código 20)")
        );
        let expired = json!({"code":"80","description":"SECRETO"});
        assert!(
            matches!(check_code(&expired), Err(CoreError::Auth { msg }) if !msg.contains("SECRETO"))
        );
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

    fn creds(email: &str, password: &str) -> EmtCredentials {
        EmtCredentials {
            email: Some(email.into()),
            password: Some(password.into()),
            client_id: None,
            pass_key: None,
        }
    }

    #[test]
    fn debug_hides_secrets() {
        let mut c = creds("a@b.es", "s3cr3t");
        c.client_id = Some("id".into());
        c.pass_key = Some("pk-secreta".into());
        let s = format!("{c:?}");
        assert!(!s.contains("s3cr3t") && !s.contains("pk-secreta"), "{s}");
        assert!(s.contains("a@b.es"));
    }

    #[test]
    fn zeroize_clears_credentials() {
        let mut c = creds("a@b.es", "s3cr3t");
        c.zeroize();
        assert!(c.email.is_none() && c.password.is_none());
    }

    #[test]
    fn token_is_bound_to_the_credentials() {
        let a = fingerprint(&login_headers(&creds("a@b.es", "uno")).unwrap());
        let b = fingerprint(&login_headers(&creds("a@b.es", "dos")).unwrap());
        assert_ne!(a, b);
        let mut cache = TokenCache::default();
        cache.put(a, Zeroizing::new("tok".into()), 3600, 1000);
        assert_eq!(
            cache.get(&a, 1000).as_deref().map(String::as_str),
            Some("tok")
        );
        assert_eq!(
            cache.get(&b, 1000),
            None,
            "otra cuenta no reutiliza el token"
        );
        assert_eq!(
            cache.get(&a, 1000 + 3600 - 30),
            None,
            "caducado (margen de 60 s)"
        );
        cache.clear();
        assert_eq!(cache.get(&a, 1000), None);
    }

    #[test]
    fn token_ttl_is_capped() {
        let a = [7u8; 32];
        let mut cache = TokenCache::default();
        cache.put(a, Zeroizing::new("tok".into()), 10 * 365 * 24 * 3600, 0);
        assert!(cache.get(&a, MAX_TOKEN_TTL - 61).is_some());
        assert!(cache.get(&a, MAX_TOKEN_TTL).is_none());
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
