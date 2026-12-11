//! Comprobación manual: importa feeds reales y revisa que cada estación de cada
//! línea tenga salidas en el día de servicio y que no haya horarios mezclados.
//! `cargo run --release --example verificar_redes -- <db> <AAAAMMDD> feed=zip...`
use std::collections::HashMap;

use egtrans_core::{
    db,
    import::import_zip,
    lines, queries,
    timeutil::{Date, local_epoch},
};

/// Hora programada e intervalo (si va por frecuencias).
type Salida = (i64, Option<i64>);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let mut conn = db::open(std::path::Path::new(&args[1]))?;
    let d = &args[2];
    let day = Date::new(d[0..4].parse()?, d[4..6].parse()?, d[6..8].parse()?)?;
    for spec in &args[3..] {
        let (feed, path) = spec.split_once('=').unwrap();
        let f = std::fs::File::open(path)?;
        let st = import_zip(
            &mut conn,
            feed,
            std::io::BufReader::new(f),
            day,
            2,
            &|_: &str, _, _| {},
        )?;
        println!("== {feed}: {st:?}");
        let from = local_epoch(day, 4, 0);
        let mut stations = 0;
        let mut empty = Vec::new();
        let mut mixed = Vec::new();
        let mut seen = HashMap::new();
        for l in lines::lines(&conn, feed)? {
            let det = lines::line_details(&conn, feed, &l.line_id)?;
            for p in &det.patterns {
                for s in &p.stops {
                    if seen.insert(s.stop_id.clone(), ()).is_some() {
                        continue;
                    }
                    stations += 1;
                    let deps =
                        queries::departures(&conn, feed, &s.stop_id, from, 4000, 24 * 3600, None)?;
                    if deps.is_empty() {
                        empty.push(format!("{} {} [{}]", l.short_name, s.name, s.stop_id));
                        continue;
                    }
                    // Mismo sentido de la misma línea a la vez con dos intervalos distintos
                    // = dos horarios superpuestos (p. ej. festivo + laborable).
                    let mut by_key: HashMap<(String, String), Vec<Salida>> = HashMap::new();
                    for x in &deps {
                        by_key
                            .entry((x.line.clone(), x.headsign.clone()))
                            .or_default()
                            .push((x.scheduled, x.headway_secs));
                    }
                    for ((line, head), mut v) in by_key {
                        v.sort();
                        let hw: std::collections::BTreeSet<i64> =
                            v.iter().filter_map(|x| x.1).collect();
                        let dup = v.windows(2).filter(|w| w[1].0 == w[0].0).count();
                        let close = v
                            .windows(2)
                            .filter(|w| {
                                w[0].1.is_some() && w[1].0 - w[0].0 < 120 && w[1].0 != w[0].0
                            })
                            .count();
                        if dup > 0 || close > 2 {
                            mixed.push(format!(
                                "{line} {} → {head}: dup={dup} juntos={close} intervalos={hw:?}",
                                s.name
                            ));
                        }
                    }
                }
            }
        }
        println!(
            "   {stations} estaciones; sin salidas: {}; sospechosas: {}",
            empty.len(),
            mixed.len()
        );
        for e in empty.iter().take(40) {
            println!("   SIN  {e}");
        }
        for m in mixed.iter().take(40) {
            println!("   MIX  {m}");
        }
    }
    Ok(())
}
