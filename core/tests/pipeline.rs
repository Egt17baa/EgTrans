//! Prueba de extremo a extremo: ZIP GTFS → SQLite → consultas + tiempo real.

use std::io::{Cursor, Write};

use egtrans_core::{
    StopStatus, db,
    import::import_zip,
    queries,
    realtime::{self, RtSnapshot},
    timeutil::{Date, local_epoch},
};
use zip::write::SimpleFileOptions;

fn gtfs_zip(calendar_end: &str) -> Vec<u8> {
    let files: Vec<(&str, String)> = vec![
        // BOM y espacios de relleno, como en los feeds reales.
        ("agency.txt", "\u{feff}agency_id,agency_name,agency_url,agency_timezone\nA,Test,https://x,Europe/Madrid\n".into()),
        (
            "stops.txt",
            "stop_id,stop_code,stop_name,stop_lat,stop_lon,location_type,parent_station\n\
             A,1,ATOCHA,40.406,-3.690,0,\n\
             B,2,Recoletos,40.423,-3.691,0,\n\
             C,3,Chamartín,40.472,-3.682,0,\n\
             EST,,Sol,40.416,-3.703,1,\n\
             X,10,Sol andén 1,40.4168,-3.7035,0,EST\n\
             Y,11,Gran Vía,40.420,-3.701,0,\n"
                .into(),
        ),
        (
            "routes.txt",
            "route_id,route_short_name,route_long_name,route_type,route_color\n\
             R1  ,C4  ,Parla   -Alcobendas  ,2,2C2A86\n\
             L1,1,Pinar - Valdecarros,1,2DBEF0\n"
                .into(),
        ),
        (
            "trips.txt",
            "route_id,service_id,trip_id,trip_headsign,trip_short_name\n\
             R1,S1,1043J21001C4,,\n\
             R1,S2,OTHERDAY,,\n\
             L1,S1,M1,VALDECARROS,\n\
             L1,S1,M2,VALDECARROS,\n"
                .into(),
        ),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             1043J21001C4,08:00:00,08:00:00,A,001\n\
             1043J21001C4,08:10:00,08:10:00,B,002\n\
             1043J21001C4,08:20:00,08:20:00,C,003\n\
             OTHERDAY,08:09:00,08:09:00,B,1\n\
             OTHERDAY,08:30:00,08:30:00,C,2\n\
             M1,00:00:00,00:00:00,X,0\n\
             M1,00:03:00,00:03:00,Y,1\n\
             M2,00:00:00,00:00:00,X,0\n\
             M2,00:03:00,00:03:00,Y,1\n"
                .into(),
        ),
        (
            "calendar.txt",
            format!(
                "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\n\
                 S1,1,1,1,1,1,1,1,20241201,{calendar_end}\n\
                 S2,0,0,0,0,0,0,0,20241201,{calendar_end}\n"
            ),
        ),
        ("calendar_dates.txt", "service_id,date,exception_type\nS1,20261211,2\n".into()),
        ("frequencies.txt", "trip_id,start_time,end_time,headway_secs\nM1,07:00:00,10:00:00,300\nM2,08:00:00,09:00:00,300\n".into()),
    ];
    let mut buf = Cursor::new(Vec::new());
    {
        let mut w = zip::ZipWriter::new(&mut buf);
        for (name, body) in files {
            w.start_file(
                name,
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
            )
            .unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        w.finish().unwrap();
    }
    buf.into_inner()
}

fn today() -> Date {
    Date::new(2026, 12, 10).unwrap()
}

fn at(h: i8, m: i8) -> i64 {
    local_epoch(today(), h, m)
}

fn setup(calendar_end: &str) -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open(&dir.path().join("t.sqlite")).unwrap();
    let stats = import_zip(
        &mut conn,
        "renfe-cercanias",
        Cursor::new(gtfs_zip(calendar_end)),
        today(),
        3,
        &|_: &str, _: u64, _: u64| {},
    )
    .unwrap();
    assert_eq!(stats.stops, 6);
    assert_eq!(stats.trips, 3, "OTHERDAY no circula y no se importa");
    (dir, conn)
}

#[test]
fn imports_and_searches() {
    let (_d, conn) = setup("20271231");
    let r = queries::search_stops(&conn, "chamartin", 10).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].name, "Chamartín");
    assert_eq!(r[0].lines, vec!["C4"]);
    // Las mayúsculas se convierten a formato título.
    let r = queries::search_stops(&conn, "Atocha", 10).unwrap();
    assert_eq!(r[0].name, "Atocha");
    // Los andenes hijos no aparecen; sí la estación padre.
    let r = queries::search_stops(&conn, "sol", 10).unwrap();
    assert_eq!(
        r.iter().map(|s| s.stop_id.as_str()).collect::<Vec<_>>(),
        vec!["EST"]
    );
    // Búsqueda por código de parada.
    assert_eq!(
        queries::search_stops(&conn, "11", 10).unwrap()[0].stop_id,
        "Y"
    );

    let near = queries::nearby_stops(&conn, 40.4065, -3.6905, 500.0, 5).unwrap();
    assert_eq!(near[0].stop_id, "A");
    assert!(near[0].distance_m.unwrap() < 100.0);
}

#[test]
fn scheduled_departures_and_terminus() {
    let (_d, conn) = setup("20271231");
    let deps =
        queries::departures(&conn, "renfe-cercanias", "B", at(8, 5), 10, 3600, None).unwrap();
    assert_eq!(deps.len(), 1);
    let d = &deps[0];
    assert_eq!(d.line, "C4");
    assert_eq!(d.line_name.as_deref(), Some("Parla - Alcobendas"));
    assert_eq!(
        d.headsign, "Chamartín",
        "sin headsign se usa la última parada"
    );
    assert_eq!(d.train_number.as_deref(), Some("21001"));
    assert_eq!(d.scheduled, at(8, 10));
    assert!(!d.realtime);
    // En la parada final no hay salidas.
    assert!(
        queries::departures(&conn, "renfe-cercanias", "C", at(8, 5), 10, 3600, None)
            .unwrap()
            .is_empty()
    );
    // Excepción del calendario: el día 11 no circula.
    let next_day = local_epoch(Date::new(2026, 12, 11).unwrap(), 8, 5);
    assert!(
        queries::departures(&conn, "renfe-cercanias", "B", next_day, 10, 3600, None)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn frequency_departures_via_parent_station() {
    let (_d, conn) = setup("20271231");
    let deps =
        queries::departures(&conn, "renfe-cercanias", "EST", at(8, 2), 3, 3600, None).unwrap();
    let times: Vec<i64> = deps.iter().map(|d| d.scheduled).collect();
    assert_eq!(times, vec![at(8, 5), at(8, 10), at(8, 15)]);
    assert!(
        deps.iter()
            .all(|d| d.headway_secs == Some(300) && d.headsign == "Valdecarros")
    );
}

#[test]
fn realtime_delay_and_platform() {
    let (_d, conn) = setup("20271231");
    let mut rt = RtSnapshot::default();
    rt.merge(
        realtime::parse(
            r#"{"entity":[{"id":"1","tripUpdate":{"trip":{"tripId":"1043J21001C4"},"delay":600}},
               {"id":"2","vehicle":{"trip":{"tripId":"1043J21001C4"},"position":{"latitude":40.4,"longitude":-3.69},
                "currentStatus":"STOPPED_AT","stopId":"A","vehicle":{"id":"21001","label":"C4-21001-PLATF.(3)"}}}]}"#,
        )
        .unwrap(),
    );
    // A las 08:05 el tren programado a las 08:00 aún no ha salido (10 min de retraso).
    let deps =
        queries::departures(&conn, "renfe-cercanias", "A", at(8, 5), 10, 3600, Some(&rt)).unwrap();
    assert_eq!(deps.len(), 1);
    assert_eq!(deps[0].estimated, Some(at(8, 10)));
    assert_eq!(deps[0].delay_secs, Some(600));
    assert_eq!(deps[0].platform.as_deref(), Some("3"));
    assert!(deps[0].realtime);

    let trip = queries::trip_details(
        &conn,
        "renfe-cercanias",
        "1043J21001C4",
        None,
        at(8, 5),
        Some(&rt),
    )
    .unwrap();
    assert_eq!(trip.service_date, 20261210);
    let st: Vec<StopStatus> = trip.stops.iter().map(|s| s.status).collect();
    assert_eq!(
        st,
        vec![
            StopStatus::AtStop,
            StopStatus::Upcoming,
            StopStatus::Upcoming
        ]
    );
    assert_eq!(trip.stops[2].estimated_arrival, Some(at(8, 30)));
    assert!(trip.vehicle.is_some());

    let live = queries::live_trains(&conn, egtrans_core::RailNetwork::Cercanias, &rt).unwrap();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].line, "C4");
    assert_eq!(live[0].origin.as_deref(), Some("Atocha"));
    assert_eq!(live[0].destination.as_deref(), Some("Chamartín"));
    assert_eq!(live[0].stop_name.as_deref(), Some("Atocha"));
    assert!(live[0].has_schedule);
}

#[test]
fn trip_progress_without_realtime() {
    let (_d, conn) = setup("20271231");
    let trip = queries::trip_details(
        &conn,
        "renfe-cercanias",
        "1043J21001C4",
        None,
        at(8, 5),
        None,
    )
    .unwrap();
    let st: Vec<StopStatus> = trip.stops.iter().map(|s| s.status).collect();
    assert_eq!(
        st,
        vec![StopStatus::Passed, StopStatus::Next, StopStatus::Upcoming]
    );
}

#[test]
fn expired_feed_uses_weekday_approximation() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open(&dir.path().join("t.sqlite")).unwrap();
    let stats = import_zip(
        &mut conn,
        "crtm-metro",
        Cursor::new(gtfs_zip("20250527")),
        today(),
        2,
        &|_: &str, _: u64, _: u64| {},
    )
    .unwrap();
    assert!(stats.approximate_calendar);
    let deps = queries::departures(&conn, "crtm-metro", "B", at(8, 5), 10, 3600, None).unwrap();
    assert_eq!(deps.len(), 1);
}

#[test]
fn reimport_replaces_previous_data() {
    let (dir, mut conn) = setup("20271231");
    import_zip(
        &mut conn,
        "renfe-cercanias",
        Cursor::new(gtfs_zip("20271231")),
        today(),
        3,
        &|_: &str, _: u64, _: u64| {},
    )
    .unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM stops", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 6);
    drop(dir);
}

/// Tamaño en disco de la base y su diario WAL.
fn disk_size(dir: &std::path::Path) -> u64 {
    ["t.sqlite", "t.sqlite-wal"]
        .iter()
        .filter_map(|f| std::fs::metadata(dir.join(f)).ok())
        .map(|m| m.len())
        .sum()
}

#[test]
fn deleted_data_does_not_keep_taking_disk_space() {
    let (dir, conn) = setup("20271231");
    // Una red grande (unos 20 MB) que luego se borra o se sustituye por otra más pequeña.
    conn.execute_batch(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 120000)
         INSERT INTO stops(feed, stop_id, name, norm, lat, lon, location_type)
         SELECT 'grande', 'p' || i, printf('Parada %d %s', i, hex(randomblob(40))), 'parada', 40.0, -3.0, 0 FROM n;",
    )
    .unwrap();
    db::compact(&conn).unwrap();
    let full = disk_size(dir.path());
    assert!(full > 15_000_000, "{full}");
    db::delete_feed(&conn, "grande").unwrap();
    assert!(db::compact(&conn).unwrap(), "debería compactar");
    let after = disk_size(dir.path());
    assert!(after < full / 4, "{after} de {full}");
    // Los datos que quedan siguen ahí.
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM stops", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 6);
    // Sin espacio libre que recuperar, no se hace nada.
    assert!(!db::compact(&conn).unwrap());
}

#[test]
fn an_interrupted_download_is_removed_on_start() {
    let dir = tempfile::tempdir().unwrap();
    let leftover = dir.path().join("emt-madrid.download");
    std::fs::write(&leftover, vec![0u8; 1024]).unwrap();
    let keep = dir.path().join("notas.txt");
    std::fs::write(&keep, "x").unwrap();
    let _engine = egtrans_core::EgTrans::new(dir.path().to_string_lossy().into_owned()).unwrap();
    assert!(!leftover.exists());
    assert!(keep.exists());
}

/// Base de antes de la 0.8.1: sin `auto_vacuum`.
fn legacy_db(dir: &std::path::Path) -> rusqlite::Connection {
    let path = dir.join("viejo.sqlite");
    let c = rusqlite::Connection::open(&path).unwrap();
    c.execute_batch("PRAGMA auto_vacuum = NONE; CREATE TABLE x(a); DROP TABLE x;")
        .unwrap();
    drop(c);
    db::open(&path).unwrap()
}

fn fill_and_empty(conn: &rusqlite::Connection) {
    conn.execute_batch(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 120000)
         INSERT INTO stops(feed, stop_id, name, norm, lat, lon, location_type)
         SELECT 'grande', 'p' || i, printf('Parada %d %s', i, hex(randomblob(40))), 'parada', 40.0, -3.0, 0 FROM n;",
    )
    .unwrap();
    db::compact(conn).unwrap();
    db::delete_feed(conn, "grande").unwrap();
}

#[test]
fn new_databases_free_space_without_copying_them() {
    // Compactar copia la base entera en memoria en Android: las bases nuevas
    // devuelven el espacio poco a poco, sin copia.
    let dir = tempfile::tempdir().unwrap();
    let conn = db::open(&dir.path().join("nueva.sqlite")).unwrap();
    let mode: i64 = conn
        .query_row("PRAGMA auto_vacuum", [], |r| r.get(0))
        .unwrap();
    assert_eq!(mode, 2, "auto_vacuum incremental");
}

#[test]
fn a_big_old_database_is_not_copied_into_memory() {
    let dir = tempfile::tempdir().unwrap();
    let conn = legacy_db(dir.path());
    fill_and_empty(&conn);
    // Con un tope menor que la base, no se compacta, pero el WAL se vacía igual.
    assert!(!db::compact_up_to(&conn, 1 << 20).unwrap());
    let wal = dir.path().join("viejo.sqlite-wal");
    let wal_len = std::fs::metadata(&wal).map(|m| m.len()).unwrap_or(0);
    assert_eq!(wal_len, 0);
    // Una base vieja pequeña sí se compacta.
    assert!(db::compact_up_to(&conn, 1 << 30).unwrap());
}
