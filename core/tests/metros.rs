//! Metro de Valencia (FGV) y Metro de Barcelona (TMB).

use std::io::{Cursor, Write};

use egtrans_core::catalog::{self, RealtimeKind, TransportMode};
use egtrans_core::{db, import, lines, timeutil::Date};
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

/// Como el GTFS de TMB: metro y autobuses en el mismo fichero.
fn tmb() -> Vec<u8> {
    zip_of(&[
        (
            "agency.txt",
            "agency_id,agency_name,agency_url,agency_timezone\nTMB,TMB,https://tmb.cat,Europe/Madrid\n",
        ),
        (
            "stops.txt",
            "stop_id,stop_code,stop_name,stop_lat,stop_lon,location_type,parent_station\n\
             P.1,,Catalunya,41.3870,2.1700,1,\n\
             1.126,126,Catalunya,41.3871,2.1701,0,P.1\n\
             E.1,,Accés Rambla,41.3872,2.1702,2,P.1\n\
             1.127,127,Urquinaona,41.3890,2.1730,0,\n\
             2.900,900,Pl. Catalunya (bus),41.3869,2.1699,0,\n\
             2.901,901,Via Laietana (bus),41.3880,2.1760,0,\n",
        ),
        (
            "routes.txt",
            "route_id,agency_id,route_short_name,route_long_name,route_type,route_color\n\
             L1,TMB,L1,Hospital de Bellvitge - Fondo,1,CE1126\n\
             V15,TMB,V15,Barceloneta - Ronda del General Mitre,3,F4A000\n",
        ),
        (
            "trips.txt",
            "route_id,service_id,trip_id,trip_headsign,direction_id\n\
             L1,S,M1,Fondo,0\n\
             V15,S,B1,Barceloneta,0\n",
        ),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             M1,08:00:00,08:00:00,1.126,1\n\
             M1,08:02:00,08:02:00,1.127,2\n\
             B1,08:00:00,08:00:00,2.900,1\n\
             B1,08:05:00,08:05:00,2.901,2\n",
        ),
        ("calendar.txt", CAL),
    ])
}

#[test]
fn catalog_has_valencia_and_barcelona_metros() {
    let v = catalog::find("fgv-metrovalencia").expect("Metrovalencia");
    assert_eq!(v.mode, TransportMode::Metro);
    assert_eq!(v.realtime, RealtimeKind::Metrovalencia);
    assert!(!v.requires_nap_key && !v.requires_tmb_key);
    assert_eq!(
        v.url,
        "https://www.metrovalencia.es/google_transit_feed/google_transit.zip"
    );
    assert!(v.route_types.is_empty());

    let b = catalog::find("tmb-metro").expect("Metro de Barcelona");
    assert_eq!(b.mode, TransportMode::Metro);
    assert_eq!(b.realtime, RealtimeKind::Tmb);
    assert!(b.requires_tmb_key && !b.requires_nap_key);
    assert!(b.route_types.contains(&1) && !b.route_types.contains(&3));
    // La URL real lleva las claves: el catálogo solo da la base.
    assert_eq!(b.url, "https://api.tmb.cat/v1/static/datasets/gtfs.zip");
    assert!(b.info().requires_tmb_key);
}

#[test]
fn only_metro_lines_and_their_stops_are_imported_from_tmb() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open(&dir.path().join("t.sqlite")).unwrap();
    let quiet = |_: &str, _: u64, _: u64| {};
    import::import_zip_filtered(
        &mut conn,
        "tmb-metro",
        Cursor::new(tmb()),
        Date::new(2026, 12, 11).unwrap(),
        3,
        &quiet,
        &[1],
        &|_| Ok(()),
    )
    .unwrap();
    let ids = |sql: &str| -> Vec<String> {
        let mut st = conn.prepare(sql).unwrap();
        st.query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    assert_eq!(ids("SELECT route_id FROM routes ORDER BY 1"), vec!["L1"]);
    assert_eq!(ids("SELECT trip_id FROM trips ORDER BY 1"), vec!["M1"]);
    assert_eq!(
        ids("SELECT DISTINCT trip_id FROM stop_times ORDER BY 1"),
        vec!["M1"]
    );
    // Las paradas de autobús desaparecen; la estación y su acceso se quedan.
    assert_eq!(
        ids("SELECT stop_id FROM stops ORDER BY 1"),
        vec!["1.126", "1.127", "E.1", "P.1"]
    );
    let ls = lines::lines(&conn, "tmb-metro").unwrap();
    assert_eq!(ls.len(), 1);
    assert_eq!(ls[0].short_name, "L1");
}

#[test]
fn a_filter_that_keeps_no_line_fails_instead_of_installing_an_empty_network() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open(&dir.path().join("t.sqlite")).unwrap();
    let quiet = |_: &str, _: u64, _: u64| {};
    let res = import::import_zip_filtered(
        &mut conn,
        "tmb-metro",
        Cursor::new(tmb()),
        Date::new(2026, 12, 11).unwrap(),
        3,
        &quiet,
        &[7],
        &|_| Ok(()),
    );
    assert!(
        matches!(res, Err(egtrans_core::CoreError::Data { .. })),
        "{res:?}"
    );
    let n: i64 = conn
        .query_row("SELECT count(*) FROM stops", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn tmb_accepts_extended_metro_route_types() {
    let def = catalog::find("tmb-metro").unwrap();
    for t in [1, 400, 401, 402] {
        assert!(def.route_types.contains(&t), "{t}");
    }
    assert!(!def.route_types.contains(&3));
}

#[test]
fn without_a_filter_every_line_is_imported() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open(&dir.path().join("t.sqlite")).unwrap();
    let quiet = |_: &str, _: u64, _: u64| {};
    import::import_zip(
        &mut conn,
        "tmb-metro",
        Cursor::new(tmb()),
        Date::new(2026, 12, 11).unwrap(),
        3,
        &quiet,
    )
    .unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM stops", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 6);
}

#[test]
fn live_arrivals_need_tmb_keys_and_a_supported_feed() {
    use egtrans_core::{CoreError, EgTrans, TmbCredentials};
    let dir = tempfile::tempdir().unwrap();
    let engine = EgTrans::new(dir.path().to_string_lossy().into_owned()).unwrap();
    // Barcelona sin claves: se piden, sin tocar la red.
    let err = engine
        .live_arrivals("tmb-metro".into(), "1.126".into(), false, None)
        .unwrap_err();
    assert!(matches!(err, CoreError::Auth { .. }), "{err:?}");
    let bad = TmbCredentials {
        app_id: "a&b".into(),
        app_key: "k".into(),
    };
    let err = engine
        .live_arrivals("tmb-metro".into(), "1.126".into(), false, Some(bad))
        .unwrap_err();
    assert!(matches!(err, CoreError::Auth { .. }), "{err:?}");
    // Un feed sin tiempo real, o una estación de Valencia con un código raro.
    for (feed, stop) in [("renfe-ld", "17000"), ("fgv-metrovalencia", "../24")] {
        let err = engine
            .live_arrivals(feed.into(), stop.into(), false, None)
            .unwrap_err();
        assert!(matches!(err, CoreError::Data { .. }), "{feed}: {err:?}");
    }
    // Sincronizar TMB sin claves tampoco descarga nada.
    struct Quiet;
    impl egtrans_core::SyncListener for Quiet {
        fn on_progress(&self, _: String, _: u64, _: u64) {}
    }
    let err = engine
        .sync_feed("tmb-metro".into(), None, None, 3, Box::new(Quiet))
        .unwrap_err();
    assert!(matches!(err, CoreError::Auth { .. }), "{err:?}");
}

/// Como el GTFS de Metrovalencia: una ruta por variante y el tranvía en el mismo feed.
fn metrovalencia() -> Vec<u8> {
    zip_of(&[
        (
            "agency.txt",
            "agency_id,agency_name,agency_url,agency_timezone\n1,Metro Valencia,https://x,Europe/Madrid\n",
        ),
        (
            "stops.txt",
            "stop_id,stop_name,stop_lat,stop_lon\n\
             1,Castelló,39.20,-0.52\n\
             24,Pl. Espanya,39.466,-0.3816\n\
             39,Bétera,39.59,-0.46\n\
             115,Marítim,39.46,-0.33\n\
             116,Dr. Lluch,39.47,-0.32\n",
        ),
        (
            "routes.txt",
            "route_id,agency_id,route_short_name,route_long_name,route_type,route_color\n\
             V1-1-39,1,1,1 -  Castelló -  Bétera,1,FEC601\n\
             V1-24-39,1,1,1 -  Pl. Espanya -  Bétera,1,FEC601\n\
             V4-115-116,1,4,4 -  Marítim -  Dr. Lluch,0,009E3D\n\
             V4-116-115,1,4,4 -  Dr. Lluch -  Marítim,0,009E3D\n\
             V4-24-116,1,4,4 -  Raro,1,AAAAAA\n",
        ),
        (
            "trips.txt",
            "route_id,service_id,trip_id,trip_headsign\n\
             V1-1-39,S,a,Bétera\n\
             V1-24-39,S,b,Bétera\n\
             V1-24-39,S,c,Bétera\n\
             V4-115-116,S,d,Dr. Lluch\n\
             V4-116-115,S,e,Marítim\n",
        ),
        (
            "stop_times.txt",
            "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
             a,08:00:00,08:00:00,1,1\na,08:40:00,08:40:00,24,2\na,09:10:00,09:10:00,39,3\n\
             b,08:10:00,08:10:00,24,1\nb,08:40:00,08:40:00,39,2\n\
             c,09:10:00,09:10:00,24,1\nc,09:40:00,09:40:00,39,2\n\
             d,08:00:00,08:00:00,115,1\nd,08:05:00,08:05:00,116,2\n\
             e,08:10:00,08:10:00,116,1\ne,08:15:00,08:15:00,115,2\n",
        ),
        ("calendar.txt", CAL),
    ])
}

#[test]
fn metrovalencia_lists_one_line_per_number_with_metro_before_tram() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = db::open(&dir.path().join("t.sqlite")).unwrap();
    let quiet = |_: &str, _: u64, _: u64| {};
    import::import_zip(
        &mut conn,
        "fgv-metrovalencia",
        Cursor::new(metrovalencia()),
        Date::new(2026, 12, 11).unwrap(),
        3,
        &quiet,
    )
    .unwrap();
    let ls = lines::lines(&conn, "fgv-metrovalencia").unwrap();
    let got: Vec<(&str, &str, Option<&str>, Option<&str>)> = ls
        .iter()
        .map(|l| {
            (
                l.section.as_str(),
                l.short_name.as_str(),
                l.long_name.as_deref(),
                l.color.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            ("Metro", "1", Some("Castelló ⇄ Bétera"), Some("FEC601")),
            ("Tranvía", "4", Some("Marítim ⇄ Dr. Lluch"), Some("009E3D")),
        ]
    );
    // Todas las variantes de la línea 1 en su detalle, la más frecuente primero.
    let d = lines::line_details(&conn, "fgv-metrovalencia", &ls[0].line_id).unwrap();
    let pats: Vec<(String, String, u32)> = d
        .patterns
        .iter()
        .map(|p| (p.origin.clone(), p.destination.clone(), p.trips))
        .collect();
    assert_eq!(
        pats,
        vec![
            ("Pl. Espanya".into(), "Bétera".into(), 2),
            ("Castelló".into(), "Bétera".into(), 1),
        ]
    );
}
