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
-- Viajes que el feed publica con la misma hora en todas las paradas y no se han
-- podido reconstruir: solo se conoce la salida de la primera parada.
CREATE TABLE IF NOT EXISTS untimed_trips(
    feed TEXT NOT NULL,
    trip_id TEXT NOT NULL,
    first_seq INTEGER NOT NULL,
    PRIMARY KEY(feed, trip_id)
) WITHOUT ROWID;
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
CREATE INDEX IF NOT EXISTS trips_route ON trips(feed, route_id);
CREATE TABLE IF NOT EXISTS stop_routes(
    feed TEXT NOT NULL,
    stop_id TEXT NOT NULL,
    route_id TEXT NOT NULL,
    PRIMARY KEY(feed, stop_id, route_id)
) WITHOUT ROWID;
-- Recorrido (sin horarios) de las líneas que el GTFS publica sin viajes, tomado
-- de los itinerarios de los datos abiertos del CRTM.
CREATE TABLE IF NOT EXISTS line_itineraries(
    feed TEXT NOT NULL,
    route_id TEXT NOT NULL,
    itinerary TEXT NOT NULL,
    direction INTEGER NOT NULL,
    seq INTEGER NOT NULL,
    stop_id TEXT NOT NULL,
    PRIMARY KEY(feed, route_id, itinerary, seq)
) WITHOUT ROWID;
-- Tabla del Metro de Barcelona (retirado en la 0.7.0).
DROP TABLE IF EXISTS tmb_stations;
"#;

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.busy_timeout(std::time::Duration::from_secs(30))?;
    conn.execute_batch(SCHEMA)?;
    Ok(conn)
}

/// Tablas con datos de cada red.
const FEED_TABLES: [&str; 10] = [
    "stops",
    "routes",
    "trips",
    "stop_times",
    "service_dates",
    "frequencies",
    "untimed_trips",
    "stop_routes",
    "line_itineraries",
    "feeds",
];

/// Borra los datos de las redes que ya no están en el catálogo (p. ej. el Metro de
/// Barcelona, retirado en la 0.7.0).
pub fn remove_retired_feeds(conn: &Connection) -> Result<()> {
    // Se miran todas las tablas, no solo `feeds`: una importación o un borrado
    // interrumpidos pueden haber dejado filas sin su red.
    let union = FEED_TABLES
        .iter()
        .map(|t| format!("SELECT DISTINCT feed FROM {t}"))
        .collect::<Vec<_>>()
        .join(" UNION ");
    let retired: Vec<String> = {
        let mut st = conn.prepare(&union)?;
        st.query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .filter(|f| crate::catalog::find(f).is_none())
            .collect()
    };
    if retired.is_empty() {
        return Ok(());
    }
    conn.execute_batch("BEGIN")?;
    for feed in &retired {
        if let Err(e) = delete_feed(conn, feed) {
            let _ = conn.execute_batch("ROLLBACK");
            return Err(e);
        }
    }
    conn.execute_batch("COMMIT")?;
    Ok(())
}

/// Espacio libre a partir del cual se compacta la base: 8 MiB y al menos el 10 % del archivo.
const COMPACT_MIN_FREE: i64 = 8 << 20;

/// Devuelve al sistema el espacio de los datos borrados o sustituidos: vacía el
/// diario WAL y, si queda bastante espacio libre dentro del archivo, lo compacta
/// (`VACUUM`). Devuelve si se compactó. No debe llamarse dentro de una transacción.
pub fn compact(conn: &Connection) -> Result<bool> {
    let pragma = |name: &str| conn.query_row(&format!("PRAGMA {name}"), [], |r| r.get::<_, i64>(0));
    let page = pragma("page_size")?;
    let free = pragma("freelist_count")?.saturating_mul(page);
    let total = pragma("page_count")?.saturating_mul(page);
    let worth = free >= COMPACT_MIN_FREE && free.saturating_mul(10) >= total;
    if worth {
        conn.execute_batch("VACUUM")?;
    }
    // Vacía el WAL (tras una importación puede ocupar tanto como los datos).
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
    Ok(worth)
}

pub fn delete_feed(conn: &Connection, feed: &str) -> Result<()> {
    for table in FEED_TABLES {
        conn.execute(&format!("DELETE FROM {table} WHERE feed = ?1"), [feed])?;
    }
    Ok(())
}

/// Rellena la tabla parada → líneas de un feed (se usa para los transbordos).
pub fn build_stop_routes(conn: &Connection, feed: &str) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO stop_routes(feed, stop_id, route_id)
         SELECT DISTINCT st.feed, st.stop_id, t.route_id FROM stop_times st
         JOIN trips t ON t.feed = st.feed AND t.trip_id = st.trip_id
         WHERE st.feed = ?1",
        [feed],
    )?;
    Ok(())
}
