//! Líneas: paradas por sentido (también en líneas circulares) y transbordos.

use std::io::{Cursor, Write};

use egtrans_core::itineraries::{self, ItineraryStop, StationInfo};
use egtrans_core::{db, import::import_zip, lines, queries, timeutil::Date};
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

const CAL: &str = "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\n\
                   S,1,1,1,1,1,1,1,20260101,20271231\n";

fn metro() -> Vec<u8> {
    zip_of(&[
        (
            "agency.txt",
            "agency_id,agency_name,agency_url,agency_timezone\nM,Metro,https://x,Europe/Madrid\n",
        ),
        (
            "stops.txt",
            // La línea 1 en Pacífico no cuelga de la estación (como en el feed real del CRTM).
            "stop_id,stop_name,stop_lat,stop_lon,location_type,parent_station\n\
             E1,Laguna,40.3990,-3.7440,1,\n\
             p1,Laguna,40.3990,-3.7440,0,E1\n\
             E2,Pacifico,40.4010,-3.6750,1,\n\
             p2,Pacifico,40.4010,-3.6750,0,E2\n\
             q2,Pacifico,40.4012,-3.6748,0,\n\
             E3,Oporto,40.3880,-3.7310,1,\n\
             p3,Oporto,40.3880,-3.7310,0,E3\n\
             z,Sol,40.4168,-3.7035,0,\n\
             est_90_58,PUERTA DEL SOL,40.4169,-3.7036,1,\n\
             par_4_48,SOL,40.4168,-3.7035,0,est_90_58\n\
             par_4_12,SOL,40.4168,-3.7034,0,est_90_58\n\
             par_4_43,LEGAZPI,40.3912,-3.6951,0,\n\
             est_4_43,LEGAZPI,40.3912,-3.6951,1,\n",
        ),
        (
            "routes.txt",
            "route_id,route_short_name,route_long_name,route_type,route_color\n\
             L6,6,Circular,1,999999\n\
             L1,1,Pinar - Valdecarros,1,2DBEF0\n\
             L3,3,Villaverde Alto - Moncloa,1,FFD000\n",
        ),
        (
            "trips.txt",
            "route_id,service_id,trip_id\nL6,S,horario1\nL6,S,horario2\nL6,S,anti1\nL1,S,uno\n",
        ),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             horario1,08:00:00,08:00:00,p1,1\nhorario1,08:05:00,08:05:00,p2,2\nhorario1,08:10:00,08:10:00,p3,3\nhorario1,08:15:00,08:15:00,p1,4\n\
             horario2,09:00:00,09:00:00,p1,1\nhorario2,09:05:00,09:05:00,p2,2\nhorario2,09:10:00,09:10:00,p3,3\nhorario2,09:15:00,09:15:00,p1,4\n\
             anti1,08:00:00,08:00:00,p1,1\nanti1,08:05:00,08:05:00,p3,2\nanti1,08:10:00,08:10:00,p2,3\nanti1,08:15:00,08:15:00,p1,4\n\
             uno,08:00:00,08:00:00,q2,1\nuno,08:06:00,08:06:00,z,2\n",
        ),
        ("calendar.txt", CAL),
    ])
}

fn cercanias() -> Vec<u8> {
    zip_of(&[
        (
            "agency.txt",
            "agency_id,agency_name,agency_url,agency_timezone\nR,Renfe,https://x,Europe/Madrid\n",
        ),
        (
            "stops.txt",
            "stop_id,stop_name,stop_lat,stop_lon\n18000,Madrid-Pacífico,40.4015,-3.6755\n35012,Humanes,40.2500,-3.8300\n",
        ),
        (
            "routes.txt",
            "route_id,route_short_name,route_type,route_color\n10T0009C5,C5,2,F2A900\n10T0010C5,C5,2,F2A900\n",
        ),
        (
            "trips.txt",
            "route_id,service_id,trip_id\n10T0009C5,S,ida\n10T0010C5,S,vuelta\n",
        ),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             ida,08:00:00,08:00:00,18000,1\nida,08:30:00,08:30:00,35012,2\n\
             vuelta,09:00:00,09:00:00,35012,1\nvuelta,09:30:00,09:30:00,18000,2\n",
        ),
        ("calendar.txt", CAL),
    ])
}

fn setup() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open(&dir.path().join("t.sqlite")).unwrap();
    let today = Date::new(2026, 12, 10).unwrap();
    let quiet = |_: &str, _: u64, _: u64| {};
    import_zip(
        &mut conn,
        "crtm-metro",
        Cursor::new(metro()),
        today,
        3,
        &quiet,
    )
    .unwrap();
    import_zip(
        &mut conn,
        "renfe-cercanias",
        Cursor::new(cercanias()),
        today,
        3,
        &quiet,
    )
    .unwrap();
    (dir, conn)
}

#[test]
fn lists_lines_including_those_without_schedule() {
    let (_d, conn) = setup();
    let ls = lines::lines(&conn, "crtm-metro").unwrap();
    let names: Vec<&str> = ls.iter().map(|l| l.short_name.as_str()).collect();
    assert_eq!(names, ["1", "3", "6"]);
    assert!(
        !ls[1].has_schedule,
        "la línea 3 no tiene horarios en la fuente"
    );
    assert!(ls[0].has_schedule && ls[2].has_schedule);
    assert!(
        lines::line_details(&conn, "crtm-metro", "L3")
            .unwrap()
            .patterns
            .is_empty()
    );
}

#[test]
fn cercanias_merges_both_directions_by_nucleo() {
    let (_d, conn) = setup();
    let ls = lines::lines(&conn, "renfe-cercanias").unwrap();
    assert_eq!(ls.len(), 1);
    assert_eq!(
        (ls[0].line_id.as_str(), ls[0].section.as_str()),
        ("10|C5", "Madrid")
    );
    let d = lines::line_details(&conn, "renfe-cercanias", "10|C5").unwrap();
    let dirs: Vec<(&str, &str)> = d
        .patterns
        .iter()
        .map(|p| (p.origin.as_str(), p.destination.as_str()))
        .collect();
    assert_eq!(dirs.len(), 2);
    assert!(
        dirs.contains(&("Madrid-Pacífico", "Humanes"))
            && dirs.contains(&("Humanes", "Madrid-Pacífico"))
    );
}

#[test]
fn circular_line_has_both_directions_and_transfers() {
    let (_d, conn) = setup();
    let d = lines::line_details(&conn, "crtm-metro", "L6").unwrap();
    assert_eq!(
        d.patterns.len(),
        2,
        "dos sentidos aunque empiecen y acaben en Laguna"
    );
    let main = &d.patterns[0];
    assert_eq!(
        (main.origin.as_str(), main.destination.as_str(), main.trips),
        ("Laguna", "Laguna", 2)
    );
    assert_eq!(main.via.as_deref(), Some("Pacifico"));
    assert_eq!(d.patterns[1].via.as_deref(), Some("Oporto"));

    let names: Vec<&str> = main.stops.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Laguna", "Pacifico", "Oporto", "Laguna"]);
    // Las paradas se dan como estación, válida para pedir salidas de todas sus líneas.
    assert_eq!(main.stops[1].stop_id, "E2");

    let pacifico: Vec<(&str, &str)> = main.stops[1]
        .transfers
        .iter()
        .map(|t| (t.feed_id.as_str(), t.short_name.as_str()))
        .collect();
    assert_eq!(pacifico, [("crtm-metro", "1"), ("renfe-cercanias", "C5")]);
    assert!(
        main.stops[0].transfers.is_empty(),
        "la propia línea no es transbordo"
    );
}

#[test]
fn orphan_platform_is_grouped_with_its_station() {
    let (_d, conn) = setup();
    let d = lines::line_details(&conn, "crtm-metro", "L1").unwrap();
    let first = &d.patterns[0].stops[0];
    assert_eq!(
        (first.stop_id.as_str(), first.name.as_str()),
        ("E2", "Pacifico")
    );
    assert!(first.transfers.iter().any(|t| t.short_name == "6"));
}

#[test]
fn delete_feed_clears_transfers() {
    let (_d, conn) = setup();
    db::delete_feed(&conn, "renfe-cercanias").unwrap();
    let d = lines::line_details(&conn, "crtm-metro", "L6").unwrap();
    assert!(
        d.patterns[0].stops[1]
            .transfers
            .iter()
            .all(|t| t.feed_id == "crtm-metro")
    );
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM stop_routes WHERE feed = 'renfe-cercanias'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn stop_search_ignores_filler_words_and_word_order() {
    let (_d, conn) = setup();
    let names = |q: &str| -> Vec<String> {
        queries::search_stops(&conn, q, 20)
            .unwrap()
            .into_iter()
            .map(|s| s.name)
            .collect()
    };
    assert!(names("la pacif").contains(&"Pacifico".to_string()));
    assert!(names("de opor").contains(&"Oporto".to_string()));
    assert!(names("sol pacifico").is_empty());
    // Como antes: un trozo de palabra también encuentra la parada.
    assert!(names("acifi").contains(&"Pacifico".to_string()));
}

#[test]
fn finds_lines_through_a_station() {
    let (_d, conn) = setup();
    let found = lines::lines_through_stops(&conn, "crtm-metro", "de pacif").unwrap();
    let mut ids: Vec<&str> = found.iter().map(|m| m.line_id.as_str()).collect();
    ids.sort();
    assert_eq!(ids, ["L1", "L6"]);
    assert!(found.iter().all(|m| m.stop_name == "Pacifico"));
    assert!(
        lines::lines_through_stops(&conn, "crtm-metro", "zzz")
            .unwrap()
            .is_empty()
    );
    assert!(
        lines::lines_through_stops(&conn, "crtm-metro", " ")
            .unwrap()
            .is_empty()
    );
}

/// Itinerario de la línea 3 tal como lo publica el CRTM (simplificado).
fn l3_itinerary() -> (Vec<ItineraryStop>, Vec<StationInfo>) {
    let stop = |it: &str, dir: i64, seq: i64, station: &str, name: &str| ItineraryStop {
        route_id: "L3".into(),
        itinerary: it.into(),
        direction: dir,
        seq,
        station: station.into(),
        name: name.into(),
    };
    let rows = vec![
        stop("L3_1", 1, 1, "4_349", "El Casar"),
        stop("L3_1", 1, 2, "4_43", "Legazpi"),
        stop("L3_1", 1, 3, "4_48", "Sol"),
        stop("L3_2", 2, 1, "4_48", "Sol"),
        stop("L3_2", 2, 2, "4_43", "Legazpi"),
        stop("L3_2", 2, 3, "4_349", "El Casar"),
    ];
    let stations = vec![StationInfo {
        station: "4_349".into(),
        name: "El Casar".into(),
        lat: 40.3185,
        lon: -3.7095,
    }];
    (rows, stations)
}

#[test]
fn line_without_trips_uses_crtm_itinerary() {
    let (_d, conn) = setup();
    assert_eq!(
        itineraries::routes_without_trips(&conn, "crtm-metro").unwrap(),
        ["L3"]
    );
    let (rows, stations) = l3_itinerary();
    assert_eq!(
        itineraries::missing_stations(&conn, "crtm-metro", &rows).unwrap(),
        ["4_349"],
        "El Casar no está en el GTFS"
    );
    itineraries::store(&conn, "crtm-metro", &rows, &stations).unwrap();

    let l3 = lines::lines(&conn, "crtm-metro")
        .unwrap()
        .into_iter()
        .find(|l| l.line_id == "L3")
        .unwrap();
    assert!(!l3.has_schedule && l3.has_itinerary);
    assert_eq!(l3.long_name.as_deref(), Some("El Casar - Sol"));

    let d = lines::line_details(&conn, "crtm-metro", "L3").unwrap();
    assert_eq!(d.patterns.len(), 2);
    let ida = &d.patterns[0];
    let names: Vec<&str> = ida.stops.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["El Casar", "Legazpi", "Puerta del Sol"]);
    assert_eq!(ida.trips, 0);
    let ids: Vec<&str> = ida.stops.iter().map(|s| s.stop_id.as_str()).collect();
    assert_eq!(ids, ["par_4_349", "est_4_43", "est_90_58"]);
    assert_eq!(ida.stops[0].lat, Some(40.3185));
    assert_eq!(
        (
            d.patterns[1].origin.as_str(),
            d.patterns[1].destination.as_str()
        ),
        ("Puerta del Sol", "El Casar")
    );

    // La línea 3 aparece como transbordo en Sol (línea 1) y en la búsqueda por estación.
    let l1 = lines::line_details(&conn, "crtm-metro", "L1").unwrap();
    let sol = l1.patterns[0].stops.last().unwrap();
    assert!(sol.transfers.iter().any(|t| t.short_name == "3"));
    let found = lines::lines_through_stops(&conn, "crtm-metro", "el casar").unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line_id, "L3");
}

#[test]
fn itinerary_survives_a_reimport_when_restored() {
    let (_d, mut conn) = setup();
    let (rows, stations) = l3_itinerary();
    itineraries::store(&conn, "crtm-metro", &rows, &stations).unwrap();
    let (saved_rows, saved_stations) = itineraries::load(&conn, "crtm-metro").unwrap();
    assert_eq!(saved_rows.len(), 6);

    let quiet = |_: &str, _: u64, _: u64| {};
    let today = Date::new(2026, 12, 10).unwrap();
    import_zip(
        &mut conn,
        "crtm-metro",
        Cursor::new(metro()),
        today,
        3,
        &quiet,
    )
    .unwrap();
    assert!(
        lines::line_details(&conn, "crtm-metro", "L3")
            .unwrap()
            .patterns
            .is_empty(),
        "la importación borra el itinerario con el feed"
    );
    itineraries::store(&conn, "crtm-metro", &saved_rows, &saved_stations).unwrap();
    let d = lines::line_details(&conn, "crtm-metro", "L3").unwrap();
    assert_eq!(d.patterns[0].stops[0].name, "El Casar");
}

#[test]
fn itinerary_never_replaces_real_trips() {
    let (_d, conn) = setup();
    let mut rows = l3_itinerary().0;
    for r in &mut rows {
        r.route_id = "L1".into();
    }
    itineraries::store(&conn, "crtm-metro", &rows, &[]).unwrap();
    let d = lines::line_details(&conn, "crtm-metro", "L1").unwrap();
    assert_eq!(d.patterns.len(), 1);
    assert_eq!(d.patterns[0].trips, 1);
}

fn crtm_answer(url: &str) -> egtrans_core::error::Result<serde_json::Value> {
    let row = |it: &str, dir: i64, seq: i64, st: &str, name: &str| {
        serde_json::json!({"attributes": {"IDFLINEA": "L3", "IDFITINERARIO": it, "SENTIDO": dir.to_string(),
            "NUMEROORDEN": seq, "IDFESTACION": st, "DENOMINACION": name, "FECHAFIN": null}})
    };
    if url.contains("/FeatureServer/5/") {
        assert!(
            url.contains("%27L3%27"),
            "solo se piden las líneas sin viajes"
        );
        Ok(serde_json::json!({"features": [
            row("L3_1", 1, 1, "4_349", "EL CASAR"), row("L3_1", 1, 2, "4_48", "SOL"),
            row("L3_2", 2, 1, "4_48", "SOL"), row("L3_2", 2, 2, "4_349", "EL CASAR"),
        ]}))
    } else {
        assert!(
            url.contains("%274_349%27"),
            "solo se piden las estaciones que faltan"
        );
        Ok(
            serde_json::json!({"features": [{"attributes": {"IDESTACION": "4_349",
            "DENOMINACION": "EL CASAR"}, "geometry": {"x": -3.7095, "y": 40.3185}}]}),
        )
    }
}

#[test]
fn refresh_downloads_itineraries_of_lines_without_trips() {
    let (_d, conn) = setup();
    let out = itineraries::refresh(&conn, "crtm-metro", Default::default(), &crtm_answer).unwrap();
    assert_eq!(out, itineraries::Refresh::Downloaded(4));
    let d = lines::line_details(&conn, "crtm-metro", "L3").unwrap();
    let names: Vec<&str> = d.patterns[0]
        .stops
        .iter()
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(names, ["El Casar", "Puerta del Sol"]);
    assert_eq!(d.patterns[0].stops[0].lat, Some(40.3185));
}

#[test]
fn refresh_keeps_previous_itinerary_when_offline() {
    let (_d, conn) = setup();
    let previous = l3_itinerary();
    let offline = |_: &str| -> egtrans_core::error::Result<serde_json::Value> {
        Err(egtrans_core::CoreError::Network {
            msg: "sin red".into(),
        })
    };
    let out = itineraries::refresh(&conn, "crtm-metro", previous, &offline).unwrap();
    assert_eq!(out, itineraries::Refresh::Restored);
    let d = lines::line_details(&conn, "crtm-metro", "L3").unwrap();
    assert_eq!(d.patterns[0].stops[0].name, "El Casar");
}

#[test]
fn refresh_skips_the_download_when_every_line_has_trips() {
    let (_d, conn) = setup();
    conn.execute(
        "DELETE FROM routes WHERE feed = 'crtm-metro' AND route_id = 'L3'",
        [],
    )
    .unwrap();
    let never = |_: &str| -> egtrans_core::error::Result<serde_json::Value> {
        panic!("no debe descargar nada")
    };
    let out = itineraries::refresh(&conn, "crtm-metro", Default::default(), &never).unwrap();
    assert_eq!(out, itineraries::Refresh::NotNeeded);
}

#[test]
fn interchange_station_asks_crtm_for_every_platform() {
    let (_d, conn) = setup();
    let codes = |id: &str| egtrans_core::crtm::station_codes(&conn, "crtm-metro", id).unwrap();
    // El CRTM no acepta los códigos de intercambiador (90_…) y cada andén puede dar
    // solo sus propias líneas (Avenida de América): se piden todos.
    assert_eq!(codes("est_90_58"), ["4_12", "4_48"]);
    assert_eq!(codes("est_4_43"), ["4_43"]);
    assert!(codes("E1").is_empty());
}

#[test]
fn reimport_keeps_the_itinerary_inside_its_own_transaction() {
    let (_d, mut conn) = setup();
    let (rows, stations) = l3_itinerary();
    itineraries::store(&conn, "crtm-metro", &rows, &stations).unwrap();
    let saved = itineraries::load(&conn, "crtm-metro").unwrap();
    let quiet = |_: &str, _: u64, _: u64| {};
    let today = Date::new(2026, 12, 10).unwrap();
    egtrans_core::import::import_zip_then(
        &mut conn,
        "crtm-metro",
        Cursor::new(metro()),
        today,
        3,
        &quiet,
        &|tx| itineraries::store_in(tx, "crtm-metro", &saved.0, &saved.1),
    )
    .unwrap();
    // Sin ventana en la que la línea se quede sin recorrido: llega con la importación.
    let d = lines::line_details(&conn, "crtm-metro", "L3").unwrap();
    assert_eq!(d.patterns[0].stops[0].name, "El Casar");
    assert_eq!(d.patterns[0].stops[0].lat, Some(40.3185));
}

#[test]
fn storing_nothing_keeps_the_saved_itinerary() {
    let (_d, conn) = setup();
    let (rows, stations) = l3_itinerary();
    itineraries::store(&conn, "crtm-metro", &rows, &stations).unwrap();
    itineraries::store(&conn, "crtm-metro", &[], &[]).unwrap();
    assert_eq!(
        lines::line_details(&conn, "crtm-metro", "L3")
            .unwrap()
            .patterns
            .len(),
        2,
        "guardar nada no borra el recorrido de otra línea"
    );
    itineraries::store(&conn, "crtm-metro", &rows, &stations).unwrap();
    let d = lines::line_details(&conn, "crtm-metro", "L3").unwrap();
    assert_eq!(d.patterns.len(), 2, "sin duplicados al guardar dos veces");
    assert_eq!(d.patterns[0].stops.len(), 3);
}

#[test]
fn refresh_skips_lines_that_already_have_an_itinerary() {
    let (_d, conn) = setup();
    let (rows, stations) = l3_itinerary();
    itineraries::store(&conn, "crtm-metro", &rows, &stations).unwrap();
    let never = |_: &str| -> egtrans_core::error::Result<serde_json::Value> {
        panic!("ya tiene recorrido: no debe descargar")
    };
    let out = itineraries::refresh(&conn, "crtm-metro", Default::default(), &never).unwrap();
    assert_eq!(out, itineraries::Refresh::NotNeeded);
}
