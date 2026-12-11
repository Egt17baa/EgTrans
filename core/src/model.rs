//! Tipos expuestos a Kotlin.

use crate::catalog::TransportMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum RailNetwork {
    /// Cercanías y Rodalies de toda España.
    Cercanias,
    /// AVE, Avlo, Alvia, Intercity, Euromed, Media Distancia.
    LargaDistancia,
}

impl RailNetwork {
    pub fn feed_id(self) -> &'static str {
        match self {
            Self::Cercanias => "renfe-cercanias",
            Self::LargaDistancia => "renfe-ld",
        }
    }

    pub fn urls(self) -> &'static [&'static str] {
        match self {
            Self::Cercanias => &[
                "https://gtfsrt.renfe.com/trip_updates.json",
                "https://gtfsrt.renfe.com/vehicle_positions.json",
                "https://gtfsrt.renfe.com/alerts.json",
            ],
            Self::LargaDistancia => &[
                "https://gtfsrt.renfe.com/trip_updates_LD.json",
                "https://gtfsrt.renfe.com/vehicle_positions_LD.json",
            ],
        }
    }

    pub fn for_feed(feed_id: &str) -> Option<Self> {
        match feed_id {
            "renfe-cercanias" => Some(Self::Cercanias),
            "renfe-ld" => Some(Self::LargaDistancia),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct StopInfo {
    pub feed_id: String,
    pub stop_id: String,
    pub code: Option<String>,
    pub name: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub mode: TransportMode,
    pub distance_m: Option<f64>,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Departure {
    pub feed_id: String,
    pub trip_id: String,
    pub stop_id: String,
    /// Día de servicio AAAAMMDD.
    pub service_date: i64,
    pub line: String,
    pub line_name: Option<String>,
    pub color: Option<String>,
    pub text_color: Option<String>,
    pub mode: TransportMode,
    pub headsign: String,
    pub train_number: Option<String>,
    /// Hora programada (epoch, s).
    pub scheduled: i64,
    /// Hora estimada en tiempo real (epoch, s).
    pub estimated: Option<i64>,
    pub delay_secs: Option<i64>,
    pub cancelled: bool,
    pub realtime: bool,
    /// Servicio por frecuencias ("cada N min"): la hora es orientativa.
    pub headway_secs: Option<i64>,
    pub platform: Option<String>,
}

impl Departure {
    pub fn best_time(&self) -> i64 {
        self.estimated.unwrap_or(self.scheduled)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum StopStatus {
    Passed,
    AtStop,
    Next,
    Upcoming,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TripStop {
    pub stop_id: String,
    pub name: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub seq: i64,
    /// `false` si la fuente no da la hora de paso por esta parada (las horas
    /// programadas son entonces las de salida del viaje y no deben mostrarse).
    pub time_known: bool,
    pub scheduled_arrival: i64,
    pub scheduled_departure: i64,
    pub estimated_arrival: Option<i64>,
    pub estimated_departure: Option<i64>,
    pub status: StopStatus,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct VehicleState {
    pub lat: f64,
    pub lon: f64,
    pub bearing: Option<f32>,
    pub status: Option<String>,
    pub stop_id: Option<String>,
    pub updated: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TripDetails {
    pub feed_id: String,
    pub trip_id: String,
    pub service_date: i64,
    pub line: String,
    pub line_name: Option<String>,
    pub color: Option<String>,
    pub text_color: Option<String>,
    pub mode: TransportMode,
    pub headsign: String,
    pub train_number: Option<String>,
    pub delay_secs: Option<i64>,
    pub cancelled: bool,
    pub realtime: bool,
    pub stops: Vec<TripStop>,
    pub vehicle: Option<VehicleState>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct LiveTrain {
    pub network: RailNetwork,
    pub trip_id: String,
    pub train_number: Option<String>,
    pub line: String,
    pub color: Option<String>,
    pub text_color: Option<String>,
    pub lat: f64,
    pub lon: f64,
    pub bearing: Option<f32>,
    /// INCOMING_AT, STOPPED_AT o IN_TRANSIT_TO.
    pub status: Option<String>,
    pub stop_id: Option<String>,
    pub stop_name: Option<String>,
    pub origin: Option<String>,
    pub destination: Option<String>,
    pub delay_secs: Option<i64>,
    pub platform: Option<String>,
    pub updated: Option<i64>,
    /// Hay horarios descargados para este tren (se puede abrir el detalle).
    pub has_schedule: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ServiceAlert {
    pub id: String,
    pub network: RailNetwork,
    pub header: Option<String>,
    pub description: Option<String>,
    pub start: Option<i64>,
    pub end: Option<i64>,
    pub stop_ids: Vec<String>,
    pub route_ids: Vec<String>,
    pub trip_ids: Vec<String>,
}
