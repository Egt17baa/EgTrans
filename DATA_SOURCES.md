# Fuentes de datos y condiciones de reutilización

EgTrans **no aloja ni redistribuye** datos de transporte. Cada dispositivo
descarga los datos directamente de la fuente oficial (o, si no los da, de una
copia pública) y los procesa en local
(se importan a SQLite y se combinan con el tiempo real). Por eso, a efectos de
las licencias, la app muestra **datos explotados** (procesados), no datos en
bruto.

Condiciones revisadas el 12/12/2026 (Mobility Database, el 27/12/2026). Vuelve a revisarlas antes de cada
publicación: los portales pueden cambiarlas.

| Fuente | Qué datos | Condiciones | Atribución que muestra la app |
|---|---|---|---|
| **Renfe** — [data.renfe.com](https://data.renfe.com) ([aviso legal](https://data.renfe.com/legal)) | Horarios GTFS de Cercanías y de AV/LD/MD; tiempo real GTFS-RT (posiciones, retrasos, avisos) | Reutilización comercial y no comercial permitida, sin "compartir igual". Hay que citar la fuente y la fecha de última actualización, no desnaturalizar la información ni dar a entender patrocinio. Sin garantía. Ley 37/2007 y RD 1495/2011. | «Origen de los datos: Renfe Operadora» + hora de actualización |
| **CRTM** — [Licencia de datos abiertos](https://www.crtm.es/licencia-de-uso/) | GTFS de Metro, Metro Ligero (incl. Tranvía de Parla), EMT, interurbanos y urbanos; itinerarios y estaciones de Metro (capas «Datos abiertos: Elementos de la Red de Metro») | Comercial y no comercial permitido. Al **compartir los datos** hay que usar la misma licencia; las obras derivadas que aportan valor pueden licenciarse libremente. Hay que citar al CRTM indicando si los datos son en bruto o explotados («Powered by CRTM» con enlace a crtm.es en apps). No se puede sugerir patrocinio del CRTM. Hay que mantener los metadatos y la información actualizada. Sin garantía. Ley española, tribunales de Madrid. | «Powered by CRTM (www.crtm.es) · datos explotados» |
| **EMT Madrid** — [MobilityLabs, términos de uso](https://mobilitylabs.emtmadrid.es/sip/terms-of-use) | Llegadas en tiempo real (API) | Datos estáticos libres. Los **datos dinámicos** requieren un **identificador personal** que el usuario debe mantener confidencial; EMT puede bloquearlo si hay abuso. Atribución «Powered by EMT de Madrid». Las marcas y logotipos son de EMT (la app no los usa). Al terminar la relación hay que borrar los datos cedidos. | «Powered by EMT de Madrid» |
| **NAP (MITRAMS)** — [Licencia de datos](https://nap.transportes.gob.es/licencia-datos) | GTFS de OUIGO (opcional, con clave del usuario) | Igual que el CRTM («Powered by MITRAMS», datos en bruto o explotados). Si el conjunto tiene una licencia propia del operador, **se aplica la más restrictiva**. | «Powered by MITRAMS (www.transportes.gob.es) · datos explotados» |
| **FGV (Metrovalencia)** — [GTFS público](https://www.metrovalencia.es/google_transit_feed/google_transit.zip) | Horarios GTFS de metro y tranvía de Valencia | FGV lo publica en su web, sin clave y sin una licencia escrita junto al fichero. El mismo conjunto figura en el NAP del Ministerio, cuya [licencia de datos](https://nap.transportes.gob.es/licencia-datos) permite la reutilización citando la fuente. **Pendiente de confirmar con FGV.** | «Origen de los datos: Ferrocarrils de la Generalitat Valenciana (FGV)» |
| **Ajuntament de València** — [datos abiertos, «FGV estacions / estaciones»](https://opendata.vlci.valencia.es/dataset/fgv-estacions-estaciones) | Próximas salidas de cada estación de Metrovalencia (página `geoportal.valencia.es/…/salidas-metro.html`) | **CC BY 4.0**: reutilización comercial y no comercial citando la fuente. | «Próximas salidas: Ajuntament de València – Dades Obertes (CC BY 4.0)» |
| **Ajuntament de València (EMT València)** — [datos abiertos, «Google Transit. Línies, parades, horaris d'autobusos de l'EMT»](https://opendata.vlci.valencia.es/dataset/google-transit-lines-stops-bus-schedules) | Horarios GTFS de los autobuses de la EMT de València | **CC BY 4.0** (ficha del conjunto en el portal). | «Fuente de los datos: Ajuntament de València – Dades Obertes. Licencia CC BY 4.0. Horarios modificados por EgTrans», con la fecha en que se obtuvieron |
| **Generalitat Valenciana** — [dadesobertes.gva.es, «Itinerarios y horarios de los servicios de transporte público interurbano en autobús»](https://dadesobertes.gva.es/es/dataset/tra-hyr-atmv-horaris-i-rutes) | Horarios GTFS de los autobuses interurbanos de la Comunitat Valenciana (sin la zona metropolitana de Valencia); se publica cada día con los 10 días siguientes | **CC BY** (ficha del conjunto). | «Fuente de los datos: Generalitat Valenciana – Dades Obertes (dadesobertes.gva.es). Licencia CC BY 4.0. Horarios modificados por EgTrans», con la fecha en que se obtuvieron |
| **Mobility Database** — [términos](https://mobilitydatabase.org/terms-and-conditions) | Copia de reserva de los GTFS de Metro de Madrid (CRTM) y de la EMT de València, solo si la fuente oficial no los da | El contenido de cada fichero conserva la licencia de su titular (CRTM; Ajuntament de València, CC BY 4.0). Sus términos no hablan expresamente de las copias descargables: **pendiente de confirmar**. | La del titular de los datos y, en la tarjeta de la red, el aviso de que es una copia |
| **Metro de Málaga** — [GTFS](https://metromalaga.es/GTFS/GTFS_METRO_MALAGA.zip) | Horarios GTFS | Metro de Málaga enlaza un PDF «Acceso a datos públicos de Metro Málaga, licencia y condiciones de uso» que hoy da error 404. **Pendiente de revisar esas condiciones.** | «Origen de los datos: Metro de Málaga» |
| **Metro de Sevilla** — [GTFS](https://metro-sevilla.es/google-transit/google_transit.zip) | Horarios GTFS (frecuencias) | Publicado por Metro de Sevilla en su web; el mismo conjunto figura en el NAP con su [licencia de datos](https://nap.transportes.gob.es/licencia-datos). | «Origen de los datos: Metro de Sevilla» |
| **Metro de Granada (Junta de Andalucía)** — vía NAP | Horarios GTFS | Solo en el NAP, con la clave del usuario. [Licencia del NAP](https://nap.transportes.gob.es/licencia-datos). | «Powered by MITRAMS · datos explotados · Metro de Granada (Junta de Andalucía)» |
| **FGC** — [GTFS](https://www.fgc.cat/google/google_transit.zip) | Horarios GTFS de metro (L6, L7, L8, L12) y trenes S y R (sin cremalleras, funiculares ni autobuses) | **CC BY 4.0** (catálogo de datos abiertos de FGC y datos.gob.es). | «Origen de los datos: FGC, CC BY 4.0 · datos modificados por EgTrans» |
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

## Cambios técnicos al importar los datos

Para proteger el dispositivo frente a ficheros dañados o manipulados, la app
aplica estos cambios al importar los horarios (GTFS) y el tiempo real:

- Los nombres de paradas, líneas y destinos, y los códigos y colores, se
  recortan a 200 caracteres.
- Se omiten las filas con identificadores de más de 255 bytes o con algún campo
  de más de 16 KB, y no se tienen en cuenta las fechas anteriores al año 2000
  ni posteriores al 2100.
- Se rechaza el conjunto entero si supera los límites de tamaño (filas de
  256 KB, 2 GB por fichero, 4 GB descomprimidos) o de calendario. En ese caso
  se conservan los datos importados antes.
- Del tiempo real se leen como mucho 1 000 elementos por lista y 200 000 por
  mensaje.
- Se omiten también los horarios de paso con una hora o un orden no válidos y
  las frecuencias no válidas. La tarjeta de cada red en «Datos» indica cuántas
  filas se omitieron por estos motivos en la última importación.
- No se importan los viajes de calendarios que no existen o que no circulan en
  los días que se guardan, ni sus horarios.
- Además, los nombres escritos solo en mayúsculas se muestran con mayúscula
  inicial, y de algunas redes solo se importan ciertos modos (ver más abajo).
- Continuar una descarga cortada no altera los datos: si el fichero cambió
  entre medias, se detecta al comprobar su integridad y se vuelve a descargar
  entero.

Con los datos que publican hoy las fuentes, estos límites no se activan: las
12 redes probadas el 13/12/2026 se importan igual que sin ellos y sin filas
omitidas. Son cambios
técnicos que no alteran el sentido de la información. A efectos de CC BY 4.0 se
indican como modificación (sección 3(a)(1)(B)). Se siguen citando la fuente y
la fecha de actualización.

## Metro de Madrid: fuente oficial retirada

Comprobado el 27/12/2026: el elemento de ArcGIS con el GTFS de Metro
(`5c7f2951962540d69ffe8f640d94c246`) responde HTTP 403 y ya no sale en el
buscador; los de Metro Ligero, EMT, interurbanos y urbanos siguen abiertos. No
se conoce el motivo. La ficha de datos.comunidad.madrid enlaza al mismo
elemento. La app intenta primero la dirección oficial y, si falla, baja la copia
de Mobility Database (versión del CRTM del 27/05/2025, con el calendario
caducado el 27/05/2026): los horarios son aproximados. Si el CRTM los vuelve a
publicar en esa dirección, se usan los suyos sin cambiar la app.

El NAP podría tener también este conjunto (fichero 1134 según Transitland), pero
exige clave y no se ha podido comprobar.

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

## Condiciones de los datos abiertos de València y de la Generalitat

- **Ajuntament de València** ([política de uso](https://www.valencia.es/web/gobierno-abierto/cas/datos-abiertos/reutilizacion/politica-de-uso-datos-abiertos/politica-de-uso)):
  hay que citar la fuente con la fórmula «Fuente de los datos: Ajuntament de
  València – Dades Obertes», indicar la fecha de la última actualización, no
  sugerir que el Ajuntament patrocina o apoya la app y decir que los datos se
  han modificado. EgTrans lo hace en la pantalla de cada parada (con la fecha
  en que se descargaron) y en «Acerca de».
- **Generalitat Valenciana** ([aviso legal](https://portaldadesobertes.gva.es/es/avis-legal)):
  los datos se publican con licencia [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/legalcode.es),
  que exige citar al autor, enlazar la licencia e indicar los cambios. El aviso
  remite al art. 63 del Decreto 105/2017 (vigencia por confirmar).

## Metro de Valencia y otros metros

- **Valencia:** los horarios vienen del GTFS de FGV (una ruta por variante: la
  app las agrupa por número de línea y separa metro y tranvía). Las próximas
  salidas son la página de cada estación que el Ajuntament publica en datos
  abiertos; se lee al abrir la estación y cada 30 s mientras está en pantalla,
  enviando solo el código de la estación. Si la página cambia de formato, se
  muestra «sin previsión» y siguen los horarios.
- **Málaga, Sevilla, Granada y FGC:** solo horarios programados (sin tiempo
  real). Del GTFS de FGC solo se importan el metro y los trenes S y R.
- **Bilbao:** retirado en la 0.10.0. Al actualizar, la app borra sus datos.
- **Barcelona (TMB):** retirado en la 0.7.0. Al actualizar, la app borra sus
  datos y las claves guardadas.

## Fuentes no incluidas y por qué

- **MetroBus y autobuses metropolitanos de Valencia (ATMV), TRAM d'Alacant y
  TRAM de Barcelona:** hay un GTFS descargable sin clave, pero no se ha
  encontrado una licencia escrita que permita reutilizarlo (27/12/2026). La
  Generalitat excluye los de la ATMV de su conjunto de datos abiertos.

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
