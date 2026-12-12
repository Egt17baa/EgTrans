//! RAPTOR por rondas (Delling, Pajor y Werneck, 2012) sobre los viajes de un intervalo.
//!
//! La búsqueda siempre va «hacia delante». Para «llegar a las…» se invierte el horario:
//! las paradas de cada viaje van al revés y las horas cambian de signo. Así, la llegada
//! más temprana en el horario invertido es la salida más tardía en el real.

use std::collections::{BTreeMap, HashMap};

use super::footpaths::Footpath;

/// Como mucho 5 trenes por trayecto (4 transbordos).
pub(crate) const MAX_RIDES: usize = 5;
const INF: i64 = i64::MAX;

/// Un viaje de un patrón, con sus horas en cada posición (ya invertidas si toca).
#[derive(Debug)]
pub(crate) struct PatternTrip {
    /// Índice del viaje en la lista original.
    pub run: usize,
    pub arr: Vec<i64>,
    pub dep: Vec<i64>,
}

/// Viajes con la misma secuencia de paradas que no se adelantan entre sí, por orden.
#[derive(Debug)]
pub(crate) struct Pattern {
    pub stops: Vec<usize>,
    pub trips: Vec<PatternTrip>,
}

/// Red preparada para buscar.
#[derive(Debug)]
pub(crate) struct Network {
    pub patterns: Vec<Pattern>,
    /// `(patrón, posición)` de cada parada.
    at_stop: Vec<Vec<(usize, usize)>>,
    foot: Vec<Vec<Footpath>>,
    /// Segundos para cambiar de tren sin salir de la parada.
    change: Vec<i64>,
}

/// Tramo de un trayecto en el espacio de la red (invertido si toca).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum RawLeg {
    Ride {
        pattern: usize,
        trip: usize,
        board: usize,
        alight: usize,
    },
    Walk {
        from: usize,
        to: usize,
        seconds: u32,
        meters: u32,
    },
}

impl Network {
    /// `runs`: paradas de cada viaje como `(índice de parada, llegada, salida)`, en orden.
    /// `change`: segundos para cambiar de tren en cada parada.
    pub fn build(
        runs: &[Vec<(usize, i64, i64)>],
        foot: Vec<Vec<Footpath>>,
        change: Vec<i64>,
        reverse: bool,
    ) -> Self {
        let n_stops = foot.len();
        let mut trips: Vec<(Vec<usize>, PatternTrip)> = runs
            .iter()
            .enumerate()
            .filter(|(_, r)| r.len() >= 2)
            .map(|(i, r)| {
                let seq: Vec<(usize, i64, i64)> = if reverse {
                    r.iter().rev().map(|&(s, a, d)| (s, -d, -a)).collect()
                } else {
                    r.clone()
                };
                let stops = seq.iter().map(|s| s.0).collect();
                let arr = seq.iter().map(|s| s.1).collect();
                let dep = seq.iter().map(|s| s.2).collect();
                (stops, PatternTrip { run: i, arr, dep })
            })
            .collect();
        trips.sort_by_key(|(_, t)| (t.dep[0], t.run));

        let mut patterns: Vec<Pattern> = Vec::new();
        let mut by_stops: HashMap<Vec<usize>, Vec<usize>> = HashMap::new();
        for (stops, trip) in trips {
            let candidates = by_stops.entry(stops.clone()).or_default();
            // Un viaje entra en un patrón si no adelanta al último que tiene.
            let fits = candidates.iter().copied().find(|&p| {
                let last = patterns[p].trips.last().expect("patrón con viajes");
                (0..stops.len()).all(|i| last.arr[i] <= trip.arr[i] && last.dep[i] <= trip.dep[i])
            });
            match fits {
                Some(p) => patterns[p].trips.push(trip),
                None => {
                    candidates.push(patterns.len());
                    patterns.push(Pattern {
                        stops,
                        trips: vec![trip],
                    });
                }
            }
        }
        let mut at_stop = vec![Vec::new(); n_stops];
        for (p, pat) in patterns.iter().enumerate() {
            for (pos, &s) in pat.stops.iter().enumerate() {
                at_stop[s].push((p, pos));
            }
        }
        Self {
            patterns,
            at_stop,
            foot,
            change,
        }
    }

    /// Salida y llegada de un trayecto.
    pub fn times(&self, legs: &[RawLeg]) -> (i64, i64) {
        let mut dep = None;
        let mut walk_before = 0i64;
        let mut arr = 0i64;
        for leg in legs {
            match leg {
                RawLeg::Ride {
                    pattern,
                    trip,
                    board,
                    alight,
                } => {
                    let t = &self.patterns[*pattern].trips[*trip];
                    dep.get_or_insert(t.dep[*board] - walk_before);
                    arr = t.arr[*alight];
                }
                RawLeg::Walk { seconds, .. } => {
                    if dep.is_none() {
                        walk_before = i64::from(*seconds);
                    } else {
                        arr += i64::from(*seconds);
                    }
                }
            }
        }
        (dep.unwrap_or(arr), arr)
    }

    /// Cambia cada tren por el último que sigue permitiendo coger el siguiente, para
    /// salir lo más tarde posible con la misma llegada.
    pub fn tighten(&self, legs: &mut [RawLeg]) {
        let mut deadline: Option<i64> = None;
        // Tiempo para cambiar si el siguiente tren se coge en la misma parada.
        let mut change = 0;
        for leg in legs.iter_mut().rev() {
            match leg {
                RawLeg::Walk { seconds, .. } => {
                    deadline = deadline.map(|d| d - i64::from(*seconds));
                    change = 0;
                }
                RawLeg::Ride {
                    pattern,
                    trip,
                    board,
                    alight,
                } => {
                    let pat = &self.patterns[*pattern];
                    if let Some(d) = deadline {
                        let d = d - change;
                        let next = pat.trips.partition_point(|t| t.arr[*alight] <= d);
                        if next > *trip + 1 {
                            *trip = next - 1;
                        }
                    }
                    deadline = Some(pat.trips[*trip].dep[*board]);
                    change = self.change[pat.stops[*board]];
                }
            }
        }
    }

    /// Trayectos de Pareto (llegada y nº de trenes) desde `origins` a la hora `t0`.
    /// No hay dos tramos a pie seguidos ni trayectos solo a pie.
    pub fn search(&self, origins: &[usize], targets: &[usize], t0: i64) -> Vec<Vec<RawLeg>> {
        let n = self.at_stop.len();
        let mut is_target = vec![false; n];
        for &d in targets {
            is_target[d] = true;
        }
        let rounds = MAX_RIDES + 1;
        // Llegada con k trenes como mucho, y llegadas nuevas de la ronda (en tren o a pie).
        let mut arr = vec![vec![INF; n]; rounds];
        // Hora a la que se puede coger un tren en cada parada (con el cambio incluido).
        let mut ready = vec![vec![INF; n]; rounds];
        let mut ride_t = vec![vec![INF; n]; rounds];
        let mut ride_p: Vec<Vec<Option<RawLeg>>> = vec![vec![None; n]; rounds];
        let mut walk_t = vec![vec![INF; n]; rounds];
        let mut walk_p: Vec<Vec<Option<RawLeg>>> = vec![vec![None; n]; rounds];
        // Mejor llegada en tren a cada parada (para podar llegadas en tren) y hora más
        // temprana a la que se puede subir en ella (para podar llegadas a pie): una llegada
        // a pie algo más tardía puede dejar subir antes que un tren que exige tiempo de cambio.
        let mut best = vec![INF; n];
        let mut best_ready = vec![INF; n];
        let mut target_best = INF;
        let mut marked = vec![false; n];
        let mut marked_list: Vec<usize> = Vec::new();

        for &o in origins {
            ride_t[0][o] = t0;
            arr[0][o] = t0;
            ready[0][o] = t0;
            best[o] = t0;
            best_ready[o] = t0;
            if !marked[o] {
                marked[o] = true;
                marked_list.push(o);
            }
        }
        for &o in origins {
            for fp in &self.foot[o] {
                let t = t0 + i64::from(fp.seconds);
                if is_target[fp.to] || t >= best_ready[fp.to] {
                    continue;
                }
                walk_t[0][fp.to] = t;
                walk_p[0][fp.to] = Some(RawLeg::Walk {
                    from: o,
                    to: fp.to,
                    seconds: fp.seconds,
                    meters: fp.meters,
                });
                arr[0][fp.to] = t;
                ready[0][fp.to] = ready[0][fp.to].min(t);
                best_ready[fp.to] = t;
                if !marked[fp.to] {
                    marked[fp.to] = true;
                    marked_list.push(fp.to);
                }
            }
        }

        for k in 1..rounds {
            arr[k] = arr[k - 1].clone();
            ready[k] = ready[k - 1].clone();
            let mut queue: BTreeMap<usize, usize> = BTreeMap::new();
            for &s in &marked_list {
                marked[s] = false;
                for &(p, pos) in &self.at_stop[s] {
                    queue
                        .entry(p)
                        .and_modify(|q| *q = (*q).min(pos))
                        .or_insert(pos);
                }
            }
            marked_list.clear();

            for (&p, &start) in &queue {
                let pat = &self.patterns[p];
                let mut current: Option<(usize, usize)> = None;
                for pos in start..pat.stops.len() {
                    let s = pat.stops[pos];
                    if let Some((ti, board)) = current {
                        let a = pat.trips[ti].arr[pos];
                        if a < best[s].min(target_best) {
                            ride_t[k][s] = a;
                            ride_p[k][s] = Some(RawLeg::Ride {
                                pattern: p,
                                trip: ti,
                                board,
                                alight: pos,
                            });
                            arr[k][s] = a;
                            ready[k][s] = ready[k][s].min(a + self.change[s]);
                            best[s] = a;
                            best_ready[s] = best_ready[s].min(a + self.change[s]);
                            if is_target[s] {
                                target_best = a;
                            }
                            if !marked[s] {
                                marked[s] = true;
                                marked_list.push(s);
                            }
                        }
                    }
                    let at = ready[k - 1][s];
                    if at == INF || pos + 1 == pat.stops.len() {
                        continue;
                    }
                    if current.is_some_and(|(ti, _)| pat.trips[ti].dep[pos] < at) {
                        continue;
                    }
                    let first = pat.trips.partition_point(|t| t.dep[pos] < at);
                    if first < pat.trips.len() && current.is_none_or(|(ti, _)| first < ti) {
                        current = Some((first, pos));
                    }
                }
            }

            // Tramos a pie solo desde paradas a las que se ha llegado en tren.
            let by_ride: Vec<usize> = marked_list.clone();
            for s in by_ride {
                let base = ride_t[k][s];
                for fp in &self.foot[s] {
                    let t = base + i64::from(fp.seconds);
                    if t >= best_ready[fp.to].min(target_best) {
                        continue;
                    }
                    walk_t[k][fp.to] = t;
                    walk_p[k][fp.to] = Some(RawLeg::Walk {
                        from: s,
                        to: fp.to,
                        seconds: fp.seconds,
                        meters: fp.meters,
                    });
                    arr[k][fp.to] = t;
                    ready[k][fp.to] = ready[k][fp.to].min(t);
                    best_ready[fp.to] = t;
                    if is_target[fp.to] {
                        target_best = t;
                    }
                    if !marked[fp.to] {
                        marked[fp.to] = true;
                        marked_list.push(fp.to);
                    }
                }
            }
            if marked_list.is_empty() {
                break;
            }
        }

        let mut out = Vec::new();
        for k in 1..rounds {
            let mut end: Option<(i64, usize, bool)> = None;
            for &d in targets {
                for (t, walk) in [(ride_t[k][d], false), (walk_t[k][d], true)] {
                    if t < end.map_or(INF, |e| e.0) {
                        end = Some((t, d, walk));
                    }
                }
            }
            if let Some((_, d, walk)) = end {
                out.push(self.path(k, d, walk, &ride_t, &ride_p, &walk_t, &walk_p));
            }
        }
        out
    }

    /// Reconstruye el camino que llega a `stop` en la ronda `k`.
    #[allow(clippy::too_many_arguments)]
    fn path(
        &self,
        mut k: usize,
        mut stop: usize,
        mut walk: bool,
        ride_t: &[Vec<i64>],
        ride_p: &[Vec<Option<RawLeg>>],
        walk_t: &[Vec<i64>],
        walk_p: &[Vec<Option<RawLeg>>],
    ) -> Vec<RawLeg> {
        let mut legs = Vec::new();
        loop {
            if walk {
                let Some(leg @ RawLeg::Walk { from, .. }) = walk_p[k][stop].clone() else {
                    break;
                };
                legs.push(leg);
                stop = from;
                walk = false;
                continue;
            }
            let Some(
                leg @ RawLeg::Ride {
                    pattern,
                    trip,
                    board,
                    ..
                },
            ) = ride_p[k][stop].clone()
            else {
                // Parada de origen.
                break;
            };
            legs.push(leg);
            let pat = &self.patterns[pattern];
            let b = pat.stops[board];
            let ready = pat.trips[trip].dep[board];
            // La etiqueta con la que se subió: la de menos trenes que llega a tiempo
            // (bajando de otro tren hace falta el tiempo de cambio).
            let Some((j, w)) = (0..k).find_map(|j| {
                let change = if ride_p[j][b].is_some() {
                    self.change[b]
                } else {
                    0
                };
                if ride_t[j][b] != INF && ride_t[j][b] + change <= ready {
                    Some((j, false))
                } else if walk_t[j][b] <= ready {
                    Some((j, true))
                } else {
                    None
                }
            }) else {
                break;
            };
            k = j;
            stop = b;
            walk = w;
        }
        legs.reverse();
        legs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(to: usize, seconds: u32) -> Footpath {
        Footpath {
            to,
            seconds,
            meters: 100,
        }
    }

    #[test]
    fn changing_trains_at_the_same_stop_takes_time() {
        // Llega a la parada 1 a las 100; el tren que sale a las 150 no da tiempo
        // (180 s para cambiar), el de las 300 sí.
        let runs = vec![
            vec![(0, 0, 0), (1, 100, 100)],
            vec![(1, 150, 150), (2, 200, 200)],
            vec![(1, 300, 300), (2, 400, 400)],
        ];
        let net = Network::build(&runs, vec![vec![]; 3], vec![180; 3], false);
        let got = net.search(&[0], &[2], 0);
        assert_eq!(net.times(&got[0]), (0, 400));
        // Al ajustar, el primer tren sigue siendo uno que deja 180 s.
        let mut legs = got[0].clone();
        net.tighten(&mut legs);
        assert_eq!(net.times(&legs), (0, 400));
    }

    #[test]
    fn a_later_walk_can_board_earlier_than_a_train_arrival() {
        // A S se llega en tren a las 100 (con 300 s para cambiar, sube a las 400) o en
        // tren a N a las 50 y andando a S a las 170 (sube a las 170). Hay que coger el
        // tren de S de las 200, no el de las 500.
        let runs = vec![
            vec![(0, 0, 0), (1, 100, 100)],
            vec![(0, 0, 0), (2, 50, 50)],
            vec![(1, 200, 200), (3, 300, 300)],
            vec![(1, 500, 500), (3, 600, 600)],
        ];
        let mut foot = vec![vec![]; 4];
        foot[2].push(walk(1, 120));
        let net = Network::build(&runs, foot, vec![300; 4], false);
        let got = net.search(&[0], &[3], 0);
        let best = got.iter().map(|l| net.times(l).1).min();
        assert_eq!(best, Some(300));
    }

    #[test]
    fn overtaking_trips_go_to_different_patterns() {
        // El segundo sale después pero llega antes: no pueden compartir patrón.
        let runs = vec![
            vec![(0, 0, 100), (1, 1000, 1000)],
            vec![(0, 0, 200), (1, 500, 500)],
        ];
        let net = Network::build(&runs, vec![vec![], vec![]], vec![0; 2], false);
        assert_eq!(net.patterns.len(), 2);
        let got = net.search(&[0], &[1], 0);
        assert_eq!(got.len(), 1);
        assert_eq!(net.times(&got[0]), (200, 500));
    }

    #[test]
    fn reverse_search_finds_latest_departure() {
        let runs = vec![
            vec![(0, 100, 100), (1, 200, 200)],
            vec![(0, 300, 300), (1, 400, 400)],
            vec![(0, 500, 500), (1, 600, 600)],
        ];
        let net = Network::build(&runs, vec![vec![], vec![]], vec![0; 2], true);
        // Llegar a la parada 1 a las 450 como tarde: salir de la 0 a las 300.
        let got = net.search(&[1], &[0], -450);
        assert_eq!(net.times(&got[0]), (-400, -300));
    }

    #[test]
    fn never_two_walks_in_a_row() {
        // 0 →(tren) 1 →(pie) 2 →(pie) 3 no vale; sí 0 → 1 → (pie) 2.
        let runs = vec![vec![(0, 0, 0), (1, 100, 100)]];
        let foot = vec![
            vec![],
            vec![walk(2, 60)],
            vec![walk(1, 60), walk(3, 60)],
            vec![walk(2, 60)],
        ];
        let net = Network::build(&runs, foot, vec![0; 4], false);
        assert!(net.search(&[0], &[3], 0).is_empty());
        let got = net.search(&[0], &[2], 0);
        assert_eq!(got[0].len(), 2);
        assert_eq!(net.times(&got[0]), (0, 160));
    }

    #[test]
    fn tighten_takes_the_latest_first_train() {
        // Dos trenes 0→1 (salen 0 y 50) y un único tren 1→2 a las 200.
        let runs = vec![
            vec![(0, 0, 0), (1, 100, 100)],
            vec![(0, 50, 50), (1, 150, 150)],
            vec![(1, 200, 200), (2, 300, 300)],
        ];
        let net = Network::build(&runs, vec![vec![]; 3], vec![0; 3], false);
        let mut legs = net.search(&[0], &[2], 0).remove(0);
        assert_eq!(net.times(&legs), (0, 300));
        net.tighten(&mut legs);
        assert_eq!(net.times(&legs), (50, 300));
    }
}
