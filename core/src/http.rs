//! Cliente HTTP (ureq + rustls con raíces de Mozilla incluidas).

use std::io::{Read, Write};
use std::sync::{Arc, Once};
use std::time::Duration;

use ureq::tls::{PemItem, RootCerts, TlsConfig, parse_pem};

use crate::error::{CoreError, Result};

static PROVIDER: Once = Once::new();

pub struct Http {
    agent: ureq::Agent,
}

impl Http {
    pub fn new() -> Self {
        // `ring` compila sin CMake con el NDK de Android.
        #[allow(deprecated)]
        PROVIDER.call_once(|| {
            let _ = rustls::crypto::ring::default_provider().install_default();
        });
        // En escritorio/CI puede haber un proxy con CA propia (SSL_CERT_FILE).
        let roots = std::env::var("SSL_CERT_FILE")
            .ok()
            .and_then(|p| std::fs::read(p).ok())
            .map(|pem| {
                parse_pem(&pem)
                    .filter_map(|i| match i {
                        Ok(PemItem::Certificate(c)) => Some(c),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
            .filter(|v| !v.is_empty())
            .map(|certs| RootCerts::Specific(Arc::new(certs)))
            .unwrap_or(RootCerts::WebPki);
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(600)))
            .timeout_connect(Some(Duration::from_secs(20)))
            .user_agent(concat!(
                "EgTrans/",
                env!("CARGO_PKG_VERSION"),
                " (+https://github.com/Egt17baa/EgTrans)"
            ))
            .tls_config(TlsConfig::builder().root_certs(roots).build())
            .http_status_as_error(true)
            .build()
            .new_agent();
        Self { agent }
    }

    pub fn get_string(&self, url: &str, timeout: Duration) -> Result<String> {
        let mut resp = self
            .agent
            .get(url)
            .config()
            .timeout_global(Some(timeout))
            .build()
            .call()?;
        resp.body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_string()
            .map_err(CoreError::from)
    }

    /// Descarga a fichero informando del progreso (bytes, total).
    pub fn download(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        dest: &mut impl Write,
        mut progress: impl FnMut(u64, u64),
    ) -> Result<u64> {
        let mut req = self.agent.get(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let mut resp = req.call()?;
        let total = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let mut reader = resp
            .body_mut()
            .with_config()
            .limit(2 * 1024 * 1024 * 1024)
            .reader();
        let mut buf = vec![0u8; 256 * 1024];
        let mut done = 0u64;
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            dest.write_all(&buf[..n])?;
            done += n as u64;
            progress(done, total);
        }
        Ok(done)
    }

    pub fn get_json(&self, url: &str, headers: &[(&str, &str)]) -> Result<serde_json::Value> {
        let mut req = self.agent.get(url);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let body = req.call()?.body_mut().read_to_string()?;
        Ok(serde_json::from_str(&body)?)
    }

    pub fn post_json(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &serde_json::Value,
    ) -> Result<serde_json::Value> {
        let mut req = self
            .agent
            .post(url)
            .header("Content-Type", "application/json");
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let body = req.send(body.to_string())?.body_mut().read_to_string()?;
        Ok(serde_json::from_str(&body)?)
    }
}
