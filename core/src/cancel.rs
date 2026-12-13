//! Cancelación cooperativa de las operaciones largas (descargar e importar).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::{CoreError, Result};

/// Señal para cancelar una descarga. La app crea una por red y la cancela si
/// el usuario lo pide o Android para el trabajo; el núcleo la consulta en cada
/// bloque descargado y cada pocos miles de filas importadas.
#[derive(Debug, Default, uniffi::Object)]
pub struct CancelToken {
    flag: AtomicBool,
}

#[uniffi::export]
impl CancelToken {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
}

impl CancelToken {
    /// `Err(Cancelled)` si se ha pedido cancelar.
    pub(crate) fn check(&self) -> Result<()> {
        if self.is_cancelled() {
            Err(CoreError::Cancelled)
        } else {
            Ok(())
        }
    }
}

/// Comprueba un token opcional.
pub(crate) fn check(token: Option<&Arc<CancelToken>>) -> Result<()> {
    token.map_or(Ok(()), |t| t.check())
}
