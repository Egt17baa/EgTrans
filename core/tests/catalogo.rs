//! Redes retiradas del catálogo.

use egtrans_core::{catalog, db};

#[test]
fn barcelona_metro_is_not_in_the_catalog() {
    assert!(catalog::find("tmb-metro").is_none());
    assert!(catalog::FEEDS.iter().all(|f| !f.operator.contains("TMB")));
}

#[test]
fn bilbao_metro_is_not_in_the_catalog() {
    assert!(catalog::find("metro-bilbao").is_none());
}

#[test]
fn opening_the_database_removes_networks_that_left_the_catalog() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("egtrans.sqlite");
    {
        let conn = db::open(&path).unwrap();
        conn.execute_batch(
            "INSERT INTO feeds(feed, imported_at, window_start, window_end) VALUES ('tmb-metro', 1, 20261201, 20261231);
             INSERT INTO stops(feed, stop_id, name, norm) VALUES ('tmb-metro', 'S1', 'Catalunya', 'catalunya');
             INSERT INTO stops(feed, stop_id, name, norm) VALUES ('crtm-metro', 'S1', 'Sol', 'sol');
             INSERT INTO stop_times(feed, trip_id, seq, stop_id, arr, dep) VALUES ('tmb-huerfano', 'T', 1, 'S1', 0, 0);",
        )
        .unwrap();
    }
    // La limpieza la hace el motor al arrancar; abrir la base no borra nada.
    let untouched: i64 = db::open(&path)
        .unwrap()
        .query_row(
            "SELECT count(*) FROM stops WHERE feed = 'tmb-metro'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(untouched, 1);
    egtrans_core::EgTrans::new(dir.path().to_string_lossy().into_owned()).unwrap();
    let conn = db::open(&path).unwrap();
    let left: i64 = conn
        .query_row("SELECT (SELECT count(*) FROM feeds WHERE feed = 'tmb-metro') + (SELECT count(*) FROM stops WHERE feed = 'tmb-metro') + (SELECT count(*) FROM stop_times WHERE feed = 'tmb-huerfano')", [], |r| r.get(0))
        .unwrap();
    assert_eq!(left, 0);
    let kept: i64 = conn
        .query_row(
            "SELECT count(*) FROM stops WHERE feed = 'crtm-metro'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(kept, 1);
    let tmb_table: i64 = conn
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE name = 'tmb_stations'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(tmb_table, 0);
}
