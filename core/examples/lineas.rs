//! Prueba manual: `cargo run --example lineas -- <ruta.sqlite> <feed> [line_id]`.
use egtrans_core::{db, lines};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let conn = db::open(std::path::Path::new(&args[1]))?;
    let feed = &args[2];
    let t = std::time::Instant::now();
    let ls = lines::lines(&conn, feed)?;
    println!("{} líneas en {:?}", ls.len(), t.elapsed());
    for l in ls.iter().take(14) {
        println!(
            "  [{}] {} {} — {:?}",
            l.section, l.line_id, l.short_name, l.long_name
        );
    }
    if let Some(id) = args.get(3) {
        let t = std::time::Instant::now();
        let d = lines::line_details(&conn, feed, id)?;
        println!("detalle en {:?}", t.elapsed());
        for p in &d.patterns {
            println!(
                "== {} → {} ({} viajes, {} paradas)",
                p.origin,
                p.destination,
                p.trips,
                p.stops.len()
            );
            for s in &p.stops {
                let tr: Vec<String> = s
                    .transfers
                    .iter()
                    .map(|b| format!("{}:{}", b.feed_id, b.short_name))
                    .collect();
                println!("   {} [{}] {}", s.name, s.stop_id, tr.join(" "));
            }
        }
    }
    Ok(())
}
