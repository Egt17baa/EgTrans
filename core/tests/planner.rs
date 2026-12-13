//! Planificador: lugares agrupados, horarios del día y trayectos combinados.

use std::io::{Cursor, Write};

use egtrans_core::CoreError;
use egtrans_core::planner::{self, Journey, Leg, PlaceRef, PlaceStop};
use egtrans_core::timeutil::{Date, local_epoch};
use egtrans_core::{db, import};
use zip::write::SimpleFileOptions;

fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
    let mut buf = Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        for (name, body) in files {
            w.start_file(*name, SimpleFileOptions::default()).unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        w.finish().unwrap();
    }
    buf.into_inner()
}

const AGENCY: &str =
    "agency_id,agency_name,agency_url,agency_timezone\nA,A,https://example.org,Europe/Madrid\n";
const CAL: &str = "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\n\
                   S,1,1,1,1,1,1,1,20200101,20991231\n";

/// Metro de Madrid: Sol y Atocha Renfe con andenes, y Pacífico suelta.
fn metro() -> Vec<u8> {
    metro_with("", &[])
}

/// Metro de Madrid con rutas (líneas de `routes.txt`) y ficheros de más.
fn metro_with(more_routes: &str, more_files: &[(&str, &str)]) -> Vec<u8> {
    let routes = format!(
        "route_id,agency_id,route_short_name,route_long_name,route_type,route_color\n\
         4__1___,A,1,Pinar de Chamartín - Valdecarros,1,38A3DC\n{more_routes}"
    );
    let mut files = vec![
        ("agency.txt", AGENCY),
        ("calendar.txt", CAL),
        (
            "stops.txt",
            "stop_id,stop_name,stop_lat,stop_lon,location_type,parent_station\n\
             par_4_1,Sol,40.4169,-3.7035,1,\n\
             4_1,Sol,40.4169,-3.7035,0,par_4_1\n\
             par_4_2,Atocha Renfe,40.4065,-3.6895,1,\n\
             4_2,Atocha Renfe,40.4065,-3.6895,0,par_4_2\n\
             par_4_3,Pacífico,40.4010,-3.6760,1,\n\
             4_3,Pacífico,40.4010,-3.6760,0,par_4_3\n",
        ),
        ("routes.txt", routes.as_str()),
        (
            "trips.txt",
            "route_id,service_id,trip_id,trip_headsign\n4__1___,S,M1,Valdecarros\n",
        ),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             M1,08:00:00,08:00:00,4_1,1\n\
             M1,08:04:00,08:04:00,4_2,2\n\
             M1,08:07:00,08:07:00,4_3,3\n",
        ),
    ];
    files.extend_from_slice(more_files);
    zip_of(&files)
}

/// Cercanías Madrid: Sol y Atocha (a menos de 300 m de las del metro) y Guadalajara.
fn cercanias() -> Vec<u8> {
    zip_of(&[
        ("agency.txt", AGENCY),
        ("calendar.txt", CAL),
        (
            "stops.txt",
            "stop_id,stop_name,stop_lat,stop_lon\n\
             18000,Sol,40.4166,-3.7030\n\
             18001,Atocha,40.4078,-3.6895\n\
             70600,Guadalajara,40.6440,-3.1820\n",
        ),
        (
            "routes.txt",
            "route_id,agency_id,route_short_name,route_long_name,route_type,route_color\n\
             10T0002C3,A,C3,Aranjuez - Chamartín,2,8F2C8F\n\
             10T0002C2,A,C2,Guadalajara - Chamartín,2,00964B\n",
        ),
        (
            "trips.txt",
            "route_id,service_id,trip_id,trip_headsign\n\
             10T0002C3,S,C3a,Chamartín\n\
             10T0002C2,S,C2a,Chamartín\n",
        ),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             C3a,08:00:00,08:00:00,18001,1\n\
             C3a,08:05:00,08:05:00,18000,2\n\
             C2a,07:00:00,07:00:00,70600,1\n\
             C2a,07:50:00,07:50:00,18001,2\n",
        ),
    ])
}

/// Una parada de autobús llamada «Sol»: no es del planificador.
fn emt() -> Vec<u8> {
    zip_of(&[
        ("agency.txt", AGENCY),
        ("calendar.txt", CAL),
        (
            "stops.txt",
            "stop_id,stop_name,stop_lat,stop_lon\n100,Sol,40.4168,-3.7034\n101,Callao,40.4200,-3.7060\n",
        ),
        (
            "routes.txt",
            "route_id,agency_id,route_short_name,route_long_name,route_type\n51,A,51,Sol - Callao,3\n",
        ),
        ("trips.txt", "route_id,service_id,trip_id\n51,S,B1\n"),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             B1,08:00:00,08:00:00,100,1\nB1,08:05:00,08:05:00,101,2\n",
        ),
    ])
}

fn setup(feeds: &[(&str, Vec<u8>)]) -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open(&dir.path().join("t.sqlite")).unwrap();
    let today = Date::new(2026, 12, 11).unwrap();
    let quiet = |_: &str, _: u64, _: u64| {};
    for (feed, zip) in feeds {
        import::import_zip(&mut conn, feed, Cursor::new(zip.clone()), today, 3, &quiet).unwrap();
    }
    (dir, conn)
}

fn madrid() -> (tempfile::TempDir, rusqlite::Connection) {
    setup(&[
        ("crtm-metro", metro()),
        ("renfe-cercanias", cercanias()),
        ("emt-madrid", emt()),
    ])
}

fn stops_of(p: &PlaceRef) -> Vec<(String, String)> {
    let mut v: Vec<_> = p
        .stops
        .iter()
        .map(|s| (s.feed_id.clone(), s.stop_id.clone()))
        .collect();
    v.sort();
    v
}

#[test]
fn search_groups_stations_of_different_networks() {
    let (_d, conn) = madrid();
    let hits = planner::search_places(&conn, "sol", 10).unwrap();
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].name, "Sol");
    assert_eq!(
        stops_of(&hits[0].place),
        vec![
            ("crtm-metro".to_string(), "par_4_1".to_string()),
            // La parada de autobús de al lado: sirve con «Autobuses».
            ("emt-madrid".to_string(), "100".to_string()),
            ("renfe-cercanias".to_string(), "18000".to_string()),
        ]
    );
    let lines: Vec<&str> = hits[0]
        .lines
        .iter()
        .map(|l| l.short_name.as_str())
        .collect();
    assert!(lines.contains(&"1") && lines.contains(&"C3"), "{lines:?}");
}

#[test]
fn search_groups_names_that_contain_each_other() {
    let (_d, conn) = madrid();
    let hits = planner::search_places(&conn, "atocha", 10).unwrap();
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].name, "Atocha");
    assert_eq!(hits[0].place.stops.len(), 2);
}

#[test]
fn search_ignores_networks_outside_the_planner() {
    let (_d, conn) = madrid();
    let hits = planner::search_places(&conn, "callao", 10).unwrap();
    assert!(hits.is_empty(), "{hits:?}");
    // La parada «Sol» de la EMT forma parte del lugar (sirve con «Autobuses»),
    // pero con trenes y metro no se enseñan sus líneas.
    let sol = planner::search_places(&conn, "sol", 10).unwrap();
    assert!(
        sol[0].lines.iter().all(|l| l.feed_id != "emt-madrid"),
        "{:?}",
        sol[0].lines
    );
}

#[test]
fn buses_plan_between_bus_stops() {
    use egtrans_core::planner::PlanNetwork;
    let (_d, conn) = madrid();
    let from = planner::search_places_in(&conn, "sol", 5, PlanNetwork::Bus)
        .unwrap()
        .remove(0);
    assert!(
        from.lines.iter().all(|l| l.feed_id == "emt-madrid"),
        "{:?}",
        from.lines
    );
    let to = planner::search_places_in(&conn, "callao", 5, PlanNetwork::Bus)
        .unwrap()
        .remove(0);
    let got = planner::plan_with(
        &conn,
        &from.place,
        &to.place,
        at(7, 55),
        false,
        5,
        PlanNetwork::Bus,
    )
    .unwrap();
    let rides: Vec<&str> = got[0]
        .legs
        .iter()
        .filter_map(|l| match l {
            planner::Leg::Ride { line, .. } => Some(line.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(rides, ["51"], "{:?}", got[0]);
}

#[test]
fn a_station_without_buses_says_so() {
    use egtrans_core::planner::PlanNetwork;
    let (_d, conn) = madrid();
    let from = planner::search_places(&conn, "pacifico", 5)
        .unwrap()
        .remove(0);
    let to = planner::search_places(&conn, "sol", 5).unwrap().remove(0);
    let got = planner::plan_with(
        &conn,
        &from.place,
        &to.place,
        at(7, 55),
        false,
        5,
        PlanNetwork::Bus,
    );
    assert!(
        matches!(&got, Err(CoreError::NotFound { msg }) if msg == "«Pacífico» no tiene parada de autobús"),
        "{got:?}"
    );
}

#[test]
fn resolve_expands_platforms() {
    let (_d, conn) = madrid();
    let sol = planner::search_places(&conn, "sol", 10).unwrap().remove(0);
    let mut got = planner::resolve(&conn, &sol.place).unwrap();
    got.sort();
    assert_eq!(
        got,
        vec![
            ("crtm-metro".to_string(), "4_1".to_string()),
            ("emt-madrid".to_string(), "100".to_string()),
            ("renfe-cercanias".to_string(), "18000".to_string()),
        ]
    );
    let unknown = PlaceRef {
        stops: vec![PlaceStop {
            feed_id: "crtm-metro".into(),
            stop_id: "no-existe".into(),
        }],
    };
    assert!(matches!(
        planner::resolve(&conn, &unknown),
        Err(egtrans_core::CoreError::NotFound { .. })
    ));
}

// --- Trayectos -----------------------------------------------------------------------

/// Paradas de Metrovalencia de prueba: `(id, nombre, lat, lon)`, a más de 300 m entre sí.
const VLC_STOPS: [(&str, &str, f64, f64); 6] = [
    ("P", "Paiporta", 39.4280, -0.4170),
    ("S", "Safranar", 39.4560, -0.3900),
    ("C", "Colón", 39.4700, -0.3700),
    ("T", "Torrent", 39.4370, -0.4650),
    ("X", "Xàtiva", 39.4670, -0.3770),
    ("AL", "Alameda", 39.4740, -0.3640),
];

/// Un viaje: `(id, ruta, [(parada, minutos desde las 00:00 del día de servicio)])`.
type TripDef = (String, &'static str, Vec<(&'static str, i64)>);

fn hms(min: i64) -> String {
    format!("{:02}:{:02}:00", min / 60, min % 60)
}

/// GTFS de Metrovalencia con las rutas 1, 2, 3 y 7 y los viajes dados.
fn valencia(trips: &[TripDef]) -> Vec<u8> {
    let mut stops = String::from("stop_id,stop_name,stop_lat,stop_lon\n");
    for (id, name, lat, lon) in VLC_STOPS {
        stops += &format!("{id},{name},{lat},{lon}\n");
    }
    let routes = "route_id,agency_id,route_short_name,route_long_name,route_type,route_color\n\
                  1,A,1,Bétera - Castelló,1,E0B000\n\
                  2,A,2,Llíria - Torrent,1,D0006F\n\
                  3,A,3,Rafelbunyol - Aeroport,1,C00000\n\
                  7,A,7,Marítim - Torrent Avinguda,1,EE7203\n";
    let mut trips_txt = String::from("route_id,service_id,trip_id,trip_headsign\n");
    let mut times = String::from("trip_id,arrival_time,departure_time,stop_id,stop_sequence\n");
    for (id, route, stops_of_trip) in trips {
        trips_txt += &format!("{route},S,{id},\n");
        for (i, (stop, min)) in stops_of_trip.iter().enumerate() {
            let t = hms(*min);
            times += &format!("{id},{t},{t},{stop},{}\n", i + 1);
        }
    }
    zip_of(&[
        ("agency.txt", AGENCY),
        ("calendar.txt", CAL),
        ("stops.txt", &stops),
        ("routes.txt", routes),
        ("trips.txt", &trips_txt),
        ("stop_times.txt", &times),
    ])
}

/// Línea 7 de Paiporta a Colón por Safranar, cada 10 min de 08:00 a 08:50.
fn line7() -> Vec<TripDef> {
    (0..6)
        .map(|i| {
            let t = 8 * 60 + 10 * i;
            (
                format!("L7_{i}"),
                "7",
                vec![("P", t), ("S", t + 8), ("C", t + 14)],
            )
        })
        .collect()
}

fn place(feed: &str, stop: &str) -> PlaceRef {
    PlaceRef {
        stops: vec![PlaceStop {
            feed_id: feed.into(),
            stop_id: stop.into(),
        }],
    }
}

fn day() -> Date {
    Date::new(2026, 12, 11).unwrap()
}

fn at(h: i8, m: i8) -> i64 {
    local_epoch(day(), h, m)
}

fn rides(j: &Journey) -> Vec<&Leg> {
    j.legs
        .iter()
        .filter(|l| matches!(l, Leg::Ride { .. }))
        .collect()
}

fn plan_vlc(trips: &[TripDef], from: &str, to: &str, time: i64, arrive_by: bool) -> Vec<Journey> {
    let (_d, conn) = setup(&[("fgv-metrovalencia", valencia(trips))]);
    planner::plan(
        &conn,
        &place("fgv-metrovalencia", from),
        &place("fgv-metrovalencia", to),
        time,
        arrive_by,
        5,
    )
    .unwrap()
}

#[test]
fn direct_trip_lists_next_departures() {
    let (_d, conn) = setup(&[("fgv-metrovalencia", valencia(&line7()))]);
    let got = planner::plan(
        &conn,
        &place("fgv-metrovalencia", "P"),
        &place("fgv-metrovalencia", "C"),
        at(7, 55),
        false,
        3,
    )
    .unwrap();
    assert_eq!(got.len(), 3, "{got:#?}");
    let deps: Vec<i64> = got.iter().map(|j| j.departure).collect();
    assert_eq!(deps, vec![at(8, 0), at(8, 10), at(8, 20)]);
    for j in &got {
        assert_eq!(j.legs.len(), 1);
        assert_eq!(j.transfers, 0);
        assert_eq!(j.arrival - j.departure, 14 * 60);
        assert!(!j.approximate);
    }
}

#[test]
fn ride_lists_intermediate_stops_in_order() {
    let got = plan_vlc(&line7(), "P", "C", at(7, 55), false);
    let Leg::Ride {
        line,
        headsign,
        from,
        to,
        stops,
        color,
        ..
    } = &got[0].legs[0]
    else {
        panic!("{:?}", got[0].legs);
    };
    assert_eq!(line, "7");
    assert_eq!(color.as_deref(), Some("EE7203"));
    // Sin destino en el viaje: el nombre de la última parada.
    assert_eq!(headsign, "Colón");
    assert_eq!(
        (from.name.as_str(), to.name.as_str()),
        ("Paiporta", "Colón")
    );
    let names: Vec<&str> = stops.iter().map(|s| s.stop.name.as_str()).collect();
    assert_eq!(names, vec!["Paiporta", "Safranar", "Colón"]);
    let times: Vec<i64> = stops.iter().map(|s| s.time).collect();
    assert_eq!(times, vec![at(8, 0), at(8, 8), at(8, 14)]);
}

#[test]
fn keeps_fewer_transfers_alternative() {
    let trips = vec![
        // Directo lento: Torrent 08:00 → Alameda 09:00.
        (
            "D".to_string(),
            "1",
            vec![("T", 480), ("X", 520), ("AL", 540)],
        ),
        // Con transbordo en Xàtiva: llega a las 08:40.
        ("F1".to_string(), "2", vec![("T", 485), ("X", 500)]),
        ("F2".to_string(), "3", vec![("X", 505), ("AL", 520)]),
    ];
    let got = plan_vlc(&trips, "T", "AL", at(7, 50), false);
    assert_eq!(got.len(), 2, "{got:#?}");
    let direct = got.iter().find(|j| j.transfers == 0).expect("directo");
    let fast = got
        .iter()
        .find(|j| j.transfers == 1)
        .expect("con transbordo");
    assert_eq!((direct.departure, direct.arrival), (at(8, 0), at(9, 0)));
    assert_eq!((fast.departure, fast.arrival), (at(8, 5), at(8, 40)));
    // Transbordo en el mismo andén: sin tramo a pie.
    assert_eq!(fast.legs.len(), 2);
    // Orden por hora de salida.
    assert_eq!(got[0].departure, at(8, 0));
}

#[test]
fn arrive_by_returns_latest_departure() {
    let got = plan_vlc(&line7(), "P", "C", at(9, 0), true);
    assert!(!got.is_empty());
    let first = &got[0];
    assert!(first.arrival <= at(9, 0));
    assert_eq!(first.departure, at(8, 40));
    assert!(got.iter().all(|j| j.departure <= first.departure));
    // Por llegada, de la más tardía a la más temprana.
    assert!(got.windows(2).all(|w| w[0].arrival >= w[1].arrival));
}

#[test]
fn plans_across_midnight() {
    let trips = vec![(
        "N".to_string(),
        "7",
        vec![("P", 24 * 60 + 10), ("C", 24 * 60 + 24)],
    )];
    let got = plan_vlc(&trips, "P", "C", at(23, 50), false);
    let next = Date::new(2026, 12, 12).unwrap();
    assert_eq!(got[0].departure, local_epoch(next, 0, 10));
    assert_eq!(got[0].arrival, local_epoch(next, 0, 24));
}

#[test]
fn combines_cercanias_and_metro_with_a_walk() {
    let (_d, conn) = madrid();
    let from = planner::search_places(&conn, "guadalajara", 5)
        .unwrap()
        .remove(0);
    let to = planner::search_places(&conn, "pacifico", 5)
        .unwrap()
        .remove(0);
    let got = planner::plan(&conn, &from.place, &to.place, at(6, 50), false, 5).unwrap();
    let j = &got[0];
    assert_eq!(j.transfers, 1, "{j:#?}");
    assert_eq!(j.legs.len(), 3, "{j:#?}");
    assert!(
        matches!(&j.legs[0], Leg::Ride { feed_id, line, .. } if feed_id == "renfe-cercanias" && line == "C2")
    );
    let Leg::Walk {
        from,
        to,
        seconds,
        meters,
    } = &j.legs[1]
    else {
        panic!("{:?}", j.legs[1]);
    };
    assert_eq!(
        (from.stop_id.as_str(), to.stop_id.as_str()),
        ("18001", "4_2")
    );
    assert!(*meters <= 300, "{meters}");
    assert_eq!(*seconds, 300);
    assert!(
        matches!(&j.legs[2], Leg::Ride { feed_id, departure, .. } if feed_id == "crtm-metro" && *departure == at(8, 4))
    );
    assert_eq!((j.departure, j.arrival), (at(7, 0), at(8, 7)));
}

#[test]
fn frequency_legs_are_approximate() {
    let freq = "trip_id,start_time,end_time,headway_secs\nM1,08:00:00,09:00:00,300\n";
    let (_d, conn) = setup(&[("crtm-metro", metro_with("", &[("frequencies.txt", freq)]))]);
    let got = planner::plan(
        &conn,
        &place("crtm-metro", "par_4_1"),
        &place("crtm-metro", "par_4_3"),
        at(8, 2),
        false,
        2,
    )
    .unwrap();
    assert_eq!(got[0].departure, at(8, 5));
    assert!(got.iter().all(|j| j.approximate));
    assert!(rides(&got[0]).iter().all(|l| matches!(
        l,
        Leg::Ride {
            approximate: true,
            ..
        }
    )));
}

#[test]
fn untimed_trip_is_not_boarded_mid_route() {
    // Todas las paradas a la misma hora y sin otro viaje del que copiar horas.
    let trips = vec![(
        "U".to_string(),
        "7",
        vec![("P", 490), ("S", 490), ("C", 490)],
    )];
    let (_d, conn) = setup(&[("fgv-metrovalencia", valencia(&trips))]);
    let untimed: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM untimed_trips WHERE trip_id = 'U'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(untimed, 1);
    let got = planner::plan(
        &conn,
        &place("fgv-metrovalencia", "S"),
        &place("fgv-metrovalencia", "C"),
        at(8, 0),
        false,
        5,
    );
    assert!(matches!(got, Err(CoreError::NotFound { .. })), "{got:?}");
}

#[test]
fn line_without_trips_adds_a_notice() {
    let line3 = "4__3___,A,3,Villaverde Alto - Moncloa,1,FFE114\n";
    let (_d, conn) = setup(&[("crtm-metro", metro_with(line3, &[]))]);
    conn.execute(
        "INSERT INTO line_itineraries(feed, route_id, itinerary, direction, seq, stop_id)
         VALUES ('crtm-metro', '4__3___', 'I1', 1, 1, 'par_4_3')",
        [],
    )
    .unwrap();
    let got = planner::plan(
        &conn,
        &place("crtm-metro", "par_4_1"),
        &place("crtm-metro", "par_4_3"),
        at(7, 55),
        false,
        5,
    )
    .unwrap();
    assert!(
        got[0]
            .notices
            .iter()
            .any(|n| n.starts_with("La línea 3 no tiene horarios")),
        "{:?}",
        got[0].notices
    );
}

#[test]
fn same_place_is_an_error() {
    let (_d, conn) = madrid();
    let sol = planner::search_places(&conn, "sol", 5).unwrap().remove(0);
    let got = planner::plan(&conn, &sol.place, &sol.place, at(8, 0), false, 5);
    assert!(
        matches!(&got, Err(CoreError::Data { msg }) if msg == "El origen y el destino son el mismo lugar"),
        "{got:?}"
    );
}

#[test]
fn date_outside_window_is_an_error() {
    let (_d, conn) = setup(&[("fgv-metrovalencia", valencia(&line7()))]);
    let later = local_epoch(Date::new(2026, 12, 20).unwrap(), 8, 0);
    let got = planner::plan(
        &conn,
        &place("fgv-metrovalencia", "P"),
        &place("fgv-metrovalencia", "C"),
        later,
        false,
        5,
    );
    assert!(
        matches!(&got, Err(CoreError::Data { msg }) if msg == "Descarga horarios para ese día en Datos"),
        "{got:?}"
    );
}

#[test]
fn unknown_stop_is_not_found() {
    let (_d, conn) = setup(&[("fgv-metrovalencia", valencia(&line7()))]);
    let got = planner::plan(
        &conn,
        &place("fgv-metrovalencia", "P"),
        &place("fgv-metrovalencia", "no-existe"),
        at(8, 0),
        false,
        5,
    );
    assert!(matches!(got, Err(CoreError::NotFound { .. })), "{got:?}");
}

#[test]
fn arrive_by_without_trips_talks_about_the_previous_two_hours() {
    let got = {
        let (_d, conn) = setup(&[("fgv-metrovalencia", valencia(&line7()))]);
        planner::plan(
            &conn,
            &place("fgv-metrovalencia", "P"),
            &place("fgv-metrovalencia", "C"),
            at(7, 0),
            true,
            5,
        )
    };
    assert!(
        matches!(&got, Err(CoreError::NotFound { msg }) if msg == "No hay trayectos que lleguen en las 2 horas anteriores"),
        "{got:?}"
    );
}

#[test]
fn no_trips_in_two_hours_is_not_found() {
    let got = {
        let (_d, conn) = setup(&[("fgv-metrovalencia", valencia(&line7()))]);
        planner::plan(
            &conn,
            &place("fgv-metrovalencia", "P"),
            &place("fgv-metrovalencia", "C"),
            at(12, 0),
            false,
            5,
        )
    };
    assert!(
        matches!(&got, Err(CoreError::NotFound { msg }) if msg == "No hay trayectos en las próximas 2 horas"),
        "{got:?}"
    );
}

#[test]
fn engine_plans_with_the_public_api() {
    struct Quiet;
    impl egtrans_core::SyncListener for Quiet {
        fn on_progress(&self, _: String, _: u64, _: u64) {}
    }
    let dir = tempfile::tempdir().unwrap();
    let engine = egtrans_core::EgTrans::new(dir.path().to_string_lossy().into_owned()).unwrap();
    for (feed, zip) in [("renfe-cercanias", cercanias()), ("crtm-metro", metro())] {
        let path = dir.path().join(format!("{feed}.zip"));
        std::fs::write(&path, zip).unwrap();
        engine
            .import_feed_file(
                feed.into(),
                path.to_string_lossy().into_owned(),
                3,
                Box::new(Quiet),
                None,
            )
            .unwrap();
    }
    let from = engine
        .search_places("guadalajara".into(), 5, planner::PlanNetwork::All)
        .unwrap()
        .remove(0);
    let to = engine
        .search_places("pacifico".into(), 5, planner::PlanNetwork::All)
        .unwrap()
        .remove(0);
    // Hoy (la importación usa la fecha real), a las 06:50.
    let today = egtrans_core::timeutil::local_date(egtrans_core::timeutil::now_epoch());
    let got = engine
        .plan_journeys(
            from.place,
            to.place,
            local_epoch(today, 6, 50),
            false,
            3,
            egtrans_core::planner::PlanNetwork::All,
        )
        .unwrap();
    assert!(!got.is_empty());
    assert_eq!(got[0].legs.len(), 3);
}

#[test]
fn planner_networks_come_from_the_catalog() {
    use egtrans_core::planner::{PlanNetwork, planner_feeds};
    assert_eq!(
        planner_feeds(PlanNetwork::Cercanias),
        vec!["renfe-cercanias"]
    );
    let metro = planner_feeds(PlanNetwork::Metro);
    for id in [
        "crtm-metro",
        "crtm-metro-ligero",
        "fgv-metrovalencia",
        "metro-bilbao",
        "metro-malaga",
        "metro-sevilla",
        "metro-granada",
        "fgc",
    ] {
        assert!(metro.contains(&id), "falta {id} en {metro:?}");
    }
    assert!(!metro.contains(&"renfe-cercanias"));
    let all = planner_feeds(PlanNetwork::All);
    assert_eq!(all.len(), metro.len() + 1);
    for id in ["renfe-ld", "ouigo", "emt-madrid", "crtm-interurbanos"] {
        assert!(!all.contains(&id), "{id} no es Cercanías ni metro");
    }
    let bus = planner_feeds(PlanNetwork::Bus);
    for id in [
        "emt-madrid",
        "crtm-interurbanos",
        "crtm-urbanos",
        "emt-valencia",
        "gva-autobuses",
    ] {
        assert!(bus.contains(&id), "falta {id} en {bus:?}");
    }
    assert!(bus.iter().all(|f| !all.contains(f)), "{bus:?}");
}

#[test]
fn metro_only_avoids_cercanias() {
    use egtrans_core::planner::PlanNetwork;
    let (_d, conn) = madrid();
    let from = planner::search_places(&conn, "guadalajara", 5)
        .unwrap()
        .remove(0);
    let to = planner::search_places(&conn, "pacifico", 5)
        .unwrap()
        .remove(0);
    let got = planner::plan_with(
        &conn,
        &from.place,
        &to.place,
        at(6, 50),
        false,
        5,
        PlanNetwork::Metro,
    );
    assert!(
        matches!(&got, Err(CoreError::NotFound { msg }) if msg == "«Guadalajara» no tiene estación de metro"),
        "{got:?}"
    );
}

#[test]
fn cercanias_only_uses_only_cercanias() {
    use egtrans_core::planner::PlanNetwork;
    let (_d, conn) = madrid();
    let from = planner::search_places(&conn, "guadalajara", 5)
        .unwrap()
        .remove(0);
    let to = planner::search_places(&conn, "pacifico", 5)
        .unwrap()
        .remove(0);
    let got = planner::plan_with(
        &conn,
        &from.place,
        &to.place,
        at(6, 50),
        false,
        5,
        PlanNetwork::Cercanias,
    );
    assert!(
        matches!(&got, Err(CoreError::NotFound { msg }) if msg == "«Pacífico» no tiene estación de Cercanías"),
        "{got:?}"
    );
}

#[test]
fn frequencies_with_absurd_headways_are_ignored_on_import() {
    let freq = "trip_id,start_time,end_time,headway_secs\nM1,08:00:00,09:00:00,1\nM1,10:00:00,09:00:00,300\nM1,11:00:00,12:00:00,99999\n";
    let (_d, conn) = setup(&[("crtm-metro", metro_with("", &[("frequencies.txt", freq)]))]);
    let n: i64 = conn
        .query_row("SELECT count(*) FROM frequencies", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn an_absurd_time_is_a_data_error() {
    let (_d, conn) = setup(&[("fgv-metrovalencia", valencia(&line7()))]);
    for t in [i64::MAX, i64::MIN, -1] {
        let got = planner::plan(
            &conn,
            &place("fgv-metrovalencia", "P"),
            &place("fgv-metrovalencia", "C"),
            t,
            false,
            5,
        );
        assert!(
            matches!(&got, Err(CoreError::Data { msg }) if msg == "Esa hora no es válida"),
            "{t}: {got:?}"
        );
    }
}

#[test]
fn a_missing_station_does_not_show_its_internal_code() {
    let (_d, conn) = setup(&[("fgv-metrovalencia", valencia(&line7()))]);
    let got = planner::plan(
        &conn,
        &place("fgv-metrovalencia", "P"),
        &place("fgv-metrovalencia", "par_9_9"),
        at(8, 0),
        false,
        5,
    );
    assert!(
        matches!(&got, Err(CoreError::NotFound { msg }) if !msg.contains("par_9_9") && msg.contains("búscala de nuevo")),
        "{got:?}"
    );
}

#[test]
fn every_end_needs_timetables_for_that_day() {
    // Metro cubre el 11/12 al 14/12; Cercanías se marca como caducada.
    let (_d, conn) = madrid();
    conn.execute(
        "UPDATE feeds SET window_start = 20261101, window_end = 20261105 WHERE feed = 'renfe-cercanias'",
        [],
    )
    .unwrap();
    let from = planner::search_places(&conn, "guadalajara", 5)
        .unwrap()
        .remove(0);
    let to = planner::search_places(&conn, "pacifico", 5)
        .unwrap()
        .remove(0);
    let got = planner::plan(&conn, &from.place, &to.place, at(6, 50), false, 5);
    assert!(
        matches!(&got, Err(CoreError::Data { msg }) if msg == "Descarga horarios para ese día en Datos"),
        "{got:?}"
    );
}

#[test]
fn just_after_midnight_the_previous_service_day_counts() {
    let (_d, conn) = setup(&[("fgv-metrovalencia", valencia(&line7()))]);
    let end: i64 = conn
        .query_row("SELECT window_end FROM feeds", [], |r| r.get(0))
        .unwrap();
    let last = egtrans_core::timeutil::int_to_date(end).unwrap();
    let next = egtrans_core::timeutil::add_days(last, 1);
    let got = planner::plan(
        &conn,
        &place("fgv-metrovalencia", "P"),
        &place("fgv-metrovalencia", "C"),
        local_epoch(next, 0, 5),
        false,
        5,
    );
    assert!(!matches!(&got, Err(CoreError::Data { .. })), "{got:?}");
}

#[test]
fn search_only_shows_stations_of_the_chosen_network() {
    let (_d, conn) = madrid();
    let metro = planner::search_places_in(&conn, "sol", 10, planner::PlanNetwork::Metro).unwrap();
    assert_eq!(metro.len(), 1, "{metro:?}");
    // Las líneas que se enseñan son solo las de la red elegida.
    assert!(
        metro[0].lines.iter().all(|l| l.short_name != "C3"),
        "{:?}",
        metro[0].lines
    );
    assert!(
        metro[0].lines.iter().any(|l| l.short_name == "1"),
        "{:?}",
        metro[0].lines
    );
    let cercanias =
        planner::search_places_in(&conn, "sol", 10, planner::PlanNetwork::Cercanias).unwrap();
    assert!(
        cercanias[0].lines.iter().all(|l| l.short_name != "1"),
        "{:?}",
        cercanias[0].lines
    );
    // Una estación que solo tiene la otra red no sale.
    let none =
        planner::search_places_in(&conn, "pacifico", 10, planner::PlanNetwork::Cercanias).unwrap();
    assert!(none.is_empty(), "{none:?}");
}

#[test]
fn a_place_found_with_one_network_still_plans_with_another() {
    let (_d, conn) = madrid();
    let atocha = planner::search_places_in(&conn, "atocha", 5, planner::PlanNetwork::Metro)
        .unwrap()
        .remove(0);
    let sol = planner::search_places(&conn, "sol", 5).unwrap().remove(0);
    let got = planner::plan_with(
        &conn,
        &atocha.place,
        &sol.place,
        at(7, 55),
        false,
        5,
        planner::PlanNetwork::Cercanias,
    )
    .unwrap();
    assert!(!got.is_empty());
}

#[test]
fn a_line_without_timetables_is_not_blamed_when_the_station_has_others() {
    let line3 = "4__3___,A,3,Villaverde Alto - Moncloa,1,FFE114\n";
    let (_d, conn) = setup(&[("crtm-metro", metro_with(line3, &[]))]);
    conn.execute(
        "INSERT INTO line_itineraries(feed, route_id, itinerary, direction, seq, stop_id)
         VALUES ('crtm-metro', '4__3___', 'I1', 1, 1, 'par_4_1')",
        [],
    )
    .unwrap();
    let err = planner::plan(
        &conn,
        &place("crtm-metro", "par_4_1"),
        &place("crtm-metro", "par_4_3"),
        at(9, 0),
        false,
        5,
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("No hay trayectos en las próximas 2 horas"),
        "{err}"
    );
}

#[test]
fn metro_lines_without_timetables_do_not_show_when_planning_cercanias() {
    let line3 = "4__3___,A,3,Villaverde Alto - Moncloa,1,FFE114\n";
    let (_d, conn) = setup(&[
        ("crtm-metro", metro_with(line3, &[])),
        ("renfe-cercanias", cercanias()),
    ]);
    conn.execute(
        "INSERT INTO line_itineraries(feed, route_id, itinerary, direction, seq, stop_id)
         VALUES ('crtm-metro', '4__3___', 'I1', 1, 1, 'par_4_1')",
        [],
    )
    .unwrap();
    let atocha = planner::search_places(&conn, "atocha", 5)
        .unwrap()
        .remove(0);
    let sol = planner::search_places(&conn, "sol", 5).unwrap().remove(0);
    let got = planner::plan_with(
        &conn,
        &atocha.place,
        &sol.place,
        at(7, 55),
        false,
        5,
        planner::PlanNetwork::Cercanias,
    )
    .unwrap();
    assert!(got[0].notices.is_empty(), "{:?}", got[0].notices);
}

#[test]
fn no_journey_through_a_line_without_timetables_says_why() {
    let line3 = "4__3___,A,3,Villaverde Alto - Moncloa,1,FFE114\n";
    let (_d, conn) = setup(&[("crtm-metro", metro_with(line3, &[]))]);
    // Villaverde Alto: solo pasa la línea 3, que no tiene viajes.
    conn.execute_batch(
        "INSERT INTO stops(feed, stop_id, name, norm, lat, lon, parent, location_type)
         VALUES ('crtm-metro', 'par_4_9', 'Villaverde Alto', 'villaverde alto', 40.34, -3.71, NULL, 1),
                ('crtm-metro', '4_9', 'Villaverde Alto', 'villaverde alto', 40.34, -3.71, 'par_4_9', 0);
         INSERT INTO line_itineraries(feed, route_id, itinerary, direction, seq, stop_id)
         VALUES ('crtm-metro', '4__3___', 'I1', 1, 1, 'par_4_9');",
    )
    .unwrap();
    let err = planner::plan(
        &conn,
        &place("crtm-metro", "par_4_9"),
        &place("crtm-metro", "par_4_1"),
        at(7, 55),
        false,
        5,
    )
    .unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("línea 3") && msg.contains("CRTM") && msg.contains("tiempo real"),
        "{msg}"
    );
}

/// Autobuses con paradas de cruce («Sol - Sevilla») junto a otras de la calle cruzada.
fn emt_crossings() -> Vec<u8> {
    zip_of(&[
        ("agency.txt", AGENCY),
        ("calendar.txt", CAL),
        (
            "stops.txt",
            "stop_id,stop_name,stop_lat,stop_lon\n\
             200,Sol - Sevilla,40.4170,-3.7030\n201,Sevilla,40.4172,-3.7020\n202,Callao,40.4200,-3.7060\n",
        ),
        (
            "routes.txt",
            "route_id,agency_id,route_short_name,route_long_name,route_type\n5,A,5,Sol - Callao,3\n",
        ),
        ("trips.txt", "route_id,service_id,trip_id\n5,S,B5\n"),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             B5,08:00:00,08:00:00,200,1\nB5,08:02:00,08:02:00,201,2\nB5,08:05:00,08:05:00,202,3\n",
        ),
    ])
}

#[test]
fn a_crossing_stop_keeps_its_name_and_not_the_cross_street() {
    use egtrans_core::planner::PlanNetwork;
    let (_d, conn) = setup(&[("emt-madrid", emt_crossings())]);
    let hits = planner::search_places_in(&conn, "sol", 5, PlanNetwork::Bus).unwrap();
    assert_eq!(hits[0].name, "Sol - Sevilla", "{hits:?}");
    assert!(
        !stops_of(&hits[0].place).contains(&("emt-madrid".into(), "201".into())),
        "«Sevilla» es otra parada: {hits:?}"
    );
}

#[test]
fn a_place_still_works_if_one_of_its_networks_is_gone() {
    let (_d, conn) = madrid();
    let mut sol = planner::search_places(&conn, "sol", 10).unwrap().remove(0);
    sol.place.stops.push(planner::PlaceStop {
        feed_id: "emt-valencia".into(),
        stop_id: "borrada".into(),
    });
    assert!(!planner::resolve(&conn, &sol.place).unwrap().is_empty());
}
