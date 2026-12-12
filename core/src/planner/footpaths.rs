//! Transbordos a pie: dentro de una estación y entre estaciones cercanas.

use super::StopNode;
use crate::lines::bbox;
use crate::queries::haversine_m;

/// Transbordo entre andenes de una misma estación.
pub(crate) const SAME_STATION_S: u32 = 180;
/// Transbordo dentro de una estación si alguno de los andenes es de Cercanías.
pub(crate) const SAME_STATION_CERCANIAS_S: u32 = 300;
/// Distancia máxima en línea recta para ir andando de una estación a otra.
pub(crate) const MAX_WALK_M: f64 = 300.0;

/// Tramo a pie hacia la parada `to` (índice en la lista de paradas).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Footpath {
    pub to: usize,
    pub seconds: u32,
    pub meters: u32,
}

/// Segundos para andar `meters` en línea recta: rodeo del 30 %, 1,2 m/s y 2 min para
/// salir y entrar en las estaciones, redondeado hacia arriba al minuto.
pub(crate) fn walk_seconds(meters: f64) -> u32 {
    let raw = meters.max(0.0) * 1.3 / 1.2 + 120.0;
    // Como mucho unos 450 s: cabe de sobra en u32.
    ((raw / 60.0).ceil() * 60.0) as u32
}

fn same_station(a: &StopNode, b: &StopNode) -> bool {
    a.feed == b.feed
        && match (&a.parent, &b.parent) {
            (Some(pa), Some(pb)) => pa == pb,
            (Some(pa), None) => *pa == b.stop_id,
            (None, Some(pb)) => *pb == a.stop_id,
            (None, None) => false,
        }
}

/// Tramos a pie desde cada parada (índices de `stops`), en los dos sentidos.
pub(crate) fn footpaths(stops: &[StopNode]) -> Vec<Vec<Footpath>> {
    let mut out = vec![Vec::new(); stops.len()];
    let mut link = |i: usize, j: usize, seconds: u32, m: f64| {
        // Como mucho unos cientos de metros (o NaN, que da 0): cabe en u32.
        let meters = if m.is_finite() { m.round() as u32 } else { 0 };
        out[i].push(Footpath {
            to: j,
            seconds,
            meters,
        });
        out[j].push(Footpath {
            to: i,
            seconds,
            meters,
        });
    };
    // Andenes de una misma estación: por su estación, con o sin coordenadas.
    let mut by_station: std::collections::HashMap<(&str, &str), Vec<usize>> =
        std::collections::HashMap::new();
    for (i, s) in stops.iter().enumerate() {
        let key = s.parent.as_deref().unwrap_or(&s.stop_id);
        by_station.entry((&s.feed, key)).or_default().push(i);
    }
    let mut groups: Vec<Vec<usize>> = by_station.into_values().collect();
    groups.sort_unstable();
    for group in &groups {
        for (k, &i) in group.iter().enumerate() {
            for &j in &group[k + 1..] {
                let (a, b) = (&stops[i], &stops[j]);
                if !same_station(a, b) {
                    continue;
                }
                let seconds = if a.feed == "renfe-cercanias" {
                    SAME_STATION_CERCANIAS_S
                } else {
                    SAME_STATION_S
                };
                link(i, j, seconds, haversine_m(a.lat, a.lon, b.lat, b.lon));
            }
        }
    }
    // Estaciones cercanas: a pie, solo las que tienen coordenadas.
    let mut order: Vec<usize> = (0..stops.len())
        .filter(|&i| stops[i].lat.is_finite() && stops[i].lon.is_finite())
        .collect();
    order.sort_by(|&a, &b| stops[a].lat.total_cmp(&stops[b].lat));
    for (k, &i) in order.iter().enumerate() {
        let a = &stops[i];
        let (dlat, dlon) = bbox(a.lat, MAX_WALK_M);
        for &j in &order[k + 1..] {
            let b = &stops[j];
            if b.lat - a.lat > dlat {
                break;
            }
            if same_station(a, b) || (b.lon - a.lon).abs() > dlon {
                continue;
            }
            let m = haversine_m(a.lat, a.lon, b.lat, b.lon);
            if m <= MAX_WALK_M {
                link(i, j, walk_seconds(m), m);
            }
        }
    }
    for list in &mut out {
        list.sort_by_key(|f| f.to);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(feed: &str, id: &str, parent: Option<&str>, lat: f64, lon: f64) -> StopNode {
        StopNode {
            feed: feed.into(),
            stop_id: id.into(),
            parent: parent.map(Into::into),
            lat,
            lon,
        }
    }

    #[test]
    fn walk_seconds_rounds_up_to_the_minute() {
        assert_eq!(walk_seconds(0.0), 120);
        assert_eq!(walk_seconds(100.0), 240);
        assert_eq!(walk_seconds(300.0), 480);
    }

    #[test]
    fn platforms_of_the_same_station_use_fixed_time() {
        let stops = vec![
            node("crtm-metro", "4_1", Some("par_4_1"), 40.4169, -3.7035),
            node("crtm-metro", "4_1b", Some("par_4_1"), 40.4170, -3.7036),
            node("renfe-cercanias", "C1", Some("E"), 40.40, -3.70),
            node("renfe-cercanias", "C2", Some("E"), 40.40, -3.70),
        ];
        let f = footpaths(&stops);
        assert_eq!(f[0].len(), 1);
        assert_eq!((f[0][0].to, f[0][0].seconds), (1, SAME_STATION_S));
        assert!(f[0][0].meters > 0);
        assert_eq!((f[1][0].to, f[1][0].seconds), (0, SAME_STATION_S));
        assert_eq!((f[2][0].to, f[2][0].seconds), (3, SAME_STATION_CERCANIAS_S));
    }

    #[test]
    fn nearby_stations_of_other_networks_are_linked_by_walking() {
        // Sol de Metro y de Cercanías, a unos 54 m.
        let stops = vec![
            node("crtm-metro", "4_1", Some("par_4_1"), 40.4169, -3.7035),
            node("renfe-cercanias", "18000", None, 40.4166, -3.7030),
        ];
        let f = footpaths(&stops);
        assert_eq!(f[0].len(), 1);
        assert_eq!(f[0][0].to, 1);
        assert_eq!(f[0][0].seconds, walk_seconds(f64::from(f[0][0].meters)));
        assert!((40..70).contains(&f[0][0].meters), "{:?}", f[0][0]);
        assert_eq!(f[1][0].to, 0);
    }

    #[test]
    fn stations_further_than_300_m_are_not_linked() {
        // Unos 330 m en latitud.
        let stops = vec![
            node("crtm-metro", "a", None, 40.4000, -3.70),
            node("renfe-cercanias", "b", None, 40.4030, -3.70),
        ];
        assert!(footpaths(&stops).iter().all(Vec::is_empty));
    }

    #[test]
    fn platforms_without_coordinates_are_linked_whatever_the_order() {
        let a = node("crtm-metro", "a", Some("P"), f64::NAN, f64::NAN);
        let b = node("crtm-metro", "b", Some("P"), 40.0, -3.0);
        let c = node("crtm-metro", "c", Some("P"), f64::NAN, f64::NAN);
        // Una parada lejana corta el recorrido por latitud antes de llegar a las de NaN.
        let far = node("crtm-metro", "far", None, 41.0, -3.0);
        for stops in [
            vec![a.clone(), b.clone(), c.clone(), far.clone()],
            vec![c.clone(), far.clone(), b.clone(), a.clone()],
            vec![far, b, a, c],
        ] {
            let f = footpaths(&stops);
            for (i, list) in f
                .iter()
                .enumerate()
                .filter(|(i, _)| stops[*i].stop_id != "far")
            {
                assert_eq!(list.len(), 2, "parada {i} de {stops:?}: {list:?}");
                assert!(list.iter().all(|p| p.seconds == SAME_STATION_S));
            }
        }
    }
}
