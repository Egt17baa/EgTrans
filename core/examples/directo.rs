//! `cargo run --example directo -- <db> <red: cer|ld> <json>...`: trenes en
//! directo a partir de ficheros GTFS-RT guardados.
use egtrans_core::{db, model::RailNetwork, queries, realtime};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let conn = db::open(std::path::Path::new(&a[1]))?;
    let network = if a[2] == "ld" {
        RailNetwork::LargaDistancia
    } else {
        RailNetwork::Cercanias
    };
    let mut snap = realtime::RtSnapshot::default();
    for f in &a[3..] {
        snap.merge(realtime::parse(&std::fs::read_to_string(f)?)?);
    }
    let now = snap.feed_timestamp.unwrap_or(0);
    let before = queries::live_trains(&conn, network, &snap)?;
    queries::match_static_trips(&conn, network.feed_id(), &mut snap, now)?;
    let after = queries::live_trains(&conn, network, &snap)?;
    let with =
        |v: &Vec<egtrans_core::model::LiveTrain>| v.iter().filter(|t| t.has_schedule).count();
    println!(
        "antes: {} trenes, {} con horario; después: {} trenes, {} con horario",
        before.len(),
        with(&before),
        after.len(),
        with(&after)
    );
    for t in &after {
        println!(
            "{:>9} {:>6} {} → {}  ({:.3},{:.3}) próx: {:?} retraso: {:?}",
            t.line,
            t.train_number.clone().unwrap_or_default(),
            t.origin.clone().unwrap_or_default(),
            t.destination.clone().unwrap_or_default(),
            t.lat,
            t.lon,
            t.stop_name,
            t.delay_secs.map(|d| d / 60)
        );
    }
    Ok(())
}
