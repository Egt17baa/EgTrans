//! Catálogo de fuentes de datos abiertas incluidas en la app.
//!
//! Todas las URL son descargas públicas de datos abiertos. Las condiciones de
//! uso y la atribución obligatoria están en `DATA_SOURCES.md`.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum TransportMode {
    Cercanias,
    LargaDistancia,
    Metro,
    MetroLigero,
    BusUrbano,
    BusInterurbano,
}

/// Fuente de tiempo real asociada a un feed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum RealtimeKind {
    /// Solo horarios programados.
    None,
    /// GTFS-RT de Renfe Cercanías (posiciones, retrasos, avisos).
    RenfeCercanias,
    /// GTFS-RT de Renfe AV / Larga y Media Distancia.
    RenfeLargaDistancia,
    /// API MobilityLabs de la EMT (requiere cuenta gratuita del usuario); sin
    /// cuenta se usa el tiempo real del CRTM.
    EmtMadrid,
    /// Llegadas en tiempo real del CRTM (servicio de los widgets de crtm.es).
    Crtm,
    /// Próximas salidas de Metrovalencia (datos abiertos del Ajuntament de València).
    Metrovalencia,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct FeedInfo {
    pub id: String,
    pub name: String,
    pub operator: String,
    pub mode: TransportMode,
    pub realtime: RealtimeKind,
    pub url: String,
    pub approx_size_mb: u32,
    /// Requiere la clave del Punto de Acceso Nacional (nap.transportes.gob.es).
    pub requires_nap_key: bool,
    pub attribution: String,
    pub license: String,
    /// Rellenado por el motor: si los datos están descargados.
    pub installed: bool,
    /// Rellenado por el motor: fecha (epoch) de la última importación.
    pub imported_at: Option<i64>,
    /// Rellenado por el motor: el calendario del feed no cubre hoy y se
    /// usan horarios aproximados por día de la semana.
    pub approximate_calendar: bool,
    /// Rellenado por el motor: filas de la fuente que no se importaron por no
    /// ser válidas en la última descarga.
    pub skipped_rows: u64,
    /// Rellenado por el motor: los datos vienen de la copia de reserva
    /// ([`FeedDef::mirror`]) porque la fuente oficial no los dio.
    pub from_mirror: bool,
}

/// Una fuente del catálogo.
pub struct FeedDef {
    pub id: &'static str,
    pub name: &'static str,
    pub operator: &'static str,
    pub mode: TransportMode,
    pub realtime: RealtimeKind,
    pub url: &'static str,
    pub approx_size_mb: u32,
    pub requires_nap_key: bool,
    /// Solo se importan las líneas de estos `route_type` (vacío: todas).
    pub route_types: &'static [i64],
    pub attribution: &'static str,
    pub license: &'static str,
}

const CRTM_ATTR: &str = "Powered by CRTM (www.crtm.es) · datos explotados";
const CRTM_LIC: &str = "Licencia de uso de datos abiertos del CRTM (crtm.es/licencia-de-uso)";
const RENFE_ATTR: &str = "Origen de los datos: Renfe Operadora";
const RENFE_LIC: &str = "Aviso legal de data.renfe.com (reutilización con cita de la fuente)";
const NAP_LIC: &str = "Licencia del Punto de Acceso Nacional de Transporte Multimodal";

pub const FEEDS: &[FeedDef] = &[
    FeedDef {
        id: "renfe-cercanias",
        name: "Cercanías (toda España)",
        operator: "Renfe",
        mode: TransportMode::Cercanias,
        realtime: RealtimeKind::RenfeCercanias,
        url: "https://ssl.renfe.com/ftransit/Fichero_CER_FOMENTO/fomento_transit.zip",
        approx_size_mb: 16,
        requires_nap_key: false,
        route_types: &[],
        attribution: RENFE_ATTR,
        license: RENFE_LIC,
    },
    FeedDef {
        id: "renfe-ld",
        name: "AVE, Avlo, Alvia, Larga y Media Distancia",
        operator: "Renfe",
        mode: TransportMode::LargaDistancia,
        realtime: RealtimeKind::RenfeLargaDistancia,
        url: "https://ssl.renfe.com/gtransit/Fichero_AV_LD/google_transit.zip",
        approx_size_mb: 4,
        requires_nap_key: false,
        route_types: &[],
        attribution: RENFE_ATTR,
        license: RENFE_LIC,
    },
    FeedDef {
        id: "crtm-metro",
        name: "Metro de Madrid",
        operator: "Metro de Madrid / CRTM",
        mode: TransportMode::Metro,
        realtime: RealtimeKind::Crtm,
        url: "https://crtm.maps.arcgis.com/sharing/rest/content/items/5c7f2951962540d69ffe8f640d94c246/data",
        approx_size_mb: 2,
        requires_nap_key: false,
        route_types: &[],
        attribution: CRTM_ATTR,
        license: CRTM_LIC,
    },
    FeedDef {
        id: "crtm-metro-ligero",
        name: "Metro Ligero y Tranvía de Parla",
        operator: "CRTM",
        mode: TransportMode::MetroLigero,
        realtime: RealtimeKind::Crtm,
        url: "https://crtm.maps.arcgis.com/sharing/rest/content/items/aaed26cc0ff64b0c947ac0bc3e033196/data",
        approx_size_mb: 1,
        requires_nap_key: false,
        route_types: &[],
        attribution: CRTM_ATTR,
        license: CRTM_LIC,
    },
    FeedDef {
        id: "emt-madrid",
        name: "Autobuses EMT Madrid",
        operator: "EMT Madrid",
        mode: TransportMode::BusUrbano,
        realtime: RealtimeKind::EmtMadrid,
        url: "https://crtm.maps.arcgis.com/sharing/rest/content/items/868df0e58fca47e79b942902dffd7da0/data",
        approx_size_mb: 21,
        requires_nap_key: false,
        route_types: &[],
        attribution: "Powered by EMT de Madrid (www.emtmadrid.es) y CRTM (www.crtm.es) · datos explotados",
        license: CRTM_LIC,
    },
    FeedDef {
        id: "crtm-interurbanos",
        name: "Autobuses interurbanos de la Comunidad de Madrid",
        operator: "CRTM",
        mode: TransportMode::BusInterurbano,
        realtime: RealtimeKind::Crtm,
        url: "https://crtm.maps.arcgis.com/sharing/rest/content/items/885399f83408473c8d815e40c5e702b7/data",
        approx_size_mb: 74,
        requires_nap_key: false,
        route_types: &[],
        attribution: CRTM_ATTR,
        license: CRTM_LIC,
    },
    FeedDef {
        id: "crtm-urbanos",
        name: "Autobuses urbanos de otros municipios de Madrid",
        operator: "CRTM",
        mode: TransportMode::BusUrbano,
        realtime: RealtimeKind::Crtm,
        url: "https://crtm.maps.arcgis.com/sharing/rest/content/items/357e63c2904f43aeb5d8a267a64346d8/data",
        approx_size_mb: 20,
        requires_nap_key: false,
        route_types: &[],
        attribution: CRTM_ATTR,
        license: CRTM_LIC,
    },
    FeedDef {
        id: "emt-valencia",
        name: "Autobuses EMT València",
        operator: "EMT València",
        mode: TransportMode::BusUrbano,
        realtime: RealtimeKind::None,
        // Recurso «google_transit» del portal de datos abiertos: se actualiza en el mismo enlace.
        url: "https://opendata.vlci.valencia.es/dataset/ab058cf8-ad3e-4d9c-ac89-0c6367ecf351/resource/c81b69e6-c082-44dc-acc6-66fc417b4e66/download",
        approx_size_mb: 16,
        requires_nap_key: false,
        route_types: &[],
        attribution: "Fuente de los datos: Ajuntament de València – Dades Obertes (autobuses de la EMT de València). Datos modificados por EgTrans",
        license: "Datos abiertos del Ajuntament de València, licencia CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/deed.es)",
    },
    FeedDef {
        id: "gva-autobuses",
        name: "Autobuses interurbanos de la Comunitat Valenciana",
        operator: "Generalitat Valenciana",
        mode: TransportMode::BusInterurbano,
        realtime: RealtimeKind::None,
        // Se publica cada día con los horarios de los 10 días siguientes.
        url: "https://dadesobertes.gva.es/dataset/2f380ffd-b389-4ff4-9f7c-be92b30fbf28/resource/3c8a2e6b-5b5e-49f5-872f-5f33fcd52547/download/gtfs.zip",
        approx_size_mb: 17,
        requires_nap_key: false,
        route_types: &[],
        attribution: "Fuente de los datos: Generalitat Valenciana – Dades Obertes (dadesobertes.gva.es). Datos modificados por EgTrans",
        license: "Datos abiertos de la Generalitat Valenciana, licencia CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/deed.es)",
    },
    FeedDef {
        id: "ouigo",
        name: "OUIGO España (horarios)",
        operator: "OUIGO",
        mode: TransportMode::LargaDistancia,
        realtime: RealtimeKind::None,
        url: "https://nap.transportes.gob.es/api/Fichero/download/1766",
        approx_size_mb: 1,
        requires_nap_key: true,
        route_types: &[],
        attribution: "Powered by MITRAMS (www.transportes.gob.es) · datos explotados",
        license: NAP_LIC,
    },
    FeedDef {
        id: "fgv-metrovalencia",
        name: "Metrovalencia (metro y tranvía de Valencia)",
        operator: "FGV",
        mode: TransportMode::Metro,
        realtime: RealtimeKind::Metrovalencia,
        url: "https://www.metrovalencia.es/google_transit_feed/google_transit.zip",
        approx_size_mb: 2,
        requires_nap_key: false,
        route_types: &[],
        attribution: "Origen de los datos: Ferrocarrils de la Generalitat Valenciana (FGV) · \
                      Próximas salidas: Ajuntament de València (CC BY 4.0)",
        license: "Datos públicos de FGV; próximas salidas con licencia CC BY 4.0 del Ajuntament de València",
    },
    FeedDef {
        id: "metro-malaga",
        name: "Metro de Málaga",
        operator: "Metro de Málaga",
        mode: TransportMode::Metro,
        realtime: RealtimeKind::None,
        url: "https://metromalaga.es/GTFS/GTFS_METRO_MALAGA.zip",
        approx_size_mb: 1,
        requires_nap_key: false,
        route_types: &[],
        attribution: "Origen de los datos: Metro de Málaga",
        license: "Condiciones de Metro de Málaga (pendientes de confirmar)",
    },
    FeedDef {
        id: "metro-sevilla",
        name: "Metro de Sevilla",
        operator: "Metro de Sevilla",
        mode: TransportMode::Metro,
        realtime: RealtimeKind::None,
        url: "https://metro-sevilla.es/google-transit/google_transit.zip",
        approx_size_mb: 1,
        requires_nap_key: false,
        route_types: &[],
        attribution: "Origen de los datos: Metro de Sevilla",
        license: "Sin licencia escrita del operador; el mismo conjunto está en el NAP",
    },
    FeedDef {
        id: "metro-granada",
        name: "Metro de Granada",
        operator: "Junta de Andalucía (AOPJA)",
        mode: TransportMode::Metro,
        realtime: RealtimeKind::None,
        url: "https://nap.transportes.gob.es/api/Fichero/download/1568",
        approx_size_mb: 2,
        requires_nap_key: true,
        route_types: &[],
        attribution: "Powered by MITRAMS (www.transportes.gob.es) · datos explotados · Metro de Granada (Junta de Andalucía)",
        license: NAP_LIC,
    },
    FeedDef {
        id: "fgc",
        name: "Ferrocarrils de la Generalitat de Catalunya (FGC)",
        operator: "FGC",
        mode: TransportMode::Metro,
        realtime: RealtimeKind::None,
        url: "https://www.fgc.cat/google/google_transit.zip",
        approx_size_mb: 3,
        requires_nap_key: false,
        // 1: metro (L6, L7, L8, L12); 2: trenes S y R. Sin cremalleras, funiculares ni autobuses.
        route_types: &[1, 2],
        attribution: "Origen de los datos: Ferrocarrils de la Generalitat de Catalunya (FGC), CC BY 4.0 · datos modificados por EgTrans",
        license: "CC BY 4.0",
    },
];

pub fn find(id: &str) -> Option<&'static FeedDef> {
    FEEDS.iter().find(|f| f.id == id)
}

impl FeedDef {
    /// Copia pública del mismo fichero oficial, para cuando la fuente no lo da.
    /// Es el archivo histórico de Mobility Database, que guarda el fichero tal
    /// como lo publicó el operador (con la licencia del operador).
    pub fn mirror(&self) -> Option<&'static str> {
        match self.id {
            // El CRTM retiró el acceso público a su GTFS de Metro (HTTP 403,
            // comprobado el 27/12/2026). La copia es la última versión publicada.
            "crtm-metro" => Some("https://files.mobilitydatabase.org/mdb-794/latest.zip"),
            "emt-valencia" => Some("https://files.mobilitydatabase.org/mdb-795/latest.zip"),
            _ => None,
        }
    }
    pub fn info(&self) -> FeedInfo {
        FeedInfo {
            id: self.id.into(),
            name: self.name.into(),
            operator: self.operator.into(),
            mode: self.mode,
            realtime: self.realtime,
            url: self.url.into(),
            approx_size_mb: self.approx_size_mb,
            requires_nap_key: self.requires_nap_key,
            attribution: self.attribution.into(),
            license: self.license.into(),
            installed: false,
            imported_at: None,
            approximate_calendar: false,
            skipped_rows: 0,
            from_mirror: false,
        }
    }
}

/// Modo de transporte a partir del `route_type` GTFS cuando el feed mezcla modos.
pub(crate) fn mode_for(feed_mode: TransportMode, route_type: i64) -> TransportMode {
    match (feed_mode, route_type) {
        (TransportMode::MetroLigero, _) | (_, 0) => TransportMode::MetroLigero,
        (TransportMode::Cercanias | TransportMode::LargaDistancia, _) => feed_mode,
        (_, 1) => TransportMode::Metro,
        _ => feed_mode,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<_> = FEEDS.iter().map(|f| f.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), FEEDS.len());
    }

    #[test]
    fn mirrors_are_public_and_secure() {
        for f in FEEDS {
            // Una copia pública no puede necesitar la clave del usuario.
            assert!(f.mirror().is_none() || !f.requires_nap_key, "{}", f.id);
            for u in [Some(f.url), f.mirror()].into_iter().flatten() {
                assert!(u.starts_with("https://"), "{u}");
            }
        }
    }
}
