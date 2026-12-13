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
