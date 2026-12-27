# EgTrans — Transportes de España

App Android de código abierto para seguir en directo el transporte público
español: trenes de **Renfe** (Cercanías, AVE, Avlo, Alvia, Intercity, Media
Distancia) en toda España y, en la Comunidad de Madrid, **Metro**, **Metro
Ligero**, **Tranvía de Parla**, autobuses de la **EMT** y **autobuses
interurbanos**.

- **Trenes en directo:** posición en el mapa, retraso, estación actual, vía
  y avisos de incidencias.
- **Próximas salidas** de cualquier estación o parada, con el retraso
  aplicado cuando hay tiempo real.
- **Recorrido de cada viaje:** paradas pasadas y pendientes, con la hora
  estimada en cada una.
- **Llegadas en tiempo real** de Metro, Metro Ligero, interurbanos, urbanos y
  EMT con la previsión del CRTM, y de la EMT con tu cuenta gratuita de
  MobilityLabs si la tienes.
- **Metros de otras ciudades:** Metrovalencia, Metro de Málaga,
  Metro de Sevilla, Metro de Granada y FGC.
- **Planificador:** de una estación a otra con «Todo», «Cercanías» o «Metro»
  (cualquier metro), con transbordos a pie y hasta 5 alternativas y el
  recorrido en el mapa. Se calcula en el móvil, sin conexión.
- **Horarios al día:** se descargan solos la primera vez y se actualizan con
  wifi antes de caducar. Las que pides tú muestran su progreso en una
  notificación; todas se pueden cancelar y, si se corta la conexión, en la
  mayoría de las fuentes continúan donde se quedaron (durante un día).
- **Paradas cercanas** y **favoritas**.
- **Sin servidor:** la app descarga los datos abiertos oficiales y los procesa
  en el móvil, así que los horarios funcionan sin conexión.
- **Apariencia a tu gusto:** modo claro, oscuro o como el sistema, cinco
  estilos de panel y cinco paletas (una con tu color), siempre con contraste
  legible.

**Requisitos:** Android 14 o superior. Los móviles con Android 8 a 13 pueden
usar la v0.2.1.

## Arquitectura

```
┌──────────────────────────────┐
│ Android · Kotlin + Compose   │  android/  (UI, Keystore, MapLibre)
│        ▲  bindings UniFFI    │
├────────┼─────────────────────┤
│ Núcleo Rust (egtrans-core)   │  core/  (GTFS → SQLite, GTFS-RT,
│   ureq+rustls · rusqlite     │          API EMT, cálculo de salidas)
└──────────────────────────────┘
        │ HTTPS directo
        ▼
 Renfe · CRTM · EMT · NAP · OpenFreeMap
```

- `core/`: crate Rust con la lógica. Importa GTFS en streaming (el feed de
  Cercanías tiene 277 MB y se importa en unos 2 s en un PC), combina horarios,
  frecuencias y tiempo real y expone una API con
  [UniFFI](https://mozilla.github.io/uniffi-rs/).
- `android/`: app en Kotlin + Jetpack Compose + Material 3. Gradle compila el
  núcleo con `cargo-ndk` (librerías alineadas a 16 KB) y genera los bindings.

## Fuentes de datos

Ver [DATA_SOURCES.md](DATA_SOURCES.md): Renfe (data.renfe.com), Consorcio
Regional de Transportes de Madrid, EMT MobilityLabs, Punto de Acceso Nacional
y OpenStreetMap/OpenFreeMap. Cobertura y limitaciones:

| Red | Horarios | Tiempo real |
|---|---|---|
| Renfe Cercanías (toda España) | ✅ | ✅ posición, retraso, vía, avisos |
| Renfe AVE / LD / MD | ✅ | ✅ posición y retraso |
| Metro de Madrid | ⚠️ frecuencias aproximadas² | ✅ previsión del CRTM¹ |
| Metro Ligero y Tranvía de Parla | ✅ | ✅ previsión del CRTM¹ |
| EMT Madrid | ✅ | ✅ con tu cuenta MobilityLabs o previsión del CRTM¹ |
| Interurbanos y urbanos de la Comunidad de Madrid | ✅ | ✅ previsión del CRTM¹ |
| OUIGO | ✅ con clave del NAP | ❌ no se publica |
| iryo / ADIF | ❌ | ❌ no hay datos abiertos (ver DATA_SOURCES.md) |

¹ Servicio público del CRTM sin documentar, sin clave: puede cambiar o dejar
de funcionar. Se puede desactivar en Datos y ajustes. Powered by CRTM.

² El CRTM ya no permite descargar el GTFS de Metro (27/12/2026). La app usa la
última copia pública, de mayo de 2025, archivada por Mobility Database.

## Compilar

Ver [docs/PUBLICAR.md](docs/PUBLICAR.md). Resumen:

```bash
cd core && cargo test
cd ../android && ./gradlew :app:assembleDebug -PrustAbis=arm64-v8a
```

## Licencia

Licenciado bajo **MIT** ([LICENSE-MIT](LICENSE-MIT)) **o** **Apache 2.0**
([LICENSE-APACHE](LICENSE-APACHE)), a tu elección. Ver [NOTICE](NOTICE),
[PRIVACY.md](PRIVACY.md) y la [nota jurídica](docs/legal/INFORME_JURIDICO.md).

EgTrans es un proyecto independiente: **no está afiliado** a Renfe, ADIF,
CRTM, Metro de Madrid, EMT, OUIGO, iryo, el Ajuntament de València, EMT
València ni la Generalitat Valenciana. La información puede contener
errores; consulta siempre las fuentes oficiales.
