//! Regresiones encontradas con datos reales del Metro de Madrid (CRTM).

use std::io::{Cursor, Write};

use egtrans_core::{
    db,
    import::import_zip,
    queries,
    timeutil::{Date, local_epoch},
};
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

/// Como el GTFS real del CRTM: calendario caducado el 27/05/2026 con un horario
/// de lunes a jueves (N), otro de viernes (V) y otro de domingo y festivos (D)
/// que `calendar_dates` añade también en jueves y viernes festivos. La estación
/// de Carabanchel tiene su andén sin `parent_station`.
fn crtm_like() -> Vec<u8> {
    zip_of(&[
        (
            "agency.txt",
            "agency_id,agency_name,agency_url,agency_timezone\nM,Metro,https://x,Europe/Madrid\n",
        ),
        (
            "stops.txt",
            "stop_id,stop_name,stop_lat,stop_lon,location_type,parent_station\n\
             EA,Alameda de Osuna,40.4570,-3.5870,1,\n\
             pA,Alameda de Osuna,40.4570,-3.5870,0,EA\n\
             E9,Carabanchel,40.3880,-3.7440,1,\n\
             p9,Carabanchel,40.3881,-3.7441,0,\n\
             EC,Casa de Campo,40.4040,-3.7610,1,\n\
             pC,Casa de Campo,40.4040,-3.7610,0,EC\n",
        ),
        (
            "routes.txt",
            "route_id,route_short_name,route_long_name,route_type,route_color\n\
             L5,5,Alameda de Osuna - Casa de Campo,1,96C11F\n",
        ),
        (
            "trips.txt",
            "route_id,service_id,trip_id,trip_headsign\n\
             L5,N,n5,Casa de Campo\nL5,V,v5,Casa de Campo\nL5,D,d5,Casa de Campo\n",
        ),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             n5,00:00:00,00:00:00,pA,1\nn5,00:30:00,00:30:00,p9,2\nn5,00:40:00,00:40:00,pC,3\n\
             v5,00:00:00,00:00:00,pA,1\nv5,00:30:00,00:30:00,p9,2\nv5,00:40:00,00:40:00,pC,3\n\
             d5,00:00:00,00:00:00,pA,1\nd5,00:30:00,00:30:00,p9,2\nd5,00:40:00,00:40:00,pC,3\n",
        ),
        (
            "frequencies.txt",
            "trip_id,start_time,end_time,headway_secs\n\
             n5,00:00:00,02:00:00,900\nv5,00:00:00,02:00:00,900\nd5,00:00:00,02:00:00,600\n",
        ),
        (
            "calendar.txt",
            "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\n\
             N,1,1,1,1,0,0,0,20250527,20260527\n\
             V,0,0,0,0,1,0,0,20250527,20260527\n\
             D,0,0,0,0,0,0,1,20250527,20260527\n",
        ),
        (
            "calendar_dates.txt",
            // Festivos en jueves (01/05/2025) y en viernes (15/08 y 12/12/2025).
            "service_id,date,exception_type\n\
             N,20250501,2\nD,20250501,1\n\
             V,20250815,2\nD,20250815,1\n\
             V,20251212,2\nD,20251212,1\n",
        ),
    ])
}

/// Viernes 11/12/2026, la noche de las capturas.
fn friday() -> Date {
    Date::new(2026, 12, 11).unwrap()
}

fn setup() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open(&dir.path().join("t.sqlite")).unwrap();
    let stats = import_zip(
        &mut conn,
        "crtm-metro",
        Cursor::new(crtm_like()),
        friday(),
        2,
        &|_: &str, _: u64, _: u64| {},
    )
    .unwrap();
    assert!(stats.approximate_calendar);
    (dir, conn)
}

#[test]
fn station_with_orphan_platform_has_departures() {
    let (_d, conn) = setup();
    let now = local_epoch(friday(), 1, 0);
    let deps = queries::departures(&conn, "crtm-metro", "E9", now, 10, 3600, None).unwrap();
    assert!(
        !deps.is_empty(),
        "la estación debe ver los trenes de su andén"
    );
    let info = queries::get_stop(&conn, "crtm-metro", "E9").unwrap();
    assert_eq!(info.lines, vec!["5".to_string()]);
}

#[test]
fn approximate_calendar_uses_the_usual_service_of_each_weekday() {
    let (_d, conn) = setup();
    let now = local_epoch(friday(), 1, 0);
    let deps = queries::departures(&conn, "crtm-metro", "p9", now, 20, 3600, None).unwrap();
    assert!(!deps.is_empty());
    let headways: Vec<_> = deps.iter().map(|d| d.headway_secs).collect();
    assert!(
        headways.iter().all(|h| *h == Some(900)),
        "un viernes normal no circula el horario de festivo: {headways:?}"
    );
    // 01:00, 01:15, 01:30, 01:45 y 02:00 (el de las 01:30 de la cabecera).
    assert_eq!(deps.len(), 5);
}

#[test]
fn approximate_calendar_still_runs_sunday_service_on_sundays() {
    let (_d, conn) = setup();
    let sunday = Date::new(2026, 12, 13).unwrap();
    let now = local_epoch(sunday, 1, 0);
    let deps = queries::departures(&conn, "crtm-metro", "p9", now, 20, 3600, None).unwrap();
    assert!(!deps.is_empty());
    assert!(deps.iter().all(|d| d.headway_secs == Some(600)));
}

fn import(feed: &str, files: &[(&str, &str)]) -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open(&dir.path().join("t.sqlite")).unwrap();
    import_zip(
        &mut conn,
        feed,
        Cursor::new(zip_of(files)),
        friday(),
        2,
        &|_: &str, _: u64, _: u64| {},
    )
    .unwrap();
    (dir, conn)
}

const AGENCY: (&str, &str) = (
    "agency.txt",
    "agency_id,agency_name,agency_url,agency_timezone\nA,A,https://x,Europe/Madrid\n",
);
const EVERY_DAY: (&str, &str) = (
    "calendar.txt",
    "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\n\
     S,1,1,1,1,1,1,1,20260101,20271231\n",
);

/// Metro 6: los dos sentidos de la circular llevan el mismo destino («Laguna»).
#[test]
fn circular_line_shows_the_direction_of_each_train() {
    let (_d, conn) = import(
        "crtm-metro",
        &[
            AGENCY,
            EVERY_DAY,
            (
                "stops.txt",
                "stop_id,stop_name,stop_lat,stop_lon\n\
                 L,Laguna,40.399,-3.744\nO,Oporto,40.389,-3.731\nU,Usera,40.387,-3.706\n",
            ),
            (
                "routes.txt",
                "route_id,route_short_name,route_long_name,route_type\nR6,6,Circular,1\n",
            ),
            (
                "trips.txt",
                "route_id,service_id,trip_id,trip_headsign\nR6,S,c1,Laguna\nR6,S,c2,Laguna\n",
            ),
            (
                "stop_times.txt",
                "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
                 c1,00:00:00,00:00:00,L,1\nc1,00:05:00,00:05:00,O,2\nc1,00:10:00,00:10:00,U,3\nc1,00:20:00,00:20:00,L,4\n\
                 c2,00:00:00,00:00:00,L,1\nc2,00:10:00,00:10:00,U,2\nc2,00:15:00,00:15:00,O,3\nc2,00:20:00,00:20:00,L,4\n",
            ),
            (
                "frequencies.txt",
                "trip_id,start_time,end_time,headway_secs\n\
                 c1,08:00:00,09:00:00,600\nc2,08:00:00,09:00:00,600\n",
            ),
        ],
    );
    let now = local_epoch(friday(), 8, 0);
    let mut at_oporto: Vec<String> =
        queries::departures(&conn, "crtm-metro", "O", now, 20, 1800, None)
            .unwrap()
            .into_iter()
            .map(|d| d.headsign)
            .collect();
    at_oporto.sort();
    at_oporto.dedup();
    assert_eq!(at_oporto, vec!["Circular → Laguna", "Circular → Usera"]);
    // En la cabecera salen los dos sentidos a la vez: no se pierde ninguno.
    let at_laguna = queries::departures(&conn, "crtm-metro", "L", now, 2, 60, None).unwrap();
    assert_eq!(at_laguna.len(), 2);
}

/// Renfe publica a veces el mismo tren dos veces: el recorrido completo y un
/// tramo desde una estación intermedia, con el mismo número y horario.
#[test]
fn same_train_published_twice_is_shown_once() {
    let (_d, conn) = import(
        "renfe-ld",
        &[
            AGENCY,
            EVERY_DAY,
            (
                "stops.txt",
                "stop_id,stop_name,stop_lat,stop_lon\n\
                 V,Vigo,42.23,-8.71\nO,Ourense,42.35,-7.86\nM,Madrid,40.47,-3.68\n",
            ),
            (
                "routes.txt",
                "route_id,route_short_name,route_long_name,route_type\nAV,AVE,AVE,2\n",
            ),
            (
                "trips.txt",
                "route_id,service_id,trip_id,trip_headsign,trip_short_name\n\
                 AV,S,t1,Madrid,04154\nAV,S,t2,Madrid,04154\n",
            ),
            (
                "stop_times.txt",
                "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
                 t1,05:30:00,05:30:00,V,1\nt1,06:24:00,06:24:00,O,2\nt1,09:00:00,09:00:00,M,3\n\
                 t2,06:24:00,06:24:00,O,1\nt2,09:00:00,09:00:00,M,2\n",
            ),
        ],
    );
    let now = local_epoch(friday(), 6, 0);
    let deps = queries::departures(&conn, "renfe-ld", "O", now, 20, 3600, None).unwrap();
    assert_eq!(deps.len(), 1, "{deps:?}");
    assert_eq!(deps[0].train_number.as_deref(), Some("4154"));
}

/// EMT Madrid: cada autobús es un viaje con su hora real y `frequencies.txt`
/// solo describe el intervalo de la franja. No se deben inventar autobuses.
#[test]
fn informative_frequencies_do_not_multiply_buses() {
    let (_d, conn) = import(
        "emt-madrid",
        &[
            AGENCY,
            EVERY_DAY,
            (
                "stops.txt",
                "stop_id,stop_name,stop_lat,stop_lon\n1,Moncloa,40.43,-3.71\n2,Aravaca,40.45,-3.78\n",
            ),
            (
                "routes.txt",
                "route_id,route_short_name,route_long_name,route_type\n161,161,Moncloa - Aravaca,3\n",
            ),
            (
                "trips.txt",
                "route_id,service_id,trip_id,trip_headsign\n\
                 161,S,a,Aravaca\n161,S,b,Aravaca\n161,S,c,Aravaca\n",
            ),
            (
                "stop_times.txt",
                "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
                 a,08:01:00,08:01:00,1,1\na,08:30:00,08:30:00,2,2\n\
                 b,08:08:00,08:08:00,1,1\nb,08:37:00,08:37:00,2,2\n\
                 c,08:15:00,08:15:00,1,1\nc,08:44:00,08:44:00,2,2\n",
            ),
            (
                "frequencies.txt",
                "trip_id,start_time,end_time,headway_secs\n\
                 a,8:00:00,8:59:59,420\nb,8:00:00,8:59:59,420\nc,8:00:00,8:59:59,420\n",
            ),
        ],
    );
    let now = local_epoch(friday(), 8, 0);
    let deps = queries::departures(&conn, "emt-madrid", "1", now, 50, 3600, None).unwrap();
    let times: Vec<i64> = deps.iter().map(|d| (d.scheduled - now) / 60).collect();
    assert_eq!(times, vec![1, 8, 15]);
}

/// Interurbanos del CRTM: miles de viajes con todas las paradas a la 01:00 y
/// la hora real de salida solo en el identificador del viaje.
#[test]
fn trips_with_placeholder_times_are_rebuilt_or_limited_to_the_origin() {
    let (_d, conn) = import(
        "crtm-interurbanos",
        &[
            AGENCY,
            EVERY_DAY,
            (
                "stops.txt",
                "stop_id,stop_name,stop_lat,stop_lon\n\
                 a,Origen,40.40,-3.60\nb,Medio,40.41,-3.61\nc,Final,40.42,-3.62\nx,Otra,40.43,-3.63\n",
            ),
            (
                "routes.txt",
                "route_id,route_short_name,route_long_name,route_type\nR,350A,Línea,3\nQ,350B,Línea,3\n",
            ),
            (
                "trips.txt",
                "route_id,service_id,trip_id,trip_headsign\n\
                 R,S,bueno_08:00:00_,Final\nR,S,malo_09:35:00_,Final\nQ,S,solo_10:15:00_,Otra\n",
            ),
            (
                "stop_times.txt",
                "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
                 bueno_08:00:00_,08:00:00,08:00:00,a,1\nbueno_08:00:00_,08:10:00,08:10:00,b,2\nbueno_08:00:00_,08:25:00,08:25:00,c,3\n\
                 malo_09:35:00_,01:00:00,01:00:00,a,1\nmalo_09:35:00_,01:00:00,01:00:00,b,2\nmalo_09:35:00_,01:00:00,01:00:00,c,3\n\
                 solo_10:15:00_,01:00:01,01:00:01,a,1\nsolo_10:15:00_,01:00:01,01:00:01,b,2\nsolo_10:15:00_,01:00:01,01:00:01,x,3\n",
            ),
        ],
    );
    let feed = "crtm-interurbanos";
    let hm = |d: &egtrans_core::model::Departure| {
        let s = d.scheduled - local_epoch(friday(), 0, 0);
        (s / 3600, s % 3600 / 60)
    };
    // Nada a la 01:00.
    let night = queries::departures(
        &conn,
        feed,
        "a",
        local_epoch(friday(), 0, 30),
        20,
        3600,
        None,
    )
    .unwrap();
    assert!(night.is_empty(), "{night:?}");
    // El viaje malo con hermano bueno recupera sus horas: 09:35 en a, 09:45 en b.
    let at_b = queries::departures(
        &conn,
        feed,
        "b",
        local_epoch(friday(), 9, 0),
        20,
        3600,
        None,
    )
    .unwrap();
    assert_eq!(at_b.iter().map(hm).collect::<Vec<_>>(), vec![(9, 45)]);
    // El que no tiene hermano: solo la salida de cabecera, a su hora real.
    let at_a = queries::departures(
        &conn,
        feed,
        "a",
        local_epoch(friday(), 10, 0),
        20,
        3600,
        None,
    )
    .unwrap();
    assert_eq!(at_a.iter().map(hm).collect::<Vec<_>>(), vec![(10, 15)]);
    let at_b = queries::departures(
        &conn,
        feed,
        "b",
        local_epoch(friday(), 10, 0),
        20,
        3600,
        None,
    )
    .unwrap();
    assert!(at_b.is_empty(), "{at_b:?}");
    let trip = queries::trip_details(
        &conn,
        feed,
        "solo_10:15:00_",
        Some(20261211),
        local_epoch(friday(), 10, 0),
        None,
    )
    .unwrap();
    let known: Vec<bool> = trip.stops.iter().map(|s| s.time_known).collect();
    assert_eq!(known, vec![true, false, false]);
}

/// Renfe cambia la fecha del final de los trip_id de AVE y larga distancia en
/// cada versión del horario: el tiempo real de hoy no coincidía con el horario
/// descargado ayer y ningún tren tenía origen, destino ni detalle.
#[test]
fn live_long_distance_trains_match_yesterdays_timetable() {
    let (_d, conn) = import(
        "renfe-ld",
        &[
            AGENCY,
            EVERY_DAY,
            (
                "stops.txt",
                "stop_id,stop_name,stop_lat,stop_lon\n\
                 71801,Barcelona-Sants,41.379,2.140\n04040,Zaragoza Delicias,41.658,-0.911\n60000,Madrid-Puerta de Atocha,40.406,-3.689\n",
            ),
            (
                "routes.txt",
                "route_id,route_short_name,route_long_name,route_type\nAV,AVE,AVE,2\n",
            ),
            (
                "trips.txt",
                "route_id,service_id,trip_id,trip_headsign,trip_short_name\n\
                 AV,S,0306212026-12-09,,03062\nAV,S,0306222026-12-09,,03062\n",
            ),
            (
                "stop_times.txt",
                "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
                 0306212026-12-09,06:25:00,06:25:00,71801,1\n0306212026-12-09,07:37:00,07:39:00,04040,2\n0306212026-12-09,09:40:00,09:40:00,60000,3\n\
                 0306222026-12-09,07:37:00,07:39:00,04040,1\n0306222026-12-09,09:40:00,09:40:00,60000,2\n",
            ),
        ],
    );
    let json = r#"{"header":{"timestamp":"0"},"entity":[
      {"id":"VP_1","vehicle":{"trip":{"tripId":"0306212026-12-10"},"position":{"latitude":41.52,"longitude":-0.18},"stopId":"04040","vehicle":{"id":"03062","label":"03062"}}},
      {"id":"VP_2","vehicle":{"trip":{"tripId":"0306222026-12-10"},"position":{"latitude":41.52,"longitude":-0.18},"stopId":"04040","vehicle":{"id":"03062","label":"03062"}}},
      {"id":"TU_1","tripUpdate":{"trip":{"tripId":"0306212026-12-10"},"stopTimeUpdate":[{"arrival":{"delay":540},"stopId":"04040"}],"delay":540}}
    ]}"#;
    let mut snap = egtrans_core::realtime::RtSnapshot::default();
    snap.merge(egtrans_core::realtime::parse(json).unwrap());
    let now = local_epoch(friday(), 7, 24);
    queries::match_static_trips(&conn, "renfe-ld", &mut snap, now).unwrap();
    let trains = queries::live_trains(
        &conn,
        egtrans_core::model::RailNetwork::LargaDistancia,
        &snap,
    )
    .unwrap();
    assert_eq!(
        trains.len(),
        1,
        "un tren, aunque Renfe lo publique dos veces"
    );
    let t = &trains[0];
    assert!(t.has_schedule);
    assert_eq!(t.trip_id, "0306212026-12-09");
    assert_eq!(t.origin.as_deref(), Some("Barcelona-Sants"));
    assert_eq!(t.destination.as_deref(), Some("Madrid-Puerta de Atocha"));
    assert_eq!(t.delay_secs, Some(540));
}
