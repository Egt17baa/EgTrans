//! Esquema SQLite local. Una sola base de datos para todos los feeds.

use rusqlite::Connection;
use std::path::Path;

use crate::error::Result;

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = OFF;

CREATE TABLE IF NOT EXISTS feeds(
    feed TEXT PRIMARY KEY,
    imported_at INTEGER NOT NULL,
    window_start INTEGER NOT NULL,
    window_end INTEGER NOT NULL,
    approx_calendar INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS stops(
    feed TEXT NOT NULL,
    stop_id TEXT NOT NULL,
    code TEXT,
    name TEXT NOT NULL,
    norm TEXT NOT NULL,
    lat REAL,
    lon REAL,
    parent TEXT,
    location_type INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(feed, stop_id)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS stops_lat ON stops(lat, lon);
CREATE INDEX IF NOT EXISTS stops_parent ON stops(feed, parent);
CREATE TABLE IF NOT EXISTS routes(
    feed TEXT NOT NULL,
    route_id TEXT NOT NULL,
    short_name TEXT,
    long_name TEXT,
    route_type INTEGER NOT NULL DEFAULT 3,
    color TEXT,
    text_color TEXT,
    PRIMARY KEY(feed, route_id)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS trips(
    feed TEXT NOT NULL,
    trip_id TEXT NOT NULL,
    route_id TEXT NOT NULL,
    service_id TEXT NOT NULL,
    headsign TEXT,
    short_name TEXT,
    PRIMARY KEY(feed, trip_id)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS stop_times(
    feed TEXT NOT NULL,
    trip_id TEXT NOT NULL,
    seq INTEGER NOT NULL,
    stop_id TEXT NOT NULL,
    arr INTEGER NOT NULL,
    dep INTEGER NOT NULL,
    PRIMARY KEY(feed, trip_id, seq)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS stop_times_stop ON stop_times(feed, stop_id, dep);
CREATE TABLE IF NOT EXISTS service_dates(
    feed TEXT NOT NULL,
    service_id TEXT NOT NULL,
    date INTEGER NOT NULL,
    PRIMARY KEY(feed, date, service_id)
) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS frequencies(
    feed TEXT NOT NULL,
    trip_id TEXT NOT NULL,
    start INTEGER NOT NULL,
    end INTEGER NOT NULL,
    headway INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS frequencies_trip ON frequencies(feed, trip_id);
"#;

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.busy_timeout(std::time::Duration::from_secs(30))?;
    conn.execute_batch(SCHEMA)?;
    Ok(conn)
}

pub fn delete_feed(conn: &Connection, feed: &str) -> Result<()> {
    for table in [
        "stops",
        "routes",
        "trips",
        "stop_times",
        "service_dates",
        "frequencies",
        "feeds",
    ] {
        conn.execute(&format!("DELETE FROM {table} WHERE feed = ?1"), [feed])?;
    }
    Ok(())
}
