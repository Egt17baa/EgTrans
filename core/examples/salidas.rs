//! `cargo run --example salidas -- <db> <feed> <stop_id> <AAAAMMDD> <HH:MM> [n]`
use egtrans_core::{
    db, queries,
    timeutil::{Date, local_epoch},
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let conn = db::open(std::path::Path::new(&a[1]))?;
    let d = &a[4];
    let day = Date::new(d[0..4].parse()?, d[4..6].parse()?, d[6..8].parse()?)?;
    let (h, m) = a[5].split_once(':').unwrap();
    let n = a.get(6).map(|x| x.parse().unwrap()).unwrap_or(20);
    for x in queries::departures(
        &conn,
        &a[2],
        &a[3],
        local_epoch(day, h.parse()?, m.parse()?),
        n,
        24 * 3600,
        None,
    )? {
        let t = jiff::Timestamp::from_second(x.scheduled)?.in_tz("Europe/Madrid")?;
        println!(
            "{} {:>6} {:<30} nº{:?} cada{:?} trip={} stop={} día={}",
            t.strftime("%H:%M"),
            x.line,
            x.headsign,
            x.train_number,
            x.headway_secs,
            x.trip_id,
            x.stop_id,
            x.service_date
        );
    }
    Ok(())
}
