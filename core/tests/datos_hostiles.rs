//! Feeds manipulados: un servidor comprometido no puede agotar la memoria del
//! móvil ni dejar guardados textos gigantes.

use std::io::{Cursor, Write};

use egtrans_core::{db, import::import_zip, queries, timeutil::Date};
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

fn today() -> Date {
    Date::new(2026, 12, 11).unwrap()
}

const CALENDAR: &str = "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\n\
                        S,1,1,1,1,1,1,1,20260101,20271231\n";

fn feed(stops: &str, calendar: &str) -> Vec<u8> {
    zip_of(&[
        ("stops.txt", stops),
        (
            "routes.txt",
            "route_id,route_short_name,route_long_name,route_type\nR,1,Uno,1\n",
        ),
        (
            "trips.txt",
            "route_id,service_id,trip_id,trip_headsign\nR,S,T,Fin\n",
        ),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             T,08:00:00,08:00:00,A,1\nT,08:10:00,08:10:00,B,2\n",
        ),
        ("calendar.txt", calendar),
    ])
}

fn import(
    zip: Vec<u8>,
) -> (
    tempfile::TempDir,
    rusqlite::Connection,
    Result<(), egtrans_core::CoreError>,
) {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open(&dir.path().join("t.sqlite")).unwrap();
    let r = import_zip(
        &mut conn,
        "f",
        Cursor::new(zip),
        today(),
        2,
        &|_: &str, _: u64, _: u64| {},
    )
    .map(|_| ());
    (dir, conn, r)
}

#[test]
fn a_record_too_big_to_be_real_is_rejected() {
    let huge = "a".repeat(2 * 1024 * 1024);
    let stops =
        format!("stop_id,stop_name,stop_lat,stop_lon\nA,{huge},40.0,-3.0\nB,Bé,40.1,-3.1\n");
    let (_d, _c, r) = import(feed(&stops, CALENDAR));
    assert!(r.is_err(), "se aceptó una fila de 2 MB");
}

#[test]
fn long_names_are_cut() {
    let long = "Estación ".repeat(500);
    let stops =
        format!("stop_id,stop_name,stop_lat,stop_lon\nA,{long},40.0,-3.0\nB,Bé,40.1,-3.1\n");
    let (_d, conn, r) = import(feed(&stops, CALENDAR));
    r.unwrap();
    let a = queries::get_stop(&conn, "f", "A").unwrap();
    assert!(
        a.name.chars().count() <= 200,
        "{} caracteres",
        a.name.chars().count()
    );
    assert!(a.name.starts_with("Estación Estación"));
}

#[test]
fn rows_with_absurd_identifiers_are_skipped() {
    let id = "x".repeat(20 * 1024);
    let stops = format!(
        "stop_id,stop_name,stop_lat,stop_lon\n{id},Rara,40.0,-3.0\nA,Al,40.0,-3.0\nB,Bé,40.1,-3.1\n"
    );
    let (_d, conn, r) = import(feed(&stops, CALENDAR));
    r.unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM stops WHERE feed = 'f'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(n, 2);
}

#[test]
fn a_calendar_with_too_many_rows_is_rejected() {
    let mut cal = String::from(CALENDAR);
    for i in 0..100_001 {
        cal.push_str(&format!("X{i},1,1,1,1,1,1,1,20240101,20250101\n"));
    }
    let stops = "stop_id,stop_name,stop_lat,stop_lon\nA,Al,40.0,-3.0\nB,Bé,40.1,-3.1\n";
    let (_d, _c, r) = import(feed(stops, &cal));
    assert!(r.is_err(), "se aceptaron más de 100 000 periodos");
}

#[test]
fn an_expired_calendar_with_thousands_of_services_still_imports() {
    // Caducado: se usa el horario aproximado con el servicio habitual.
    let mut cal = String::from(
        "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\n\
         S,1,1,1,1,1,1,1,20240101,20251231\n",
    );
    for i in 0..5_000 {
        cal.push_str(&format!("X{i},1,1,1,1,1,1,1,20240101,20251231\n"));
    }
    let stops = "stop_id,stop_name,stop_lat,stop_lon\nA,Al,40.0,-3.0\nB,Bé,40.1,-3.1\n";
    let (_d, conn, r) = import(feed(stops, &cal));
    r.unwrap();
    let trips: i64 = conn
        .query_row("SELECT COUNT(*) FROM trips WHERE feed = 'f'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(trips, 1, "el viaje del servicio habitual se importa");
}

const STOPS: &str = "stop_id,stop_name,stop_lat,stop_lon\nA,Al,40.0,-3.0\nB,Bé,40.1,-3.1\n";

fn import_days(
    zip: Vec<u8>,
    days: u32,
) -> (
    tempfile::TempDir,
    rusqlite::Connection,
    Result<(), egtrans_core::CoreError>,
) {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open(&dir.path().join("t.sqlite")).unwrap();
    let r = import_zip(
        &mut conn,
        "f",
        Cursor::new(zip),
        today(),
        days,
        &|_: &str, _: u64, _: u64| {},
    )
    .map(|_| ());
    (dir, conn, r)
}

#[test]
fn identifiers_longer_than_255_bytes_are_skipped() {
    let id = "x".repeat(300);
    let stops = format!(
        "stop_id,stop_name,stop_lat,stop_lon\n{id},Rara,40.0,-3.0\nA,Al,40.0,-3.0\nB,Bé,40.1,-3.1\n"
    );
    let (_d, conn, r) = import(feed(&stops, CALENDAR));
    r.unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM stops WHERE feed = 'f'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(n, 2);
}

#[test]
fn calendar_exceptions_apply_in_file_order() {
    // S circula; hoy se quita y se vuelve a poner. Q se pone y se quita.
    let mut files = vec![
        ("stops.txt", STOPS.to_string()),
        (
            "routes.txt",
            "route_id,route_short_name,route_long_name,route_type\nR,1,Uno,1\n".into(),
        ),
        (
            "trips.txt",
            "route_id,service_id,trip_id\nR,S,T\nR,Q,U\n".into(),
        ),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             T,08:00:00,08:00:00,A,1\nT,08:10:00,08:10:00,B,2\n\
             U,09:00:00,09:00:00,A,1\nU,09:10:00,09:10:00,B,2\n"
                .into(),
        ),
        ("calendar.txt", CALENDAR.into()),
    ];
    files.push((
        "calendar_dates.txt",
        "service_id,date,exception_type\nS,20261211,2\nS,20261211,1\nQ,20261211,1\nQ,20261211,2\n"
            .into(),
    ));
    let refs: Vec<(&str, &str)> = files.iter().map(|(n, b)| (*n, b.as_str())).collect();
    let (_d, conn, r) = import(zip_of(&refs));
    r.unwrap();
    let on = |sid: &str| -> i64 {
        conn.query_row(
            "SELECT COUNT(*) FROM service_dates WHERE feed = 'f' AND service_id = ?1 AND date = 20261211",
            [sid],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(on("S"), 1, "S se vuelve a poner después de quitarla");
    assert_eq!(on("Q"), 0, "Q se quita después de ponerla");
}

#[test]
fn too_many_service_days_are_rejected() {
    let mut cal = String::from(CALENDAR);
    for i in 0..30_000 {
        cal.push_str(&format!("X{i},1,1,1,1,1,1,1,20260101,20271231\n"));
    }
    let (_d, _c, r) = import_days(feed(STOPS, &cal), 40);
    assert!(
        r.is_err(),
        "se aceptaron más de un millón de días de servicio"
    );
}

#[test]
fn an_absurd_number_of_days_is_capped() {
    let (_d, conn, r) = import_days(feed(STOPS, CALENDAR), 1_000_000);
    r.unwrap();
    let end: i64 = conn
        .query_row("SELECT window_end FROM feeds WHERE feed = 'f'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert!(end <= 20270209, "ventana hasta {end}");
}

#[test]
fn extreme_dates_do_not_hang_the_import() {
    // Caducado y con una fecha en el último día que admite el calendario.
    let cal = "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\n\
               S,1,1,1,1,1,1,1,20240101,20241231\nZ,0,0,0,0,0,0,0,20240101,99991231\n";
    let zip = zip_of(&[
        ("stops.txt", STOPS),
        (
            "routes.txt",
            "route_id,route_short_name,route_long_name,route_type\nR,1,Uno,1\n",
        ),
        ("trips.txt", "route_id,service_id,trip_id\nR,S,T\n"),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             T,08:00:00,08:00:00,A,1\nT,08:10:00,08:10:00,B,2\n",
        ),
        ("calendar.txt", cal),
        (
            "calendar_dates.txt",
            "service_id,date,exception_type\nZ,99991231,2\n",
        ),
    ]);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (_d, _c, r) = import(zip);
        let _ = tx.send(r.is_ok());
    });
    let done = rx.recv_timeout(std::time::Duration::from_secs(30));
    assert!(done.is_ok(), "la importación se quedó colgada");
}

#[test]
fn skipped_rows_are_counted_and_stored() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open(&dir.path().join("t.sqlite")).unwrap();
    let long_id = "x".repeat(300);
    let zip = zip_of(&[
        (
            "stops.txt",
            &format!(
                "stop_id,stop_name,stop_lat,stop_lon\nA,A,40.0,-3.0\nB,B,40.1,-3.1\n{long_id},C,40.2,-3.2\n"
            ),
        ),
        (
            "routes.txt",
            "route_id,route_short_name,route_long_name,route_type\nR,1,Uno,1\n",
        ),
        (
            "trips.txt",
            "route_id,service_id,trip_id,trip_headsign\nR,S,T,Fin\n",
        ),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             T,08:00:00,08:00:00,A,1\nT,ocho,ocho,B,2\nT,08:20:00,08:20:00,B,tres\nT,08:30:00,08:30:00,B,4\n",
        ),
        ("calendar.txt", CALENDAR),
    ]);
    let stats = import_zip(
        &mut conn,
        "f",
        Cursor::new(zip),
        today(),
        2,
        &|_: &str, _: u64, _: u64| {},
    )
    .unwrap();
    assert_eq!(stats.skipped_rows, 3);
    let stored: i64 = conn
        .query_row("SELECT skipped_rows FROM feeds WHERE feed = 'f'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(stored, 3);
}

#[test]
fn old_databases_get_the_skipped_rows_column() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.sqlite");
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE feeds(feed TEXT PRIMARY KEY, imported_at INTEGER NOT NULL,
             window_start INTEGER NOT NULL, window_end INTEGER NOT NULL,
             approx_calendar INTEGER NOT NULL DEFAULT 0);
             INSERT INTO feeds VALUES ('f', 1, 20260101, 20260102, 0);",
        )
        .unwrap();
    }
    let conn = db::open(&path).unwrap();
    let n: i64 = conn
        .query_row("SELECT skipped_rows FROM feeds WHERE feed = 'f'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(n, 0);
}
