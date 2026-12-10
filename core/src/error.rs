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

impl From<rusqlite::Error> for CoreError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Storage { msg: e.to_string() }
    }
}
impl From<std::io::Error> for CoreError {
    fn from(e: std::io::Error) -> Self {
        Self::Storage { msg: e.to_string() }
    }
}
impl From<csv::Error> for CoreError {
    fn from(e: csv::Error) -> Self {
        Self::Data { msg: e.to_string() }
    }
}
impl From<zip::result::ZipError> for CoreError {
    fn from(e: zip::result::ZipError) -> Self {
        Self::Data { msg: e.to_string() }
    }
}
impl From<serde_json::Error> for CoreError {
    fn from(e: serde_json::Error) -> Self {
        Self::Data { msg: e.to_string() }
    }
}
impl From<ureq::Error> for CoreError {
    fn from(e: ureq::Error) -> Self {
        match e {
            ureq::Error::StatusCode(401 | 403) => Self::Auth { msg: e.to_string() },
            other => Self::Network {
                msg: other.to_string(),
            },
        }
    }
}
