//! Comprueba contra el servicio real las llegadas del CRTM en una parada de cada red.
//! Uso: `cargo run --example crtm`.

use egtrans_core::EgTrans;

fn main() {
    let dir = std::env::temp_dir().join("egtrans-ejemplo-crtm");
    std::fs::create_dir_all(&dir).expect("carpeta temporal");
    let core = EgTrans::new(dir.to_string_lossy().into_owned()).expect("motor");
    for (feed, stop) in [
        ("crtm-metro", "par_4_271"),
        ("crtm-metro", "est_4_53"),
        ("crtm-metro-ligero", "par_10_1"),
        ("crtm-interurbanos", "par_8_06040"),
        ("emt-madrid", "72"),
    ] {
        match core.crtm_arrivals(feed.into(), stop.into(), false) {
            Ok(list) => {
                println!("{feed} {stop}: {} llegadas", list.len());
                for a in list.iter().take(4) {
                    println!(
                        "  {} ({}) → {} a las {}",
                        a.line, a.route_id, a.destination, a.time
                    );
                }
            }
            Err(e) => println!("{feed} {stop}: error {e}"),
        }
    }
    let t = std::time::Instant::now();
    let _ = core.crtm_arrivals("crtm-metro".into(), "par_4_271".into(), true);
    println!(
        "segunda consulta forzada al momento: {:?} (debe venir de la caché)",
        t.elapsed()
    );
}
