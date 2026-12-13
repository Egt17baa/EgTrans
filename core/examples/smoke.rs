//! Prueba manual con datos reales:
//! `cargo run --release --example smoke -- <dir> <feed_id> [zip] [consulta]`

use std::time::Instant;

use egtrans_core::{EgTrans, RailNetwork, SyncListener};

struct Print;
impl SyncListener for Print {
    fn on_progress(&self, stage: String, done: u64, total: u64) {
        if total > 0 && stage == "horarios" {
            eprint!("\r{stage}: {}%   ", done * 100 / total);
        }
    }
}

fn fmt(t: i64) -> String {
    egtrans_core::timeutil::zoned(t)
        .strftime("%H:%M")
        .to_string()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let engine = EgTrans::new(args[1].clone()).expect("motor");
    let feed = args[2].clone();
    if let Some(zip) = args.get(3).filter(|s| !s.is_empty()) {
        let t = Instant::now();
        let s = engine
            .import_feed_file(feed.clone(), zip.clone(), 2, Box::new(Print), None)
            .expect("import");
        eprintln!("\nimportado en {:?}: {s:?}", t.elapsed());
    }
    let q = args.get(4).cloned().unwrap_or_else(|| "atocha".into());
    let stops = engine.search_stops(q, 5).expect("búsqueda");
    for s in &stops {
        println!(
            "{} [{}] {} líneas={:?}",
            s.stop_id, s.feed_id, s.name, s.lines
        );
    }
    if let Some(s) = stops.first() {
        for d in engine
            .departures(s.feed_id.clone(), s.stop_id.clone(), 8, 90)
            .expect("salidas")
        {
            println!(
                "  {} {:>5} → {:<30} prog {} est {:?} retraso {:?} andén {:?} rt={}",
                d.line,
                d.train_number.unwrap_or_default(),
                d.headsign,
                fmt(d.scheduled),
                d.estimated.map(fmt),
                d.delay_secs,
                d.platform,
                d.realtime
            );
        }
    }
    if let Some(net) = RailNetwork::for_feed(&feed) {
        let live = engine.live_trains(net, true).expect("en directo");
        println!("trenes en circulación: {}", live.len());
        for t in live.iter().filter(|t| t.has_schedule).take(3) {
            println!(
                "  {} {:?} {:?}→{:?} en {:?} retraso {:?}",
                t.line, t.train_number, t.origin, t.destination, t.stop_name, t.delay_secs
            );
            let d = engine
                .trip_details(feed.clone(), t.trip_id.clone(), None)
                .expect("viaje");
            for st in d
                .stops
                .iter()
                .take(40)
                .filter(|s| !matches!(s.status, egtrans_core::StopStatus::Passed))
                .take(3)
            {
                println!(
                    "      {:?} {} {} est {:?}",
                    st.status,
                    st.name,
                    fmt(st.scheduled_arrival),
                    st.estimated_arrival.map(fmt)
                );
            }
        }
        println!(
            "avisos: {}",
            engine.alerts(net).map(|a| a.len()).unwrap_or(0)
        );
    }
}
