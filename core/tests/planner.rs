//! Planificador: lugares agrupados, horarios del día y trayectos combinados.

use std::io::{Cursor, Write};

use egtrans_core::planner::{self, PlaceRef, PlaceStop};
use egtrans_core::{db, import, timeutil::Date};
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
                   S,1,1,1,1,1,1,1,20260101,20271231\n";

/// Metro de Madrid: Sol y Atocha Renfe con andenes, y Pacífico suelta.
fn metro() -> Vec<u8> {
    zip_of(&[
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
        (
            "routes.txt",
            "route_id,agency_id,route_short_name,route_long_name,route_type,route_color\n\
             4__1___,A,1,Pinar de Chamartín - Valdecarros,1,38A3DC\n",
        ),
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
    ])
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
    let sol = planner::search_places(&conn, "sol", 10).unwrap();
    assert!(sol[0].place.stops.iter().all(|s| s.feed_id != "emt-madrid"));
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
