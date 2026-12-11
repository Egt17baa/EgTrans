//! Planificador de trayectos en Cercanías y metro, combinando redes.
//!
//! Todo se calcula en el dispositivo con los horarios descargados.

pub(crate) mod footpaths;
mod places;
pub(crate) mod timetable;

pub use places::{resolve, search_places};

/// Redes que entran en el planificador: trenes de cercanías y metros.
pub const PLANNER_FEEDS: [&str; 5] = [
    "renfe-cercanias",
    "crtm-metro",
    "crtm-metro-ligero",
    "fgv-metrovalencia",
    "tmb-metro",
];

/// Parada con hora (andén) que usa el cálculo.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StopNode {
    pub feed: String,
    pub stop_id: String,
    pub parent: Option<String>,
    pub lat: f64,
    pub lon: f64,
}

/// Una estación de una red concreta.
#[derive(Debug, Clone, PartialEq, Eq, Hash, uniffi::Record)]
pub struct PlaceStop {
    pub feed_id: String,
    pub stop_id: String,
}

/// Un lugar: estaciones de una o varias redes que están juntas («Sol», «Atocha»).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PlaceRef {
    pub stops: Vec<PlaceStop>,
}

/// Resultado de buscar un lugar.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct PlaceHit {
    pub name: String,
    pub place: PlaceRef,
    pub lines: Vec<crate::lines::TransferLine>,
    pub lat: f64,
    pub lon: f64,
}
