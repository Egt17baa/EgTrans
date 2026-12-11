# Fuentes de datos y condiciones de reutilización

EgTrans **no aloja ni redistribuye** datos de transporte. Cada dispositivo
descarga los datos directamente de la fuente oficial y los procesa en local
(se importan a SQLite y se combinan con el tiempo real). Por eso, a efectos de
las licencias, la app muestra **datos explotados** (procesados), no datos en
bruto.

Condiciones revisadas el 10/12/2026. Vuelve a revisarlas antes de cada
publicación: los portales pueden cambiarlas.

| Fuente | Qué datos | Condiciones | Atribución que muestra la app |
|---|---|---|---|
| **Renfe** — [data.renfe.com](https://data.renfe.com) ([aviso legal](https://data.renfe.com/legal)) | Horarios GTFS de Cercanías y de AV/LD/MD; tiempo real GTFS-RT (posiciones, retrasos, avisos) | Reutilización comercial y no comercial permitida, sin "compartir igual". Hay que citar la fuente y la fecha de última actualización, no desnaturalizar la información ni dar a entender patrocinio. Sin garantía. Ley 37/2007 y RD 1495/2011. | «Origen de los datos: Renfe Operadora» + hora de actualización |
| **CRTM** — [Licencia de datos abiertos](https://www.crtm.es/licencia-de-uso/) | GTFS de Metro, Metro Ligero (incl. Tranvía de Parla), EMT, interurbanos y urbanos; itinerarios y estaciones de Metro (capas «Datos abiertos: Elementos de la Red de Metro») | Comercial y no comercial permitido. Al **compartir los datos** hay que usar la misma licencia; las obras derivadas que aportan valor pueden licenciarse libremente. Hay que citar al CRTM indicando si los datos son en bruto o explotados («Powered by CRTM» con enlace a crtm.es en apps). No se puede sugerir patrocinio del CRTM. Hay que mantener los metadatos y la información actualizada. Sin garantía. Ley española, tribunales de Madrid. | «Powered by CRTM (www.crtm.es) · datos explotados» |
| **EMT Madrid** — [MobilityLabs, términos de uso](https://mobilitylabs.emtmadrid.es/sip/terms-of-use) | Llegadas en tiempo real (API) | Datos estáticos libres. Los **datos dinámicos** requieren un **identificador personal** que el usuario debe mantener confidencial; EMT puede bloquearlo si hay abuso. Atribución «Powered by EMT de Madrid». Las marcas y logotipos son de EMT (la app no los usa). Al terminar la relación hay que borrar los datos cedidos. | «Powered by EMT de Madrid» |
| **NAP (MITRAMS)** — [Licencia de datos](https://nap.transportes.gob.es/licencia-datos) | GTFS de OUIGO (opcional, con clave del usuario) | Igual que el CRTM («Powered by MITRAMS», datos en bruto o explotados). Si el conjunto tiene una licencia propia del operador, **se aplica la más restrictiva**. | «Powered by MITRAMS (www.transportes.gob.es) · datos explotados» |
| **FGV (Metrovalencia)** — [GTFS público](https://www.metrovalencia.es/google_transit_feed/google_transit.zip) | Horarios GTFS de metro y tranvía de Valencia | FGV lo publica en su web, sin clave y sin una licencia escrita junto al fichero. El mismo conjunto figura en el NAP del Ministerio, cuya [licencia de datos](https://nap.transportes.gob.es/licencia-datos) permite la reutilización citando la fuente. **Pendiente de confirmar con FGV.** | «Origen de los datos: Ferrocarrils de la Generalitat Valenciana (FGV)» |
| **Ajuntament de València** — [datos abiertos, «FGV estacions / estaciones»](https://opendata.vlci.valencia.es/dataset/fgv-estacions-estaciones) | Próximas salidas de cada estación de Metrovalencia (página `geoportal.valencia.es/…/salidas-metro.html`) | **CC BY 4.0**: reutilización comercial y no comercial citando la fuente. | «Próximas salidas: Ajuntament de València (CC BY 4.0)» |
| **TMB** — [herramientas para desarrolladores](https://tmb.cat/es/tmb-app-y-otras-apps/herramientas-para-desarrolladores) (portal developer.tmb.cat) | GTFS de metro (se importa solo el metro) y próximos trenes (iTransit) | Exigen registro: cada usuario usa **su propio app_id y app_key**. Las condiciones del portal solo se ven con sesión iniciada y no se han podido revisar; el aviso legal general de tmb.cat restringe la reutilización de sus contenidos. **Pendiente de confirmar con TMB antes de publicar en tiendas.** | «Origen de los datos: Transports Metropolitans de Barcelona (TMB)» |
| **OpenFreeMap / OpenStreetMap** — [términos](https://openfreemap.org/tos/) | Teselas del mapa base | Uso comercial permitido, sin límites de visualización. Atribución obligatoria: «© OpenMapTiles» y «Data from OpenStreetMap» (MapLibre la muestra con el botón ⓘ). Peticiones servidas a través de Cloudflare. Ley húngara. | Botón de atribución de MapLibre + «Acerca de» |

## Decisiones de diseño que se derivan

1. **Cada usuario usa su propia cuenta de EMT MobilityLabs.** Los términos
   piden que el identificador sea personal y confidencial, así que la app no
   incluye ninguna clave compartida. Las credenciales se cifran con el Android
   Keystore y solo se envían a `openapi.emtmadrid.es`.
2. **La clave del NAP también es del usuario**, por la misma razón.
3. **Sin redistribución de datos.** No hay servidor ni copia de los ficheros
   GTFS en el repositorio ni en el APK, así que no se activa el "compartir
   igual" de CRTM/NAP. Si en el futuro se ofrece una descarga de datos
   procesados (p. ej. un mirror), habrá que publicarla con la misma licencia.
4. **Al borrar un conjunto de datos** en «Datos» se eliminan todas sus filas de
   la base local, para cumplir el deber de borrado al terminar el uso (EMT).
5. **Información actualizada:** la app indica la fecha de importación de cada
   conjunto, avisa cuando el calendario publicado está caducado y refresca el
   tiempo real cada 20–30 s.
6. **Sin logotipos ni sugerencia de patrocinio.** Solo se usan nombres de
   operadores y colores de línea de forma descriptiva, con un aviso de que la
   app no está afiliada a ningún operador.

## Línea 3 de Metro (itinerarios del CRTM)

El GTFS de Metro del CRTM no se actualiza desde el 30/05/2025 y publica la
línea 3 sin ningún viaje (ni la estación El Casar, abierta el 21/04/2025). Al
actualizar Metro, la app consulta los datos abiertos del CRTM en ArcGIS
(`services5.arcgis.com`, servicio `M4_Red`: tabla de paradas por itinerario y
capa de estaciones) **solo para las líneas sin viajes**, y guarda su recorrido
en orden por sentido, sin horarios. La pantalla de la línea lo indica y remite
al tiempo real del CRTM de cada estación, que para la línea 3 solo da trenes
hacia Moncloa. Si el CRTM corrige el GTFS, se usan sus horarios y esta consulta
deja de hacerse. No se usa la API privada de la app de Metro de Madrid.

## Metro de Valencia y Metro de Barcelona

- **Valencia:** los horarios vienen del GTFS de FGV (una ruta por variante: la
  app las agrupa por número de línea y separa metro y tranvía). Las próximas
  salidas son la página de cada estación que el Ajuntament publica en datos
  abiertos; se lee al abrir la estación y cada 30 s mientras está en pantalla,
  enviando solo el código de la estación. Si la página cambia de formato, se
  muestra «sin previsión» y siguen los horarios.
- **Barcelona:** el GTFS de TMB trae metro y autobuses; solo se importan las
  líneas de metro (`route_type` 1) y sus estaciones. Los códigos de estación del
  tiempo real no coinciden con los del GTFS: al actualizar se descarga la lista
  de estaciones de metro de TMB con sus coordenadas y se usan las que están a
  menos de 150 m de cada parada. TMB pide las claves en la URL: la app solo las
  envía a `api.tmb.cat`, nunca las muestra en los mensajes de error y las guarda
  cifradas en el móvil.

## Fuentes no incluidas y por qué

- **ADIF:** no publica una API abierta de circulaciones en tiempo real. La
  posición de los trenes de Renfe llega por el GTFS-RT de Renfe.
- **OUIGO e iryo (tiempo real):** no publican posición ni retrasos abiertos.
  Los horarios de OUIGO están en el NAP. Para iryo hay que localizar su
  conjunto en el NAP y añadirlo al catálogo (`core/src/catalog.rs`).
- **Metro de Madrid y CRTM (tiempo real):** el CRTM no publica una API
  documentada de tiempos de paso. La app usa el servicio público y sin clave
  que alimenta los widgets de crtm.es
  (`www.crtm.es/widgets/api/GetStopsTimes.php`): solo envía el código de la
  parada, al abrirla y cada 30 s mientras está en pantalla (nunca en segundo
  plano; al deslizar para actualizar, como mucho cada 10 s), y muestra
  «Previsión del CRTM · Powered by CRTM» con enlace a crtm.es. Al no estar
  documentado puede cambiar o dejar de funcionar; se puede desactivar en Datos
  y ajustes. Si falla, siguen los horarios y frecuencias publicados.
