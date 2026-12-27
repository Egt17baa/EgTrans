//! Lectura de GTFS-Realtime en su variante JSON (la que publica Renfe).

use std::collections::HashMap;

use serde::{Deserialize, Deserializer};

use crate::error::Result;

/// Topes de elementos por lista: un feed real queda muy por debajo, y uno
/// malicioso no puede llenar la memoria con millones de objetos vacíos.
pub(crate) const MAX_ENTITIES: usize = 50_000;
pub(crate) const MAX_ITEMS: usize = 1_000;
/// Elementos que se guardan en todo un mensaje, sumando todas las listas.
pub(crate) const MAX_TOTAL_ITEMS: usize = 200_000;

std::thread_local! {
    /// Elementos que aún se pueden guardar del mensaje que se está leyendo.
    static BUDGET: std::cell::Cell<usize> = const { std::cell::Cell::new(MAX_TOTAL_ITEMS) };
}

/// Lee una lista quedándose con los `N` primeros elementos, sin pasarse del
/// presupuesto de todo el mensaje, y saltando el resto sin guardarlo.
fn de_capped<'de, D, T, const N: usize>(d: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Capped<T, const N: usize>(std::marker::PhantomData<T>);
    impl<'de, T: Deserialize<'de>, const N: usize> serde::de::Visitor<'de> for Capped<T, N> {
        type Value = Vec<T>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("una lista")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Vec<T>, A::Error> {
            let mut out = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(N).min(1024));
            while out.len() < N && BUDGET.get() > 0 {
                match seq.next_element()? {
                    Some(v) => {
                        // Las listas de dentro ya han podido gastar el presupuesto.
                        BUDGET.set(BUDGET.get().saturating_sub(1));
                        out.push(v);
                    }
                    None => return Ok(out),
                }
            }
            while seq.next_element::<serde::de::IgnoredAny>()?.is_some() {}
            Ok(out)
        }
        fn visit_unit<E>(self) -> Result<Vec<T>, E> {
            Ok(Vec::new())
        }
    }
    d.deserialize_any(Capped::<T, N>(std::marker::PhantomData))
}

/// Acepta números que llegan como cadenas ("1796931987") o como números.
fn de_opt_i64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<i64>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum V {
        N(i64),
        F(f64),
        S(String),
    }
    Ok(match Option::<V>::deserialize(d)? {
        Some(V::N(n)) => Some(n),
        Some(V::F(f)) => Some(f as i64),
        Some(V::S(s)) => s.trim().parse().ok(),
        None => None,
    })
}

#[derive(Debug, Deserialize, Default)]
pub struct FeedMessage {
    #[serde(default)]
    pub header: Header,
    #[serde(default, deserialize_with = "de_capped::<_, _, MAX_ENTITIES>")]
    pub entity: Vec<Entity>,
}

#[derive(Debug, Deserialize, Default)]
pub struct Header {
    #[serde(default, deserialize_with = "de_opt_i64")]
    pub timestamp: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entity {
    pub id: String,
    pub trip_update: Option<TripUpdate>,
    pub vehicle: Option<VehiclePosition>,
    pub alert: Option<Alert>,
}

#[derive(Debug, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TripDescriptor {
    pub trip_id: Option<String>,
    pub route_id: Option<String>,
    pub schedule_relationship: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TripUpdate {
    #[serde(default)]
    pub trip: TripDescriptor,
    #[serde(default, deserialize_with = "de_capped::<_, _, MAX_ITEMS>")]
    pub stop_time_update: Vec<StopTimeUpdate>,
    #[serde(default, deserialize_with = "de_opt_i64")]
    pub delay: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StopTimeUpdate {
    pub stop_id: Option<String>,
    pub arrival: Option<StopTimeEvent>,
    pub departure: Option<StopTimeEvent>,
    pub schedule_relationship: Option<String>,
}

#[derive(Debug, Deserialize, Clone, Copy)]
pub struct StopTimeEvent {
    #[serde(default, deserialize_with = "de_opt_i64")]
    pub delay: Option<i64>,
    #[serde(default, deserialize_with = "de_opt_i64")]
    pub time: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VehiclePosition {
    pub trip: Option<TripDescriptor>,
    pub position: Option<Position>,
    pub current_status: Option<String>,
    #[serde(default, deserialize_with = "de_opt_i64")]
    pub timestamp: Option<i64>,
    pub stop_id: Option<String>,
    pub vehicle: Option<VehicleDescriptor>,
}

#[derive(Debug, Deserialize, Clone, Copy)]
pub struct Position {
    pub latitude: f64,
    pub longitude: f64,
    pub bearing: Option<f32>,
    pub speed: Option<f32>,
}

#[derive(Debug, Deserialize)]
pub struct VehicleDescriptor {
    pub id: Option<String>,
    pub label: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    #[serde(default, deserialize_with = "de_capped::<_, _, MAX_ITEMS>")]
    pub active_period: Vec<TimeRange>,
    #[serde(default, deserialize_with = "de_capped::<_, _, MAX_ITEMS>")]
    pub informed_entity: Vec<EntitySelector>,
    pub header_text: Option<Translated>,
    pub description_text: Option<Translated>,
    pub effect: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct TimeRange {
    #[serde(default, deserialize_with = "de_opt_i64")]
    pub start: Option<i64>,
    #[serde(default, deserialize_with = "de_opt_i64")]
    pub end: Option<i64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntitySelector {
    pub stop_id: Option<String>,
    pub route_id: Option<String>,
    pub trip: Option<TripDescriptor>,
}

#[derive(Debug, Deserialize)]
pub struct Translated {
    #[serde(default, deserialize_with = "de_capped::<_, _, MAX_ITEMS>")]
    pub translation: Vec<Translation>,
}

#[derive(Debug, Deserialize)]
pub struct Translation {
    pub text: String,
    pub language: Option<String>,
}

impl Translated {
    pub fn best(&self) -> Option<String> {
        self.translation
            .iter()
            .find(|t| {
                t.language
                    .as_deref()
                    .is_none_or(|l| l.eq_ignore_ascii_case("es"))
            })
            .or_else(|| self.translation.first())
            .map(|t| t.text.trim().to_string())
    }
}

// ---- Instantánea procesada ----

#[derive(Debug, Clone, Default)]
pub struct TripRt {
    pub delay: Option<i64>,
    pub cancelled: bool,
    /// stop_id → (retraso en s, hora estimada epoch)
    pub stops: HashMap<String, (Option<i64>, Option<i64>)>,
}

impl TripRt {
    /// Retraso aplicable a una parada: el específico si existe, si no el del viaje.
    pub fn delay_at(&self, stop_id: &str) -> Option<i64> {
        self.stops.get(stop_id).and_then(|(d, _)| *d).or(self.delay)
    }
}

#[derive(Debug, Clone)]
pub struct VehicleRt {
    pub trip_id: String,
    pub vehicle_id: Option<String>,
    pub label: Option<String>,
    pub lat: f64,
    pub lon: f64,
    pub bearing: Option<f32>,
    pub status: Option<String>,
    pub stop_id: Option<String>,
    pub timestamp: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct AlertRt {
    pub id: String,
    pub header: Option<String>,
    pub description: Option<String>,
    pub start: Option<i64>,
    pub end: Option<i64>,
    pub stop_ids: Vec<String>,
    pub route_ids: Vec<String>,
    pub trip_ids: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct RtSnapshot {
    pub fetched_at: i64,
    pub feed_timestamp: Option<i64>,
    pub trips: HashMap<String, TripRt>,
    pub vehicles: Vec<VehicleRt>,
    /// Hora en que se leyeron las posiciones (`None`: la fuente no las dio).
    pub positions_at: Option<i64>,
    pub alerts: Vec<AlertRt>,
}

impl RtSnapshot {
    pub fn merge(&mut self, msg: FeedMessage) {
        if self.feed_timestamp.is_none() {
            self.feed_timestamp = msg.header.timestamp;
        }
        for e in msg.entity {
            if let Some(tu) = e.trip_update {
                let Some(tid) = tu.trip.trip_id.clone() else {
                    continue;
                };
                let entry = self.trips.entry(tid).or_default();
                entry.cancelled |= tu.trip.schedule_relationship.as_deref() == Some("CANCELED");
                let mut delay = tu.delay;
                for stu in tu.stop_time_update {
                    let ev = stu.departure.or(stu.arrival);
                    let d = ev.and_then(|e| e.delay);
                    if delay.is_none() {
                        delay = d;
                    }
                    if let Some(sid) = stu.stop_id {
                        entry
                            .stops
                            .insert(sid.trim().to_string(), (d, ev.and_then(|e| e.time)));
                    }
                }
                entry.delay = delay.or(entry.delay);
            }
            if let Some(v) = e.vehicle {
                let (Some(trip), Some(pos)) = (v.trip.and_then(|t| t.trip_id), v.position) else {
                    continue;
                };
                let (vid, label) = v.vehicle.map(|d| (d.id, d.label)).unwrap_or((None, None));
                self.vehicles.push(VehicleRt {
                    trip_id: trip,
                    vehicle_id: vid,
                    label,
                    lat: pos.latitude,
                    lon: pos.longitude,
                    bearing: pos.bearing,
                    status: v.current_status,
                    stop_id: v.stop_id.map(|s| s.trim().to_string()),
                    timestamp: v.timestamp,
                });
            }
            if let Some(a) = e.alert {
                let period = a.active_period.first();
                self.alerts.push(AlertRt {
                    id: e.id,
                    header: a.header_text.as_ref().and_then(Translated::best),
                    description: a.description_text.as_ref().and_then(Translated::best),
                    start: period.and_then(|p| p.start),
                    end: period.and_then(|p| p.end),
                    stop_ids: a
                        .informed_entity
                        .iter()
                        .filter_map(|s| s.stop_id.clone())
                        .collect(),
                    route_ids: a
                        .informed_entity
                        .iter()
                        .filter_map(|s| s.route_id.clone())
                        .collect(),
                    trip_ids: a
                        .informed_entity
                        .iter()
                        .filter_map(|s| s.trip.as_ref().and_then(|t| t.trip_id.clone()))
                        .collect(),
                });
            }
        }
    }
}

pub fn parse(json: &str) -> Result<FeedMessage> {
    BUDGET.set(MAX_TOTAL_ITEMS);
    Ok(serde_json::from_str(json)?)
}

/// Andén anunciado en la etiqueta del vehículo de Renfe: "C5-23737-PLATF.(5)".
pub fn platform_from_label(label: &str) -> Option<String> {
    let start = label.find("PLATF.(")? + "PLATF.(".len();
    let rest = &label[start..];
    let end = rest.find(')')?;
    let p = rest[..end].trim();
    (!p.is_empty()).then(|| p.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_message_has_an_element_budget() {
        let stus = vec![r#"{}"#; MAX_ITEMS].join(",");
        let one = format!(r#"{{"id":"","tripUpdate":{{"stopTimeUpdate":[{stus}]}}}}"#);
        let n = MAX_TOTAL_ITEMS / MAX_ITEMS + 50;
        let json = format!(r#"{{"entity":[{}]}}"#, vec![one; n].join(","));
        let msg = parse(&json).unwrap();
        let total: usize = msg
            .entity
            .iter()
            .map(|e| {
                e.trip_update
                    .as_ref()
                    .map_or(0, |t| t.stop_time_update.len())
            })
            .sum();
        assert!(total <= MAX_TOTAL_ITEMS, "{total} elementos");
        // Un mensaje nuevo empieza con el presupuesto entero.
        let again =
            parse(r#"{"entity":[{"id":"a","tripUpdate":{"stopTimeUpdate":[{}]}}]}"#).unwrap();
        assert_eq!(
            again.entity[0]
                .trip_update
                .as_ref()
                .unwrap()
                .stop_time_update
                .len(),
            1
        );
    }

    #[test]
    fn long_lists_are_capped() {
        let stu = r#"{"stopId":"1"}"#;
        let stus = vec![stu; MAX_ITEMS + 50].join(",");
        let sel = vec![r#"{"stopId":"1"}"#; MAX_ITEMS + 50].join(",");
        let tu = format!(
            r#"{{"id":"T","tripUpdate":{{"trip":{{"tripId":"T"}},"stopTimeUpdate":[{stus}]}},
               "alert":{{"informedEntity":[{sel}]}}}}"#
        );
        let empty = r#"{"id":"x"}"#;
        let mut entities = vec![tu];
        entities.extend(std::iter::repeat_n(empty.to_string(), MAX_ENTITIES + 10));
        let json = format!(r#"{{"entity":[{}]}}"#, entities.join(","));
        let msg = parse(&json).unwrap();
        assert_eq!(msg.entity.len(), MAX_ENTITIES);
        let first = &msg.entity[0];
        assert_eq!(
            first.trip_update.as_ref().unwrap().stop_time_update.len(),
            MAX_ITEMS
        );
        assert_eq!(
            first.alert.as_ref().unwrap().informed_entity.len(),
            MAX_ITEMS
        );
    }

    const TU: &str = r#"{"header":{"gtfsRealtimeVersion":"2.0","timestamp":"1796931663"},
      "entity":[{"id":"TU1","tripUpdate":{"trip":{"tripId":"T1","scheduleRelationship":"SCHEDULED"},
        "stopTimeUpdate":[{"arrival":{"delay":120,"time":"1796931987"},"stopId":"50701"}],"delay":120}},
        {"id":"TU2","tripUpdate":{"trip":{"tripId":"T2","scheduleRelationship":"CANCELED"}}}]}"#;
    const VP: &str = r#"{"header":{"timestamp":"1796931663"},"entity":[{"id":"VP","vehicle":{
        "trip":{"tripId":"T1"},"position":{"latitude":37.35,"longitude":-6.2},
        "currentStatus":"INCOMING_AT","timestamp":"1796931657","stopId":"43005",
        "vehicle":{"id":"23737","label":"C5-23737-PLATF.(5)"}}}]}"#;
    const AL: &str = r#"{"header":{},"entity":[{"id":"AVISO_1","alert":{"activePeriod":[{"start":"10"}],
        "informedEntity":[{"stopId":"35603"}],"descriptionText":{"translation":[{"text":" Ascensor averiado ","language":"es"}]}}}]}"#;

    #[test]
    fn parses_renfe_json() {
        let mut snap = RtSnapshot::default();
        snap.merge(parse(TU).unwrap());
        snap.merge(parse(VP).unwrap());
        snap.merge(parse(AL).unwrap());
        assert_eq!(snap.feed_timestamp, Some(1_796_931_663));
        let t1 = &snap.trips["T1"];
        assert_eq!(t1.delay, Some(120));
        assert_eq!(t1.stops["50701"], (Some(120), Some(1_796_931_987)));
        assert_eq!(t1.delay_at("otra"), Some(120));
        assert!(snap.trips["T2"].cancelled);
        assert_eq!(snap.vehicles.len(), 1);
        assert_eq!(snap.vehicles[0].stop_id.as_deref(), Some("43005"));
        assert_eq!(
            snap.alerts[0].description.as_deref(),
            Some("Ascensor averiado")
        );
        assert_eq!(snap.alerts[0].start, Some(10));
    }

    #[test]
    fn platform_label() {
        assert_eq!(platform_from_label("C5-23737-PLATF.(5)"), Some("5".into()));
        assert_eq!(platform_from_label("13908"), None);
    }
}
