//! # egtrans-core
//!
//! Núcleo de EgTrans, la app de transporte público en tiempo real de España.
//! Descarga horarios GTFS de fuentes abiertas, los guarda en SQLite y los
//! combina con el tiempo real de Renfe (GTFS-RT) y de la EMT de Madrid.
//!
//! Se expone a Kotlin con [UniFFI](https://mozilla.github.io/uniffi-rs/).

uniffi::setup_scaffolding!();

pub mod cancel;
pub mod catalog;
pub mod crtm;
pub mod db;
pub mod emt;
mod engine;
pub mod error;
pub mod fgv;
mod http;
pub mod import;
pub mod itineraries;
pub mod lines;
pub mod model;
pub mod planner;
pub mod queries;
pub mod realtime;
pub mod text;
pub mod timeutil;

pub use cancel::CancelToken;
pub use catalog::{FeedInfo, RealtimeKind, TransportMode};
pub use crtm::CrtmArrival;
pub use emt::{BusArrival, EmtCredentials};
pub use engine::{EgTrans, SyncListener};
pub use error::CoreError;
pub use import::ImportStats;
pub use model::*;

/// Versión del núcleo (para la pantalla "Acerca de").
#[uniffi::export]
pub fn core_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
