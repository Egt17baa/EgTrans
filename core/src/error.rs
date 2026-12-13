//! Errores del núcleo, expuestos a Kotlin como excepciones.

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CoreError {
    #[error("Error de red: {msg}")]
    Network { msg: String },
    #[error("Datos no válidos: {msg}")]
    Data { msg: String },
    #[error("Error de almacenamiento: {msg}")]
    Storage { msg: String },
    #[error("No encontrado: {msg}")]
    NotFound { msg: String },
    #[error("Credenciales necesarias o no válidas: {msg}")]
    Auth { msg: String },
    /// El usuario ha cancelado la operación.
    #[error("Cancelado")]
    Cancelled,
}

pub type Result<T, E = CoreError> = std::result::Result<T, E>;

impl CoreError {
    pub fn data(msg: impl Into<String>) -> Self {
        Self::Data { msg: msg.into() }
    }
    pub fn not_found(msg: impl Into<String>) -> Self {
        Self::NotFound { msg: msg.into() }
    }
}

// Los textos de los errores son siempre propios: nunca llevan lo que dice el
// servidor ni el texto técnico de una biblioteca, porque se muestran tal cual.

const BAD_FORMAT: &str = "el fichero de la fuente tiene un formato no válido";
const NOT_SAVED: &str = "no se han podido guardar los datos";

impl From<rusqlite::Error> for CoreError {
    fn from(e: rusqlite::Error) -> Self {
        let full = matches!(
            &e,
            rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::DiskFull
        );
        Self::Storage {
            msg: if full { DISK_FULL } else { NOT_SAVED }.into(),
        }
    }
}

const DISK_FULL: &str = "no queda espacio en el móvil";

impl From<std::io::Error> for CoreError {
    fn from(e: std::io::Error) -> Self {
        let msg = if e.kind() == std::io::ErrorKind::StorageFull {
            DISK_FULL
        } else {
            NOT_SAVED
        };
        Self::Storage { msg: msg.into() }
    }
}
// Lo que falla al leer el zip descargado (CRC, fichero cortado, límites) es
// un problema de los datos de la fuente, no del almacenamiento del móvil.
impl From<csv::Error> for CoreError {
    fn from(e: csv::Error) -> Self {
        if let csv::ErrorKind::Io(io) = e.kind() {
            if let Some(limit) = io
                .get_ref()
                .and_then(|inner| inner.downcast_ref::<crate::import::FeedLimit>())
            {
                return Self::data(limit.0);
            }
        }
        Self::data(BAD_FORMAT)
    }
}
impl From<zip::result::ZipError> for CoreError {
    fn from(_: zip::result::ZipError) -> Self {
        Self::data(BAD_FORMAT)
    }
}
impl From<serde_json::Error> for CoreError {
    fn from(e: serde_json::Error) -> Self {
        match e.io_error_kind() {
            Some(kind) => std::io::Error::from(kind).into(),
            None => Self::data(BAD_FORMAT),
        }
    }
}

impl CoreError {
    /// Fallo al leer de la red: un tiempo agotado o un corte.
    pub(crate) fn from_network_io(e: &std::io::Error) -> Self {
        use std::io::ErrorKind::*;
        // ureq envuelve sus propios errores de lectura en un `io::Error`.
        if let Some(u) = e.get_ref().and_then(|i| i.downcast_ref::<ureq::Error>()) {
            return match u {
                ureq::Error::Timeout(_) | ureq::Error::BodyStalled => Self::Network {
                    msg: NO_ANSWER.into(),
                },
                ureq::Error::BodyExceedsLimit(_) => {
                    Self::data("la respuesta de la fuente de datos es demasiado grande")
                }
                _ => Self::Network { msg: CUT.into() },
            };
        }
        let msg = match e.kind() {
            TimedOut | WouldBlock => NO_ANSWER,
            _ => CUT,
        };
        Self::Network { msg: msg.into() }
    }
}

const NO_ANSWER: &str = "la fuente de datos no responde";
const CUT: &str = "la conexión se ha cortado";

impl From<ureq::Error> for CoreError {
    fn from(e: ureq::Error) -> Self {
        use ureq::Error as E;
        let msg = match e {
            E::StatusCode(code @ (401 | 403)) => {
                return Self::Auth {
                    msg: format!("la fuente de datos no acepta la clave o la cuenta (HTTP {code})"),
                };
            }
            E::StatusCode(code) => {
                format!("la fuente de datos ha respondido con un error (HTTP {code})")
            }
            E::Timeout(_) | E::BodyStalled => NO_ANSWER.into(),
            E::Io(io) => return Self::from_network_io(&io),
            E::HostNotFound => "no se encuentra el servidor de la fuente de datos".into(),
            E::BadUri(_) | E::Http(_) => "dirección de la fuente de datos no válida".into(),
            E::Tls(_) | E::Pem(_) | E::Rustls(_) | E::TlsRequired | E::RequireHttpsOnly(_) => {
                "la conexión segura con la fuente de datos no es válida".into()
            }
            E::BodyExceedsLimit(_) => {
                "la respuesta de la fuente de datos es demasiado grande".into()
            }
            E::Decompress(..) | E::Protocol(_) | E::LargeResponseHeader(..) => {
                "la fuente de datos ha enviado una respuesta no válida".into()
            }
            E::TooManyRedirects | E::RedirectFailed => {
                "la fuente de datos redirige demasiadas veces o a un sitio no válido".into()
            }
            _ => "sin conexión con la fuente de datos".into(),
        };
        Self::Network { msg }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    fn net(e: CoreError) -> String {
        match e {
            CoreError::Network { msg } => msg,
            other => panic!("se esperaba Network: {other:?}"),
        }
    }

    #[test]
    fn read_errors_wrapped_by_ureq_are_classified() {
        let wrap = |e: ureq::Error| io::Error::other(e);
        assert_eq!(
            net(CoreError::from_network_io(&wrap(ureq::Error::BodyStalled))),
            NO_ANSWER
        );
        assert_eq!(
            net(CoreError::from_network_io(&wrap(ureq::Error::Timeout(
                ureq::Timeout::PerCall
            )))),
            NO_ANSWER
        );
        // Pasarse del límite no es un corte: el parcial se descarta.
        assert!(matches!(
            CoreError::from_network_io(&wrap(ureq::Error::BodyExceedsLimit(10))),
            CoreError::Data { .. }
        ));
        assert_eq!(
            net(CoreError::from_network_io(&io::Error::from(
                io::ErrorKind::ConnectionReset
            ))),
            CUT
        );
    }

    #[test]
    fn ureq_errors_do_not_carry_server_text() {
        assert_eq!(
            net(ureq::Error::StatusCode(500).into()),
            "la fuente de datos ha respondido con un error (HTTP 500)"
        );
        assert!(matches!(
            CoreError::from(ureq::Error::StatusCode(403)),
            CoreError::Auth { msg } if msg == "la fuente de datos no acepta la clave o la cuenta (HTTP 403)"
        ));
        assert_eq!(
            net(ureq::Error::Timeout(ureq::Timeout::Global).into()),
            "la fuente de datos no responde"
        );
        assert_eq!(
            net(ureq::Error::HostNotFound.into()),
            "no se encuentra el servidor de la fuente de datos"
        );
        assert_eq!(
            net(ureq::Error::BadUri("https://servidor/SECRETO".into()).into()),
            "dirección de la fuente de datos no válida"
        );
        let cut = io::Error::new(io::ErrorKind::ConnectionReset, "SECRETO");
        assert_eq!(
            net(ureq::Error::Io(cut).into()),
            "la conexión se ha cortado"
        );
        assert_eq!(
            net(ureq::Error::ConnectProxyFailed("SECRETO".into()).into()),
            "sin conexión con la fuente de datos"
        );
    }

    #[test]
    fn data_and_storage_errors_have_fixed_texts() {
        let csv = csv::ReaderBuilder::new()
            .from_reader("a,b\n1,2,3\n".as_bytes())
            .records()
            .find_map(|r| r.err())
            .unwrap();
        assert!(
            matches!(CoreError::from(csv), CoreError::Data { msg } if msg == "el fichero de la fuente tiene un formato no válido")
        );
        let json = serde_json::from_str::<serde_json::Value>("SECRETO").unwrap_err();
        assert!(
            matches!(CoreError::from(json), CoreError::Data { msg } if msg == "el fichero de la fuente tiene un formato no válido")
        );
        let full = io::Error::new(io::ErrorKind::StorageFull, "x");
        assert!(
            matches!(CoreError::from(full), CoreError::Storage { msg } if msg == "no queda espacio en el móvil")
        );
        let other = io::Error::other("x");
        assert!(
            matches!(CoreError::from(other), CoreError::Storage { msg } if msg == "no se han podido guardar los datos")
        );
    }
}
