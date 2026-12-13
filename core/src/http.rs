//! Cliente HTTP (ureq + rustls).
//!
//! Seguridad:
//! - Solo HTTPS. Las redirecciones no las sigue ureq sino este módulo, una a
//!   una: nunca se sigue una redirección a `http://`, y las cabeceras del
//!   llamante (claves y credenciales) solo viajan mientras el destino sea el
//!   mismo origen (esquema, host y puerto) que la petición original.
//! - Las peticiones `POST` no siguen redirecciones.
//! - En Android se usan las CA del sistema que entrega la app; si no hay,
//!   las raíces de Mozilla incluidas en el binario.

use std::io::{Read, Write};
use std::sync::{Arc, Once};
use std::time::Duration;

use ureq::http::{Response, Uri};
use ureq::tls::{Certificate, RootCerts, TlsConfig};
use ureq::{Agent, Body};

use crate::error::{CoreError, Result};

static PROVIDER: Once = Once::new();

/// Número máximo de redirecciones que se siguen.
const MAX_HOPS: usize = 5;

/// Tiempo máximo sin recibir ni enviar datos: corta las conexiones paradas sin
/// limitar las descargas grandes que avanzan. Las descargas aguantan el doble,
/// para pasar un túnel sin cobertura.
const STALL_TIMEOUT: Duration = Duration::from_secs(30);

/// Tamaño máximo de una respuesta de tiempo real (ya descomprimida).
pub(crate) const RT_MAX_BYTES: u64 = 16 * 1024 * 1024;

/// Tamaño máximo de la respuesta de una API (EMT, TMB…).
pub(crate) const API_MAX_BYTES: u64 = 2 * 1024 * 1024;

/// Tiempo máximo de una llamada a una API (EMT, TMB…), que se hace con la
/// pantalla abierta.
const API_TIMEOUT: Duration = Duration::from_secs(15);

/// Tiempo máximo de la descarga de un feed (unos 225 MB a 1 Mbit/s).
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);

pub struct Http {
    agent: Agent,
    https_only: bool,
    /// Tiempo máximo sin datos de las llamadas a API (las descargas, el doble).
    stall: Duration,
}

enum Method<'a> {
    Get,
    Post(&'a str),
}

impl Http {
    /// Cliente que confía en las CA dadas (DER). Vacío = raíces por defecto.
    pub fn with_roots(system_roots: Vec<Vec<u8>>) -> Self {
        Self::build(select_roots(system_roots), true, STALL_TIMEOUT)
    }

    fn build(roots: RootCerts, https_only: bool, stall: Duration) -> Self {
        // `ring` compila sin CMake con el NDK de Android (aws-lc-rs no). Está
        // marcado como obsoleto solo porque no ofrece intercambio poscuántico.
        #[allow(deprecated)]
        PROVIDER.call_once(|| {
            let _ = rustls::crypto::ring::default_provider().install_default();
        });
        let agent = Agent::config_builder()
            .https_only(https_only)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(600)))
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_per_read(Some(stall))
            .timeout_per_write(Some(stall))
            .user_agent(concat!(
                "EgTrans/",
                env!("CARGO_PKG_VERSION"),
                " (+https://github.com/Egt17baa/EgTrans)"
            ))
            .tls_config(TlsConfig::builder().root_certs(roots).build())
            .http_status_as_error(true)
            .build()
            .new_agent();
        Self {
            agent,
            https_only,
            stall,
        }
    }

    /// Solo para pruebas con servidores locales sin TLS.
    #[cfg(test)]
    pub(crate) fn plain_for_tests() -> Self {
        Self::build(RootCerts::WebPki, false, STALL_TIMEOUT)
    }

    /// Como [`Http::plain_for_tests`], con un límite de espera sin datos corto.
    #[cfg(test)]
    pub(crate) fn plain_with_stall_for_tests(stall: Duration) -> Self {
        Self::build(RootCerts::WebPki, false, stall)
    }

    /// Hace la petición siguiendo las redirecciones de forma controlada.
    fn call(
        &self,
        url: &str,
        method: Method<'_>,
        headers: &[(&str, &str)],
        timeout: Duration,
        stall: Duration,
    ) -> Result<Response<Body>> {
        self.call_with(url, method, headers, &[], timeout, stall)
    }

    /// Como [`Self::call`]; `public` son cabeceras sin secretos (un rango) que
    /// se mandan también después de una redirección a otro sitio.
    fn call_with(
        &self,
        url: &str,
        method: Method<'_>,
        headers: &[(&str, &str)],
        public: &[(&str, &str)],
        timeout: Duration,
        stall: Duration,
    ) -> Result<Response<Body>> {
        // Cada llamada fija su tiempo máximo (el del agente se sustituiría por
        // `None`, sin límite, si se dejara vacío), y las redirecciones comparten
        // el mismo plazo en lugar de empezar de cero en cada salto.
        let deadline = std::time::Instant::now() + timeout;
        let stall = Some(stall);
        let mut current: Uri = url
            .parse()
            .map_err(|_| CoreError::data("dirección de la fuente de datos no válida"))?;
        self.check_scheme(&current)?;
        let mut send_headers = true;
        for _ in 0..=MAX_HOPS {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Err(CoreError::Network {
                    msg: "la fuente de datos no responde".into(),
                });
            }
            let timeout = Some(left);
            let target = current.to_string();
            let active: &[(&str, &str)] = if send_headers { headers } else { &[] };
            let resp = match method {
                Method::Get => {
                    let mut req = self
                        .agent
                        .get(&target)
                        .config()
                        .timeout_global(timeout)
                        .timeout_per_read(stall)
                        .build();
                    for (k, v) in active.iter().chain(public) {
                        req = req.header(*k, *v);
                    }
                    req.call()?
                }
                Method::Post(body) => {
                    let mut req = self
                        .agent
                        .post(&target)
                        .config()
                        .timeout_global(timeout)
                        .timeout_per_read(stall)
                        .build()
                        .header("Content-Type", "application/json");
                    for (k, v) in active {
                        req = req.header(*k, *v);
                    }
                    req.send(body)?
                }
            };
            if !resp.status().is_redirection() || resp.status().as_u16() == 304 {
                return Ok(resp);
            }
            if matches!(method, Method::Post(_)) {
                return Err(CoreError::Network {
                    msg: "la fuente de datos ha redirigido una petición que no se puede repetir"
                        .into(),
                });
            }
            let location = resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| CoreError::Network {
                    msg: "la fuente de datos redirige a una dirección no válida".into(),
                })?;
            let next = resolve(&current, location)?;
            self.check_scheme(&next)?;
            // Una vez fuera del origen, las cabeceras ya no vuelven a enviarse.
            send_headers = send_headers && same_origin(&current, &next);
            current = next;
        }
        Err(CoreError::Network {
            msg: "la fuente de datos redirige demasiadas veces o a un sitio no válido".into(),
        })
    }

    fn check_scheme(&self, uri: &Uri) -> Result<()> {
        if self.https_only && uri.scheme_str() != Some("https") {
            return Err(CoreError::Network {
                msg: "la fuente de datos pide una conexión no segura, y se ha rechazado".into(),
            });
        }
        Ok(())
    }

    pub fn get_string(&self, url: &str, timeout: Duration) -> Result<String> {
        let mut resp = self.call(url, Method::Get, &[], timeout, self.stall)?;
        resp.body_mut()
            .with_config()
            .limit(RT_MAX_BYTES)
            .read_to_string()
            .map_err(CoreError::from)
    }

    /// GET de un texto pequeño con tiempo de espera total y tamaño máximo.
    pub fn get_string_bounded(
        &self,
        url: &str,
        timeout: Duration,
        max_bytes: u64,
    ) -> Result<String> {
        let mut resp = self.call(url, Method::Get, &[], timeout, self.stall)?;
        resp.body_mut()
            .with_config()
            .limit(max_bytes)
            .read_to_string()
            .map_err(CoreError::from)
    }

    /// Descarga a un fichero informando del progreso (bytes, total). Con
    /// `resume`, pide solo lo que falta; si la fuente no lo admite, o responde
    /// con un rango que no es el pedido, se descarga entero. `open` recibe desde
    /// qué byte se escribe (0 o el pedido) y devuelve dónde escribir.
    pub fn download<W: Write>(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        resume: Option<Resume<'_>>,
        open: impl FnOnce(&Start) -> Result<W>,
        mut progress: impl FnMut(u64, u64),
        cancelled: impl Fn() -> bool,
    ) -> Result<u64> {
        let get = |public: &[(&str, &str)]| {
            self.call_with(
                url,
                Method::Get,
                headers,
                public,
                DOWNLOAD_TIMEOUT,
                self.stall * 2,
            )
        };
        // Sin compresión: el rango cuenta los bytes tal como llegan, y un zip
        // no gana nada con gzip.
        let plain = [("Accept-Encoding", "identity")];
        let whole = || -> Result<Response<Body>> {
            let resp = get(&plain)?;
            if resp.status().as_u16() == 200 {
                Ok(resp)
            } else {
                Err(CoreError::Network {
                    msg: UNEXPECTED.into(),
                })
            }
        };
        let (mut resp, offset) = match resume.filter(|r| r.offset > 0) {
            None => (whole()?, 0),
            Some(r) => {
                let range = format!("bytes={}-", r.offset);
                let mut public = vec![plain[0], ("Range", range.as_str())];
                if let Some(v) = r.validator {
                    public.push(("If-Range", v));
                }
                match get(&public) {
                    Ok(resp) if resp.status().as_u16() == 206 => {
                        if content_range_start(&resp) == Some(r.offset) {
                            (resp, r.offset)
                        } else {
                            drop(resp);
                            (whole()?, 0)
                        }
                    }
                    Ok(resp) if resp.status().as_u16() == 200 => (resp, 0),
                    // Cualquier otra respuesta (un 304, por ejemplo) no es el
                    // fichero: se deja lo descargado como está.
                    Ok(_) => {
                        return Err(CoreError::Network {
                            msg: UNEXPECTED.into(),
                        });
                    }
                    // El fichero ha cambiado de tamaño: se pide entero.
                    Err(CoreError::Network { msg }) if msg.ends_with("(HTTP 416)") => (whole()?, 0),
                    Err(e) => return Err(e),
                }
            }
        };
        let header = |name: &str| {
            resp.headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_string)
        };
        let length: u64 = header("content-length")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let start = Start {
            offset,
            total: if length > 0 {
                offset.saturating_add(length)
            } else {
                0
            },
            etag: header("etag").filter(|v| v.len() <= MAX_VALIDATOR),
            last_modified: header("last-modified").filter(|v| v.len() <= MAX_VALIDATOR),
        };
        let mut dest = open(&start)?;
        let mut reader = resp
            .body_mut()
            .with_config()
            .limit(MAX_DOWNLOAD.saturating_sub(offset))
            .reader();
        let mut buf = vec![0u8; 256 * 1024];
        let mut done = offset;
        loop {
            if cancelled() {
                // Cancelar gana a un fallo al guardar lo que quedaba en el búfer.
                let _ = dest.flush();
                return Err(CoreError::Cancelled);
            }
            // Un corte o un límite de tiempo al leer es de red (se reintenta);
            // solo los fallos al escribir en el disco son de almacenamiento.
            let n = match reader.read(&mut buf) {
                Ok(n) => n,
                Err(e) => {
                    if cancelled() {
                        let _ = dest.flush();
                        return Err(CoreError::Cancelled);
                    }
                    dest.flush()?;
                    return Err(CoreError::from_network_io(&e));
                }
            };
            if n == 0 {
                break;
            }
            dest.write_all(&buf[..n])?;
            done += n as u64;
            progress(done, start.total);
        }
        dest.flush()?;
        Ok(done)
    }

    pub fn get_json(&self, url: &str, headers: &[(&str, &str)]) -> Result<serde_json::Value> {
        let body = self
            .call(url, Method::Get, headers, API_TIMEOUT, self.stall)?
            .body_mut()
            .with_config()
            .limit(API_MAX_BYTES)
            .read_to_string()?;
        Ok(serde_json::from_str(&body)?)
    }

    /// GET de un JSON pequeño con tiempo de espera total y tamaño máximo, para
    /// servicios que pueden colgarse (el resto usa los límites del agente).
    pub fn get_json_bounded(
        &self,
        url: &str,
        timeout: Duration,
        max_bytes: u64,
    ) -> Result<serde_json::Value> {
        let body = self
            .call(url, Method::Get, &[], timeout, self.stall)?
            .body_mut()
            .with_config()
            .limit(max_bytes)
            .read_to_string()?;
        Ok(serde_json::from_str(&body)?)
    }

    pub fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        let text = body.to_string();
        let body = self
            .call(url, Method::Post(&text), headers, API_TIMEOUT, self.stall)?
            .body_mut()
            .with_config()
            .limit(API_MAX_BYTES)
            .read_to_string()?;
        Ok(serde_json::from_str(&body)?)
    }
}

/// Tamaño máximo de un feed descargado.
/// Respuesta que no es ni el fichero entero ni el trozo pedido.
const UNEXPECTED: &str = "la fuente de datos ha enviado una respuesta no válida";
const MAX_DOWNLOAD: u64 = 2 * 1024 * 1024 * 1024;
/// Largo máximo de un ETag o un Last-Modified que se guarda para continuar.
const MAX_VALIDATOR: usize = 256;

/// Descarga a medias que se quiere continuar.
pub struct Resume<'a> {
    /// Bytes que ya se tienen.
    pub offset: u64,
    /// ETag o Last-Modified de la primera respuesta, para `If-Range`.
    pub validator: Option<&'a str>,
}

/// Cómo empieza una descarga.
#[derive(Debug)]
pub struct Start {
    /// Byte desde el que se escribe: 0 o el pedido en [`Resume`].
    pub offset: u64,
    /// Tamaño total, si se conoce (0 si no).
    pub total: u64,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

/// Primer byte de un `Content-Range: bytes a-b/c`.
fn content_range_start(resp: &Response<Body>) -> Option<u64> {
    let v = resp.headers().get("content-range")?.to_str().ok()?;
    let range = v.trim().strip_prefix("bytes ")?;
    range.split('-').next()?.trim().parse().ok()
}

/// CA en las que se confía: las del sistema si las hay; si no, en escritorio
/// las de `SSL_CERT_FILE` (proxies corporativos) y, por último, las de Mozilla.
fn select_roots(system_roots: Vec<Vec<u8>>) -> RootCerts {
    let system: Vec<Certificate<'static>> = system_roots
        .iter()
        .map(|der| Certificate::from_der(der).to_owned())
        .collect();
    if !system.is_empty() {
        return RootCerts::Specific(Arc::new(system));
    }
    #[cfg(not(target_os = "android"))]
    if let Some(certs) = env_roots() {
        return RootCerts::Specific(Arc::new(certs));
    }
    RootCerts::WebPki
}

#[cfg(not(target_os = "android"))]
fn env_roots() -> Option<Vec<Certificate<'static>>> {
    use ureq::tls::{PemItem, parse_pem};
    let pem = std::fs::read(std::env::var("SSL_CERT_FILE").ok()?).ok()?;
    let certs: Vec<_> = parse_pem(&pem)
        .filter_map(|i| match i {
            Ok(PemItem::Certificate(c)) => Some(c),
            _ => None,
        })
        .collect();
    (!certs.is_empty()).then_some(certs)
}

fn default_port(uri: &Uri) -> Option<u16> {
    uri.port_u16().or(match uri.scheme_str() {
        Some("https") => Some(443),
        Some("http") => Some(80),
        _ => None,
    })
}

/// Mismo esquema, host y puerto.
fn same_origin(a: &Uri, b: &Uri) -> bool {
    a.scheme_str() == b.scheme_str()
        && a.host().map(str::to_ascii_lowercase) == b.host().map(str::to_ascii_lowercase)
        && default_port(a) == default_port(b)
}

/// Resuelve el destino de una redirección (absoluto o relativo) respecto a `base`.
fn resolve(base: &Uri, location: &str) -> Result<Uri> {
    let bad = || CoreError::Network {
        msg: "la fuente de datos redirige a una dirección no válida".into(),
    };
    let scheme = base.scheme_str().ok_or_else(bad)?;
    let authority = base.authority().ok_or_else(bad)?.as_str();
    let full = if location.contains("://") {
        location.to_string()
    } else if let Some(rest) = location.strip_prefix("//") {
        format!("{scheme}://{rest}")
    } else if location.starts_with('/') {
        format!("{scheme}://{authority}{location}")
    } else {
        let path = base.path();
        let dir = &path[..path.rfind('/').map_or(0, |i| i + 1)];
        let dir = if dir.is_empty() { "/" } else { dir };
        format!("{scheme}://{authority}{dir}{location}")
    };
    let uri: Uri = full.parse().map_err(|_| bad())?;
    if uri.host().is_none() {
        return Err(bad());
    }
    Ok(uri)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    fn uri(s: &str) -> Uri {
        s.parse().unwrap()
    }

    #[test]
    fn resolves_absolute_and_relative_locations() {
        let base = uri("https://a.es/api/v1/fichero?x=1");
        assert_eq!(
            resolve(&base, "https://b.es/z").unwrap().to_string(),
            "https://b.es/z"
        );
        assert_eq!(
            resolve(&base, "//c.es/y").unwrap().to_string(),
            "https://c.es/y"
        );
        assert_eq!(
            resolve(&base, "/raiz").unwrap().to_string(),
            "https://a.es/raiz"
        );
        assert_eq!(
            resolve(&base, "otro.zip").unwrap().to_string(),
            "https://a.es/api/v1/otro.zip"
        );
    }

    #[test]
    fn origin_compares_scheme_host_and_port() {
        assert!(same_origin(
            &uri("https://A.es/x"),
            &uri("https://a.es:443/y")
        ));
        assert!(!same_origin(&uri("https://a.es/x"), &uri("https://b.es/x")));
        assert!(!same_origin(&uri("https://a.es/x"), &uri("http://a.es/x")));
        assert!(!same_origin(
            &uri("https://a.es/x"),
            &uri("https://a.es:8443/x")
        ));
    }

    #[test]
    fn bad_urls_are_not_echoed() {
        let http = Http::with_roots(Vec::new());
        let err = http.get_string("ht tp://SECRETO", Duration::from_secs(1));
        assert!(
            matches!(&err, Err(e) if !e.to_string().contains("SECRETO")),
            "{err:?}"
        );
        let err = resolve(&uri("https://a.es/x"), "https://SECRETO con espacios/");
        assert!(
            matches!(&err, Err(e) if !e.to_string().contains("SECRETO")),
            "{err:?}"
        );
        let err = http.get_string("http://SECRETO/", Duration::from_secs(1));
        assert!(
            matches!(&err, Err(e) if !e.to_string().contains("SECRETO")),
            "{err:?}"
        );
    }

    #[test]
    fn https_only_rejects_plain_urls() {
        let http = Http::with_roots(Vec::new());
        let err = http.get_string("http://example.com/", Duration::from_secs(1));
        assert!(matches!(err, Err(CoreError::Network { .. })), "{err:?}");
    }

    /// Servidor HTTP mínimo: responde `n` peticiones con `reply(ruta)` y
    /// devuelve por el canal las cabeceras recibidas (en minúsculas).
    fn server(
        n: usize,
        reply: impl Fn(&str) -> String + Send + 'static,
    ) -> (u16, mpsc::Receiver<(String, Vec<String>)>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for stream in listener.incoming().take(n) {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                reader.read_line(&mut first).unwrap();
                let path = first.split_whitespace().nth(1).unwrap_or("/").to_string();
                let mut headers = Vec::new();
                let mut len = 0usize;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    let line = line.trim_end().to_ascii_lowercase();
                    if line.is_empty() {
                        break;
                    }
                    if let Some(v) = line.strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap_or(0);
                    }
                    headers.push(line);
                }
                let mut body = vec![0; len];
                reader.read_exact(&mut body).unwrap();
                stream.write_all(reply(&path).as_bytes()).unwrap();
                tx.send((path, headers)).unwrap();
            }
        });
        (port, rx)
    }

    fn ok(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    fn redirect(to: &str) -> String {
        format!(
            "HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
    }

    fn has_key(headers: &[String]) -> bool {
        headers.iter().any(|h| h.starts_with("apikey:"))
    }

    #[test]
    fn credentials_are_not_sent_to_another_origin() {
        let (b_port, b_rx) = server(1, |_| ok("{}"));
        let (a_port, a_rx) = server(1, move |_| {
            redirect(&format!("http://127.0.0.1:{b_port}/fin"))
        });
        let http = Http::plain_for_tests();
        let v = http
            .get_json(
                &format!("http://127.0.0.1:{a_port}/ini"),
                &[("ApiKey", "secreta")],
            )
            .unwrap();
        assert_eq!(v, serde_json::json!({}));
        let (_, a_headers) = a_rx.recv().unwrap();
        let (path, b_headers) = b_rx.recv().unwrap();
        assert!(has_key(&a_headers), "el origen sí recibe la clave");
        assert_eq!(path, "/fin");
        assert!(!has_key(&b_headers), "el otro origen no debe recibirla");
    }

    #[test]
    fn credentials_are_kept_within_the_same_origin() {
        let (port, rx) = server(2, |path| {
            if path == "/ini" {
                redirect("/fin")
            } else {
                ok("[]")
            }
        });
        let http = Http::plain_for_tests();
        http.get_json(
            &format!("http://127.0.0.1:{port}/ini"),
            &[("ApiKey", "secreta")],
        )
        .unwrap();
        let (_, first) = rx.recv().unwrap();
        let (path, second) = rx.recv().unwrap();
        assert_eq!(path, "/fin");
        assert!(has_key(&first) && has_key(&second));
    }

    #[test]
    fn post_does_not_follow_redirects() {
        let (port, _rx) = server(1, |_| redirect("/otra"));
        let http = Http::plain_for_tests();
        let err = http.post_json(
            &format!("http://127.0.0.1:{port}/login"),
            &[("password", "x")],
            &serde_json::json!({}),
        );
        assert!(matches!(err, Err(CoreError::Network { .. })), "{err:?}");
    }

    #[test]
    fn redirect_loops_are_cut() {
        let (port, _rx) = server(MAX_HOPS + 1, |_| redirect("/otra"));
        let http = Http::plain_for_tests();
        let err = http.get_string(&format!("http://127.0.0.1:{port}/"), Duration::from_secs(5));
        assert!(matches!(err, Err(CoreError::Network { .. })), "{err:?}");
    }

    #[test]
    fn get_string_rejects_bodies_over_the_realtime_limit() {
        let big = "x".repeat(RT_MAX_BYTES as usize + 1);
        let (port, _rx) = server(1, move |_| ok(&big));
        let http = Http::plain_for_tests();
        let r = http.get_string(
            &format!("http://127.0.0.1:{port}/"),
            Duration::from_secs(20),
        );
        assert!(r.is_err(), "aceptó {} bytes", RT_MAX_BYTES + 1);
    }

    #[test]
    fn redirects_share_one_deadline() {
        let (port, _rx) = server(MAX_HOPS + 1, |_| {
            thread::sleep(Duration::from_millis(600));
            redirect("/otra")
        });
        let http = Http::plain_for_tests();
        let t0 = std::time::Instant::now();
        let r = http.get_string(&format!("http://127.0.0.1:{port}/"), Duration::from_secs(1));
        assert!(r.is_err());
        assert!(
            t0.elapsed() < Duration::from_millis(2500),
            "{:?}",
            t0.elapsed()
        );
    }

    #[test]
    fn api_answers_have_a_size_limit() {
        let big = format!("\"{}\"", "x".repeat(API_MAX_BYTES as usize + 1));
        let (port, _rx) = server(1, move |_| ok(&big));
        let http = Http::plain_for_tests();
        assert!(
            http.get_json(&format!("http://127.0.0.1:{port}/"), &[])
                .is_err()
        );
    }

    /// Servidor que manda las cabeceras y parte del cuerpo y después se calla.
    fn stalling_server() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut b = [0u8; 4096];
            let _ = s.read(&mut b);
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n{")
                .unwrap();
            thread::sleep(Duration::from_secs(30));
        });
        port
    }

    fn finishes_within<T: Send + 'static>(
        f: impl FnOnce() -> T + Send + 'static,
        secs: u64,
    ) -> Option<T> {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(f());
        });
        rx.recv_timeout(Duration::from_secs(secs)).ok()
    }

    #[test]
    fn post_json_gives_up_when_the_server_stalls() {
        let port = stalling_server();
        let http = Http::plain_with_stall_for_tests(Duration::from_secs(1));
        let r = finishes_within(
            move || {
                http.post_json(
                    &format!("http://127.0.0.1:{port}/x"),
                    &[],
                    &serde_json::json!({}),
                )
                .is_err()
            },
            8,
        );
        assert_eq!(r, Some(true), "post_json se quedó colgada");
    }

    #[test]
    fn get_json_gives_up_when_the_server_stalls() {
        let port = stalling_server();
        let http = Http::plain_with_stall_for_tests(Duration::from_secs(1));
        let r = finishes_within(
            move || {
                http.get_json(&format!("http://127.0.0.1:{port}/x"), &[])
                    .is_err()
            },
            8,
        );
        assert_eq!(r, Some(true), "get_json se quedó colgada");
    }

    #[test]
    fn download_gives_up_when_the_server_stalls() {
        let port = stalling_server();
        let http = Http::plain_with_stall_for_tests(Duration::from_secs(1));
        let r = finishes_within(
            move || {
                let mut out = Vec::new();
                // Un corte de la conexión es un error de red (se reintenta), no
                // de almacenamiento.
                matches!(
                    http.download(
                        &format!("http://127.0.0.1:{port}/x"),
                        &[],
                        None,
                        |_| Ok(&mut out),
                        |_, _| {},
                        || false,
                    ),
                    Err(CoreError::Network { .. })
                )
            },
            8,
        );
        assert_eq!(r, Some(true), "la descarga se quedó colgada");
    }

    #[test]
    fn system_roots_take_precedence() {
        assert!(matches!(
            select_roots(vec![vec![0x30, 0x00]]),
            RootCerts::Specific(_)
        ));
    }
}
