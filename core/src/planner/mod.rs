//! Planificador de trayectos en Cercanías y metro, combinando redes.
//!
//! Todo se calcula en el dispositivo con los horarios descargados.

pub(crate) mod footpaths;
mod places;
mod raptor;
pub(crate) mod timetable;

use std::collections::{BTreeSet, HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension, params};

use crate::catalog::{TransportMode, mode_for};
use crate::error::{CoreError, Result};
use crate::queries::{feed_mode, haversine_m, natural_key};
use crate::timeutil::{add_days, date_to_int, local_date, zoned};
use raptor::{Network, RawLeg};
use timetable::TripRun;

pub use places::{resolve, search_places, search_places_in};

/// Ventana de salidas que se buscan (en «llegar a las…», de llegadas).
const WINDOW_S: i64 = 2 * 3600;
/// Duración máxima de un trayecto: horario que se carga más allá de la ventana.
const MAX_TRAVEL_S: i64 = 3 * 3600;
/// Las paradas de Cercanías más lejos del origen y del destino no se usan.
const CERCANIAS_RADIUS_M: f64 = 60_000.0;
/// Tope de búsquedas para reunir las alternativas.
const MAX_SEARCHES: usize = 30;
/// Como mucho estos resultados.
const MAX_RESULTS: u32 = 5;
/// Hora más lejana que se acepta (1/1/2100): evita desbordar al sumar ventanas.
const LATEST_TIME: i64 = 4_102_444_800;
/// Antes de esta hora siguen los trenes del día de servicio anterior.
const SERVICE_DAY_ENDS_H: i8 = 4;

/// Qué redes usa el planificador.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum PlanNetwork {
    /// Cercanías y metros.
    All,
    /// Cualquier núcleo de Cercanías.
    Cercanias,
    /// Cualquier metro, metro ligero o tranvía de las redes de metro.
    Metro,
    /// Cualquier red de autobuses urbanos o interurbanos.
    Bus,
}

impl PlanNetwork {
    fn includes(self, mode: TransportMode) -> bool {
        let cercanias = mode == TransportMode::Cercanias;
        let metro = matches!(mode, TransportMode::Metro | TransportMode::MetroLigero);
        let bus = matches!(
            mode,
            TransportMode::BusUrbano | TransportMode::BusInterurbano
        );
        match self {
            Self::All => cercanias || metro,
            Self::Cercanias => cercanias,
            Self::Metro => metro,
            Self::Bus => bus,
        }
    }

    /// Lo que le falta a un lugar: «estación de metro», «parada de autobús».
    fn label(self) -> &'static str {
        match self {
            Self::All => "estación de Cercanías ni metro",
            Self::Cercanias => "estación de Cercanías",
            Self::Metro => "estación de metro",
            Self::Bus => "parada de autobús",
        }
    }
}

/// Identificadores de las redes que usa el planificador con `network` (para la app).
#[uniffi::export]
pub fn planner_feed_ids(network: PlanNetwork) -> Vec<String> {
    planner_feeds(network)
        .into_iter()
        .map(String::from)
        .collect()
}

/// Todas las redes que puede usar el planificador, con cualquier selector: los
/// lugares se agrupan con ellas para que sean los mismos con cualquiera.
pub(crate) fn every_planner_feed() -> Vec<&'static str> {
    crate::catalog::FEEDS
        .iter()
        .filter(|f| PlanNetwork::All.includes(f.mode) || PlanNetwork::Bus.includes(f.mode))
        .map(|f| f.id)
        .collect()
}

/// Redes del catálogo que entran en el planificador con `network`, en su orden.
pub fn planner_feeds(network: PlanNetwork) -> Vec<&'static str> {
    crate::catalog::FEEDS
        .iter()
        .filter(|f| network.includes(f.mode))
        .map(|f| f.id)
        .collect()
}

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

/// Parada de un trayecto.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct StopRef {
    pub feed_id: String,
    pub stop_id: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

/// Paso por una parada a una hora (epoch).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct StopTime {
    pub stop: StopRef,
    pub time: i64,
}

/// Tramo de un trayecto: en tren (o metro) o a pie.
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum Leg {
    Ride {
        feed_id: String,
        route_id: String,
        line: String,
        color: Option<String>,
        text_color: Option<String>,
        mode: TransportMode,
        headsign: String,
        from: StopRef,
        to: StopRef,
        departure: i64,
        arrival: i64,
        /// Paradas del tramo, de la de subida a la de bajada.
        stops: Vec<StopTime>,
        /// Horas calculadas a partir de frecuencias o de un calendario aproximado.
        approximate: bool,
    },
    Walk {
        from: StopRef,
        to: StopRef,
        seconds: u32,
        meters: u32,
    },
}

/// Un trayecto de puerta de estación a puerta de estación.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Journey {
    pub departure: i64,
    pub arrival: i64,
    pub transfers: u32,
    pub approximate: bool,
    pub legs: Vec<Leg>,
    pub notices: Vec<String>,
}

/// Datos de una parada para el cálculo y para mostrarla.
struct StopData {
    node: StopNode,
    name: String,
}

/// Trayectos de `origin` a `destination`: los que salen a partir de `time` en las 2 horas
/// siguientes o, con `arrive_by`, los que llegan como tarde a `time` en las 2 horas
/// anteriores. Combina Cercanías y metros con transbordos a pie de hasta 300 m.
pub fn plan(
    conn: &Connection,
    origin: &PlaceRef,
    destination: &PlaceRef,
    time: i64,
    arrive_by: bool,
    max_results: u32,
) -> Result<Vec<Journey>> {
    plan_with(
        conn,
        origin,
        destination,
        time,
        arrive_by,
        max_results,
        PlanNetwork::All,
    )
}

/// Como [`plan`], pero solo con las redes de `network`.
pub fn plan_with(
    conn: &Connection,
    origin: &PlaceRef,
    destination: &PlaceRef,
    time: i64,
    arrive_by: bool,
    max_results: u32,
    network: PlanNetwork,
) -> Result<Vec<Journey>> {
    if !(0..=LATEST_TIME).contains(&time) {
        return Err(CoreError::data("Esa hora no es válida"));
    }
    let max = max_results.clamp(1, MAX_RESULTS) as usize;
    let allowed = planner_feeds(network);
    let from_stops = only_in(conn, origin, resolve(conn, origin)?, &allowed, network)?;
    let to_stops = only_in(
        conn,
        destination,
        resolve(conn, destination)?,
        &allowed,
        network,
    )?;
    let same_group = origin.stops.iter().any(|s| destination.stops.contains(s));
    if same_group || from_stops.iter().any(|s| to_stops.contains(s)) {
        return Err(CoreError::data("El origen y el destino son el mismo lugar"));
    }
    check_window(conn, &from_stops, time)?;
    check_window(conn, &to_stops, time)?;
    let missing =
        lines_without_timetables(conn, origin, destination, &from_stops, &to_stops, &allowed)?;
    let notices = notices(&missing);

    let mut stops = StopIndex::default();
    let from_idx: Vec<usize> = from_stops
        .iter()
        .map(|(f, s)| stops.get(conn, f, s))
        .collect::<Result<_>>()?;
    let to_idx: Vec<usize> = to_stops
        .iter()
        .map(|(f, s)| stops.get(conn, f, s))
        .collect::<Result<_>>()?;
    let centers = [stops.center(&from_idx), stops.center(&to_idx)];
    let keep = |feed: &str, _: &str, pos: Option<(f64, f64)>| {
        feed != "renfe-cercanias"
            || pos.is_some_and(|(lat, lon)| {
                centers
                    .iter()
                    .flatten()
                    .any(|&(clat, clon)| haversine_m(lat, lon, clat, clon) <= CERCANIAS_RADIUS_M)
            })
    };
    let feeds = installed_feeds(conn, &allowed)?;
    let (lo, hi) = if arrive_by {
        (time - WINDOW_S - MAX_TRAVEL_S, time)
    } else {
        (time, time + WINDOW_S + MAX_TRAVEL_S)
    };
    let runs = timetable::load_runs(conn, &feeds, lo, hi, &keep)?;
    let run_stops: Vec<Vec<(usize, i64, i64)>> = runs
        .iter()
        .map(|r| {
            r.stops
                .iter()
                .map(|(s, a, d)| Ok((stops.get(conn, &r.feed, s)?, *a, *d)))
                .collect::<Result<_>>()
        })
        .collect::<Result<_>>()?;
    let nodes: Vec<StopNode> = stops.data.iter().map(|d| d.node.clone()).collect();
    // Cambiar de tren sin salir de la parada cuenta como un transbordo en la estación.
    let change: Vec<i64> = nodes
        .iter()
        .map(|n| {
            i64::from(if n.feed == "renfe-cercanias" {
                footpaths::SAME_STATION_CERCANIAS_S
            } else {
                footpaths::SAME_STATION_S
            })
        })
        .collect();
    let net = Network::build(&run_stops, footpaths::footpaths(&nodes), change, arrive_by);

    let (sources, targets, start) = if arrive_by {
        (&to_idx, &from_idx, -time)
    } else {
        (&from_idx, &to_idx, time)
    };
    let found = alternatives(&net, sources, targets, start, start + WINDOW_S, max);
    if found.is_empty() {
        // Solo se culpa a esas líneas si el origen o el destino no tienen ningún otro tren.
        let blame = !missing.is_empty()
            && (!has_timetables(conn, &from_stops)? || !has_timetables(conn, &to_stops)?);
        return Err(CoreError::not_found(if !blame {
            if arrive_by {
                "No hay trayectos que lleguen en las 2 horas anteriores".to_string()
            } else {
                "No hay trayectos en las próximas 2 horas".to_string()
            }
        } else {
            let word = if missing.len() == 1 {
                "la línea"
            } else {
                "las líneas"
            };
            format!(
                "No se puede calcular: el CRTM no publica los horarios de {word} {}. Consulta sus próximos trenes en tiempo real en la parada.",
                join_lines(&missing)
            )
        }));
    }
    let mut routes = RouteCache::default();
    found
        .iter()
        .map(|legs| {
            journey(
                conn,
                &net,
                &runs,
                &stops,
                &mut routes,
                legs,
                arrive_by,
                &notices,
            )
        })
        .collect()
}

/// Búsquedas sucesivas, cada una 60 s después de la salida más temprana de la anterior,
/// hasta tener `max` trayectos que no se mejoran entre sí o salir de la ventana.
fn alternatives(
    net: &Network,
    sources: &[usize],
    targets: &[usize],
    start: i64,
    end: i64,
    max: usize,
) -> Vec<Vec<RawLeg>> {
    let mut seen: HashSet<Vec<RawLeg>> = HashSet::new();
    // (salida, llegada, transbordos, tramos)
    let mut all: Vec<(i64, i64, usize, Vec<RawLeg>)> = Vec::new();
    let mut t = start;
    for _ in 0..MAX_SEARCHES {
        if t > end {
            break;
        }
        let found = net.search(sources, targets, t);
        if found.is_empty() {
            break;
        }
        let mut next = i64::MAX;
        for mut legs in found {
            net.tighten(&mut legs);
            let (dep, arr) = net.times(&legs);
            next = next.min(dep);
            let rides = legs
                .iter()
                .filter(|l| matches!(l, RawLeg::Ride { .. }))
                .count();
            if dep <= end && seen.insert(legs.clone()) {
                all.push((dep, arr, rides.saturating_sub(1), legs));
            }
        }
        all = pareto(all);
        if all.len() >= max {
            break;
        }
        t = next.saturating_add(60);
    }
    keep_best(all, max)
        .into_iter()
        .map(|(_, _, _, legs)| legs)
        .collect()
}

/// Un trayecto candidato: (salida, llegada, transbordos, tramos).
type Candidate = (i64, i64, usize, Vec<RawLeg>);

/// Como mucho `max` trayectos, ordenados por salida, sin perder nunca el que llega antes
/// ni el de menos transbordos.
fn keep_best(all: Vec<Candidate>, max: usize) -> Vec<Candidate> {
    if all.len() <= max {
        return all;
    }
    let mut chosen: BTreeSet<usize> = BTreeSet::new();
    let by = |key: fn(&Candidate) -> (i64, i64)| (0..all.len()).min_by_key(|&i| (key(&all[i]), i));
    chosen.extend(by(|j| (j.1, j.2 as i64)));
    chosen.extend(by(|j| (j.2 as i64, j.1)));
    for i in 0..all.len() {
        if chosen.len() >= max {
            break;
        }
        chosen.insert(i);
    }
    all.into_iter()
        .enumerate()
        .filter(|(i, _)| chosen.contains(i))
        .map(|(_, j)| j)
        .take(max)
        .collect()
}

/// Quita los trayectos que otro mejora o iguala (sale igual o más tarde, llega igual o
/// antes y con los mismos transbordos o menos) y ordena por salida.
fn pareto(mut all: Vec<(i64, i64, usize, Vec<RawLeg>)>) -> Vec<(i64, i64, usize, Vec<RawLeg>)> {
    all.sort_by_key(|a| (a.0, a.1, a.2));
    let mut keep: Vec<(i64, i64, usize, Vec<RawLeg>)> = Vec::new();
    for (i, j) in all.iter().enumerate() {
        let beaten = all.iter().enumerate().any(|(k, o)| {
            k != i
                && o.0 >= j.0
                && o.1 <= j.1
                && o.2 <= j.2
                && ((o.0, o.1, o.2) != (j.0, j.1, j.2) || k < i)
        });
        if !beaten {
            keep.push(j.clone());
        }
    }
    keep
}

/// Comprueba que alguna red de `stops` (un extremo del trayecto) tiene horarios del día
/// de `time`; de madrugada vale también el día anterior, cuyos trenes siguen pasada la
/// medianoche (24:xx).
fn check_window(conn: &Connection, stops: &[(String, String)], time: i64) -> Result<()> {
    let date = local_date(time);
    let mut days = vec![date_to_int(date)];
    if zoned(time).hour() < SERVICE_DAY_ENDS_H {
        days.push(date_to_int(add_days(date, -1)));
    }
    let feeds: BTreeSet<&str> = stops.iter().map(|(f, _)| f.as_str()).collect();
    let mut st =
        conn.prepare_cached("SELECT window_start, window_end FROM feeds WHERE feed = ?1")?;
    for feed in feeds {
        let window: Option<(i64, i64)> = st
            .query_row([feed], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        if window.is_some_and(|(a, b)| days.iter().any(|d| (a..=b).contains(d))) {
            return Ok(());
        }
    }
    Err(CoreError::data("Descarga horarios para ese día en Datos"))
}

/// Líneas sin horarios que pasan por el origen o el destino.
fn lines_without_timetables(
    conn: &Connection,
    origin: &PlaceRef,
    destination: &PlaceRef,
    from_stops: &[(String, String)],
    to_stops: &[(String, String)],
    allowed: &[&str],
) -> Result<Vec<String>> {
    let mut st = conn.prepare_cached(
        "SELECT DISTINCT COALESCE(NULLIF(r.short_name, ''), r.route_id)
         FROM line_itineraries li JOIN routes r ON r.feed = li.feed AND r.route_id = li.route_id
         WHERE li.feed = ?1 AND li.stop_id = ?2
           AND NOT EXISTS (SELECT 1 FROM trips t WHERE t.feed = r.feed AND t.route_id = r.route_id)",
    )?;
    let places = origin
        .stops
        .iter()
        .chain(&destination.stops)
        .filter(|p| allowed.contains(&p.feed_id.as_str()));
    let stops: BTreeSet<(&str, &str)> = places
        .map(|p| (p.feed_id.as_str(), p.stop_id.as_str()))
        .chain(
            from_stops
                .iter()
                .chain(to_stops)
                .map(|(f, s)| (f.as_str(), s.as_str())),
        )
        .collect();
    let mut lines: BTreeSet<String> = BTreeSet::new();
    for (feed, stop) in stops {
        for line in st.query_map(params![feed, stop], |r| r.get::<_, String>(0))? {
            lines.insert(line?);
        }
    }
    let mut lines: Vec<String> = lines.into_iter().collect();
    lines.sort_by_key(|l| natural_key(l));
    Ok(lines)
}

/// Si alguna de `stops` tiene trenes con horario.
fn has_timetables(conn: &Connection, stops: &[(String, String)]) -> Result<bool> {
    let mut st =
        conn.prepare_cached("SELECT 1 FROM stop_times WHERE feed = ?1 AND stop_id = ?2 LIMIT 1")?;
    for (feed, stop) in stops {
        if st.exists(params![feed, stop])? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Avisos de líneas sin horarios que pasan por el origen o el destino.
fn notices(lines: &[String]) -> Vec<String> {
    lines
        .iter()
        .map(|l| {
            format!(
                "La línea {l} no tiene horarios en los datos del CRTM; puede haber un camino más corto por ella."
            )
        })
        .collect()
}

/// «3», «3 y 5», «3, 5 y 7».
fn join_lines(lines: &[String]) -> String {
    match lines {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} y {last}", rest.join(", ")),
    }
}

fn installed_feeds(conn: &Connection, allowed: &[&'static str]) -> Result<Vec<&'static str>> {
    let mut st = conn.prepare_cached("SELECT 1 FROM feeds WHERE feed = ?1")?;
    let mut out = Vec::new();
    for &feed in allowed {
        if st.exists([feed])? {
            out.push(feed);
        }
    }
    Ok(out)
}

/// Deja solo los andenes de las redes `allowed`; si no queda ninguno, lo dice con el
/// nombre del lugar.
fn only_in(
    conn: &Connection,
    place: &PlaceRef,
    stops: Vec<(String, String)>,
    allowed: &[&str],
    network: PlanNetwork,
) -> Result<Vec<(String, String)>> {
    let kept: Vec<(String, String)> = stops
        .into_iter()
        .filter(|(f, _)| allowed.contains(&f.as_str()))
        .collect();
    if kept.is_empty() {
        let name = place_name(conn, place)?;
        return Err(CoreError::not_found(format!(
            "«{name}» no tiene {}",
            network.label()
        )));
    }
    Ok(kept)
}

/// Nombre que se muestra de un lugar: el de su primera estación.
fn place_name(conn: &Connection, place: &PlaceRef) -> Result<String> {
    let mut st = conn.prepare_cached("SELECT name FROM stops WHERE feed = ?1 AND stop_id = ?2")?;
    for s in &place.stops {
        if let Some(name) = st
            .query_row(params![s.feed_id, s.stop_id], |r| r.get::<_, String>(0))
            .optional()?
        {
            return Ok(name);
        }
    }
    Ok("El lugar".to_string())
}

/// `(nombre, estación padre, lat, lon)` de una parada.
type StopRow = (String, Option<String>, Option<f64>, Option<f64>);
/// `(línea, color, color del texto, tipo)` de una ruta.
type RouteRow = (String, Option<String>, Option<String>, i64);

/// Paradas usadas en el cálculo, con índice.
#[derive(Default)]
struct StopIndex {
    index: HashMap<(String, String), usize>,
    data: Vec<StopData>,
}

impl StopIndex {
    fn get(&mut self, conn: &Connection, feed: &str, stop: &str) -> Result<usize> {
        if let Some(&i) = self.index.get(&(feed.to_string(), stop.to_string())) {
            return Ok(i);
        }
        let mut st = conn.prepare_cached(
            "SELECT name, parent, lat, lon FROM stops WHERE feed = ?1 AND stop_id = ?2",
        )?;
        let row: Option<StopRow> = st
            .query_row(params![feed, stop], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .optional()?;
        let (name, parent, lat, lon) = row.unwrap_or_else(|| (stop.to_string(), None, None, None));
        let i = self.data.len();
        self.data.push(StopData {
            node: StopNode {
                feed: feed.to_string(),
                stop_id: stop.to_string(),
                parent,
                // Sin coordenadas no hay tramos a pie, salvo dentro de la estación.
                lat: lat.unwrap_or(f64::NAN),
                lon: lon.unwrap_or(f64::NAN),
            },
            name,
        });
        self.index.insert((feed.to_string(), stop.to_string()), i);
        Ok(i)
    }

    /// Centro de un conjunto de paradas con coordenadas.
    fn center(&self, stops: &[usize]) -> Option<(f64, f64)> {
        let pos: Vec<(f64, f64)> = stops
            .iter()
            .map(|&i| (self.data[i].node.lat, self.data[i].node.lon))
            .filter(|(lat, lon)| lat.is_finite() && lon.is_finite())
            .collect();
        if pos.is_empty() {
            return None;
        }
        let n = pos.len() as f64;
        Some((
            pos.iter().map(|p| p.0).sum::<f64>() / n,
            pos.iter().map(|p| p.1).sum::<f64>() / n,
        ))
    }

    fn stop_ref(&self, i: usize) -> StopRef {
        let d = &self.data[i];
        let finite = |v: f64| if v.is_finite() { v } else { 0.0 };
        StopRef {
            feed_id: d.node.feed.clone(),
            stop_id: d.node.stop_id.clone(),
            name: d.name.clone(),
            lat: finite(d.node.lat),
            lon: finite(d.node.lon),
        }
    }
}

/// Datos de las rutas ya consultadas.
#[derive(Default)]
struct RouteCache(HashMap<(String, String), RouteRow>);

impl RouteCache {
    fn get(&mut self, conn: &Connection, feed: &str, route: &str) -> Result<RouteRow> {
        let key = (feed.to_string(), route.to_string());
        if let Some(v) = self.0.get(&key) {
            return Ok(v.clone());
        }
        let mut st = conn.prepare_cached(
            "SELECT COALESCE(NULLIF(short_name, ''), NULLIF(long_name, ''), route_id),
                    color, text_color, route_type
             FROM routes WHERE feed = ?1 AND route_id = ?2",
        )?;
        let v = st
            .query_row(params![feed, route], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .optional()?
            .unwrap_or_else(|| (route.to_string(), None, None, 1));
        self.0.insert(key, v.clone());
        Ok(v)
    }
}

/// Pasa un trayecto de la red (invertida en «llegar a las…») a tramos con horas reales.
#[allow(clippy::too_many_arguments)]
fn journey(
    conn: &Connection,
    net: &Network,
    runs: &[TripRun],
    stops: &StopIndex,
    routes: &mut RouteCache,
    raw: &[RawLeg],
    reverse: bool,
    notices: &[String],
) -> Result<Journey> {
    let mut legs = Vec::with_capacity(raw.len());
    let ordered: Vec<&RawLeg> = if reverse {
        raw.iter().rev().collect()
    } else {
        raw.iter().collect()
    };
    for leg in ordered {
        match *leg {
            RawLeg::Walk {
                from,
                to,
                seconds,
                meters,
            } => {
                let (from, to) = if reverse { (to, from) } else { (from, to) };
                legs.push(Leg::Walk {
                    from: stops.stop_ref(from),
                    to: stops.stop_ref(to),
                    seconds,
                    meters,
                });
            }
            RawLeg::Ride {
                pattern,
                trip,
                board,
                alight,
            } => {
                let pat = &net.patterns[pattern];
                let run = &runs[pat.trips[trip].run];
                let n = run.stops.len();
                let (board, alight) = if reverse {
                    (n - 1 - alight, n - 1 - board)
                } else {
                    (board, alight)
                };
                let index = |pos: usize| {
                    let (f, s) = (&run.feed, &run.stops[pos].0);
                    stops.index[&(f.clone(), s.clone())]
                };
                let (line, color, text_color, route_type) =
                    routes.get(conn, &run.feed, &run.route_id)?;
                let headsign = run
                    .headsign
                    .clone()
                    .filter(|h| !h.trim().is_empty())
                    .unwrap_or_else(|| stops.data[index(n - 1)].name.clone());
                let times: Vec<StopTime> = (board..=alight)
                    .map(|pos| StopTime {
                        stop: stops.stop_ref(index(pos)),
                        time: if pos == board {
                            run.stops[pos].2
                        } else {
                            run.stops[pos].1
                        },
                    })
                    .collect();
                legs.push(Leg::Ride {
                    feed_id: run.feed.clone(),
                    route_id: run.route_id.clone(),
                    line,
                    color,
                    text_color,
                    mode: mode_for(feed_mode(&run.feed), route_type),
                    headsign,
                    from: stops.stop_ref(index(board)),
                    to: stops.stop_ref(index(alight)),
                    departure: run.stops[board].2,
                    arrival: run.stops[alight].1,
                    stops: times,
                    approximate: run.approximate,
                });
            }
        }
    }
    let rides: Vec<(i64, i64, bool)> = legs
        .iter()
        .filter_map(|l| match l {
            Leg::Ride {
                departure,
                arrival,
                approximate,
                ..
            } => Some((*departure, *arrival, *approximate)),
            Leg::Walk { .. } => None,
        })
        .collect();
    let walk_secs = |l: Option<&Leg>| match l {
        Some(Leg::Walk { seconds, .. }) => i64::from(*seconds),
        _ => 0,
    };
    let first = rides
        .first()
        .ok_or_else(|| CoreError::data("trayecto sin trenes"))?;
    let last = rides
        .last()
        .ok_or_else(|| CoreError::data("trayecto sin trenes"))?;
    Ok(Journey {
        departure: first.0 - walk_secs(legs.first()),
        arrival: last.1 + walk_secs(legs.last()),
        // Como mucho 5 trenes.
        transfers: (rides.len() - 1) as u32,
        approximate: rides.iter().any(|r| r.2),
        legs,
        notices: notices.to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(dep: i64, arr: i64, transfers: usize) -> (i64, i64, usize, Vec<RawLeg>) {
        (
            dep,
            arr,
            transfers,
            vec![RawLeg::Walk {
                from: dep as usize,
                to: arr as usize,
                seconds: 0,
                meters: 0,
            }],
        )
    }

    #[test]
    fn trimming_keeps_the_fastest_and_the_fewest_transfers() {
        // Seis trayectos de Pareto ordenados por salida: el directo sale el último y
        // el que llega antes, el penúltimo. Con 5 como mucho no se pueden perder.
        let all = vec![
            j(0, 1000, 2),
            j(10, 1010, 2),
            j(20, 1020, 2),
            j(30, 1030, 2),
            j(40, 900, 3),
            j(50, 1100, 0),
        ];
        let kept = keep_best(all, 5);
        assert_eq!(kept.len(), 5);
        assert!(kept.iter().any(|k| k.2 == 0), "falta el directo");
        assert!(kept.iter().any(|k| k.1 == 900), "falta el que llega antes");
        assert!(
            kept.windows(2).all(|w| w[0].0 <= w[1].0),
            "ordenados por salida"
        );
    }
}
