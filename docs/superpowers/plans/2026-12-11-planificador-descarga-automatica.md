# Planificador y descarga automática — plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** EgTrans v0.6.0: pestaña «Planificador» que combina Cercanías y metros con horarios reales, y descarga y actualización automática de trenes y metros.

**Architecture:**
- **Núcleo Rust:** módulo nuevo `planner/`, con estas piezas:
  - `places` busca lugares, uniendo estaciones de varias redes;
  - `timetable` carga los viajes de un día de servicio, expandiendo las frecuencias;
  - `footpaths` calcula los transbordos a pie;
  - `raptor` es el RAPTOR por rango de horas, con frente llegada × transbordos y la versión inversa para «llegar a las…»;
  - todo se expone por UniFFI en `engine.rs`.
- **Android:**
  - pestaña Compose con un `PlannerViewModel`;
  - la descarga y la actualización van con WorkManager, con su lógica de decisión en una función pura que se puede probar.

**Tech Stack:** Rust (rusqlite, UniFFI 0.33, jiff); Kotlin 2.5, Compose (BOM 2026.12.00), Navigation, DataStore y WorkManager (`androidx.work:work-runtime-ktx`, Apache-2.0).

**Spec:** `docs/superpowers/specs/2026-12-11-planificador-descarga-automatica-design.md`

## Global Constraints

- **Todo en español:** textos de la app, comentarios y mensajes de commit.
- **Commits:** terminar con `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` y `Claude-Session: https://claude.ai/code/session_01Bf3fT2Y5NaBh6V5yEmBsW9`.
- **Redes del planificador:**
  - `renfe-cercanias`, `crtm-metro`, `crtm-metro-ligero`, `fgv-metrovalencia`, `tmb-metro`;
  - no entran autobuses ni larga distancia.
- **Sin horas inventadas:**
  - tramos por frecuencias, `approximate = true`;
  - en `untimed_trips` solo se sube en la primera parada con hora;
  - las líneas sin viajes (línea 3) no se usan y generan un aviso.
- **Transbordos:**
  - dentro de una estación (mismo padre): 180 s, o 300 s si alguna de las dos paradas es de `renfe-cercanias`;
  - a pie, hasta 300 m en línea recta: `ceil_min(m × 1,3 / 1,2 + 120)` segundos, redondeado hacia arriba al minuto.
- **Búsqueda:**
  - Cercanías se limita a paradas a ≤ 60 km del origen o del destino;
  - ventana de 2 h desde la hora pedida (en `arrive_by`, 2 h hacia atrás);
  - `max_results` por defecto 5.
- **Rendimiento:** objetivo < 2 s en Madrid (Cercanías Madrid + Metro + ML) en un móvil medio; medir en el contenedor, donde debe quedar < 1 s.
- **Descarga automática:**
  - redes iniciales: `renfe-cercanias`, `crtm-metro`, `crtm-metro-ligero`, `fgv-metrovalencia`, `renfe-ld`;
  - `tmb-metro`, solo con claves válidas;
  - OUIGO y los autobuses, solo a mano.
- **Actualización:**
  - diaria, solo con wifi (`NetworkType.UNMETERED`) y `requiresBatteryNotLow`;
  - re-descarga las redes instaladas cuya ventana acaba en ≤ 2 días;
  - nunca por datos móviles sin que el usuario lo pida.
- **Claves:** sin claves compartidas; las de TMB solo para `tmb-metro`.
- **Aspecto:** de EgTrans (tema Aurora, `GlassCard`); nada de la apariencia de la app de Metrovalencia.
- **Versión:** 0.6.0 (`versionCode` 9; `core/Cargo.toml` 0.6.0).
- **Comprobaciones:**
  - núcleo (desde `core/`): `cargo fmt --check`, `cargo clippy -q --offline --all-targets -- -D warnings`, `cargo test -q --offline`;
  - Android: `export ANDROID_HOME=/opt/android-sdk; cd android && ./gradlew -q --offline :app:assembleDebug :app:lintDebug :app:testDebugUnitTest`. El lint admite solo los 5 avisos actuales: 3 `AutoboxingStateCreation`, 1 `ChromeOsAbiSupport` y 1 `OldTargetApi`.

## Review Focus

1. **Viaje pasada la medianoche** (salir a las 23:50 con trenes a las 00:10, que en el GTFS figuran como 24:10:00 del día anterior): deben salir trenes y no «sin trayectos». Lo cubre la prueba `plans_across_midnight` de la tarea 4.
2. **Fecha fuera de la ventana descargada** (planificar para dentro de 10 días): error claro «Descarga horarios para ese día en Datos» y no una lista vacía. Lo cubre `date_outside_window_is_an_error` (tarea 4).
3. **Origen y destino en el mismo lugar agrupado** (Sol Metro → Sol Cercanías): error «El origen y el destino son el mismo lugar». Lo cubre `same_place_is_an_error` (tarea 4).
4. **Red borrada a mano**: la actualización automática no debe volver a bajarla. Lo cubre `AutoSyncPlanTest.borradaAManoNoSeVuelveABajar` (tarea 7).
5. **Sin wifi y ventana a punto de caducar**: no se descarga nada; la app muestra el aviso. Lo cubre `AutoSyncPlanTest.sinWifiSoloAvisa` (tarea 7).

---

### Task 1: Lugares del planificador (búsqueda con estaciones agrupadas)

**Files:**
- Create: `core/src/planner/mod.rs`, `core/src/planner/places.rs`
- Modify: `core/src/lib.rs` (`pub mod planner;`)
- Test: `core/tests/planner.rs` (nuevo, con los ZIP sintéticos y las funciones `setup_*`)

**Interfaces:**
- Produces (en `planner/mod.rs`, todo con `#[derive(Debug, Clone, PartialEq, uniffi::Record)]`):
  - `PlaceStop { feed_id: String, stop_id: String }`
  - `PlaceRef { stops: Vec<PlaceStop> }`
  - `PlaceHit { name: String, place: PlaceRef, lines: Vec<crate::lines::TransferLine>, lat: f64, lon: f64 }`
  - `pub const PLANNER_FEEDS: [&str; 5]`
  - `pub fn search_places(conn: &Connection, query: &str, limit: u32) -> Result<Vec<PlaceHit>>`
  - `pub(crate) fn resolve(conn: &Connection, place: &PlaceRef) -> Result<Vec<(String, String)>>`: expande el lugar a paradas con hora, es decir, la estación y sus andenes `location_type` 0. Si el lugar está vacío o tiene una parada desconocida, devuelve `CoreError::NotFound`.
- Regla de agrupación: estaciones (las que tienen `parent` nulo y `location_type` 0 o 1) de redes de `PLANNER_FEEDS` con el mismo `normalize(name)`, o con un nombre que contiene al otro (para casos como «Atocha» y «Atocha Renfe»), a ≤ 300 m entre sí.
  - Nombre del lugar: el más corto.
  - Distintivos: las líneas de todas sus estaciones, sin repetir.
  - Orden: igual que `queries::search_stops`.

- [ ] **Step 1: Escribir las pruebas en `core/tests/planner.rs`.** Fixture: ZIP de `crtm-metro` y de `renfe-cercanias` con una estación «Sol» en cada uno a 80 m, y una «Atocha» (Cercanías) junto a «Atocha Renfe» (Metro) a 150 m, más paradas aisladas.
  - `search_groups_stations_of_different_networks`: `search_places("sol", 10)` devuelve 1 hit, de nombre «Sol», cuyo `place.stops` tiene 2 entradas (de `crtm-metro` y de `renfe-cercanias`), y cuyos `lines` incluyen la línea de metro y la de Cercanías.
  - `search_groups_names_that_contain_each_other`: `search_places("atocha", 10)` devuelve 1 hit con 2 paradas.
  - `search_ignores_networks_outside_the_planner`: una parada de `emt-madrid` llamada «Sol» no aparece.
  - `resolve_expands_platforms`: `resolve` de «Sol» incluye los andenes hijos y nunca devuelve `location_type` 1.
- [ ] **Step 2:** Run `cargo test -q --offline --test planner`. Expected: FAIL, no compila (`planner` no existe).
- [ ] **Step 3:** Implementar `planner/mod.rs` (tipos y constante) y `planner/places.rs`. Reutilizar `text::normalize`, `lines::bbox`, `queries::haversine_m` y la consulta de distintivos de `lines::Transfers::badge`; si hace falta, hacerla `pub(crate)`.
- [ ] **Step 4:** Run `cargo test -q --offline --test planner`. Expected: PASS. Después, las tres comprobaciones del núcleo, en verde.
- [ ] **Step 5:** Commit «Planificador: búsqueda de lugares con estaciones agrupadas».

### Task 2: Horario del día (viajes con hora, frecuencias y viajes sin hora)

**Files:**
- Create: `core/src/planner/timetable.rs`
- Test: pruebas unitarias en el mismo fichero, más una de integración en `core/tests/planner.rs`.

**Interfaces:**
- Produces:
  - `pub(crate) struct TripRun { feed: String, trip_id: String, route_id: String, headsign: Option<String>, stops: Vec<(String /*stop_id*/, i64 /*arr epoch*/, i64 /*dep epoch*/)>, board_from: usize, approximate: bool }`
  - `pub(crate) fn load_runs(conn: &Connection, feeds: &[&str], from: i64, to: i64, keep_stop: &dyn Fn(&str, &str) -> bool) -> Result<Vec<TripRun>>`. Devuelve los viajes que pasan por alguna parada aceptada por `keep_stop(feed, stop_id)` con alguna salida dentro de [from, to]. Recorre los días de servicio `local_date(from) − 1` hasta `local_date(to)`, y los tiempos son `service_day_base(date) + segundos`.
- Reglas:
  - **Frecuencias:** se crea una `TripRun` por cada salida `start + k·headway ≤ end` que cae en la ventana, desplazando los tiempos del viaje plantilla. Lleva `approximate = true`.
  - **`untimed_trips`:** `board_from = first_seq` (índice en `stops`) y solo se guardan las paradas hasta ese índice inclusive; después no hay horas fiables.
  - **Calendario aproximado** (`feeds.approx_calendar = 1`): `approximate = true` en todos sus viajes.

- [ ] **Step 1: Pruebas.**
  - `frequencies_are_expanded_inside_the_window`: plantilla de 08:00 a 09:00 cada 600 s y ventana 08:05–08:35. Salen 3 runs (08:10, 08:20 y 08:30), todas `approximate`.
  - `previous_service_day_trips_after_midnight`: viaje del día D con `dep` 24:10:00 y ventana D+1 00:00–00:30. Sale, con la hora en epoch del D+1 00:10.
  - `untimed_trip_only_boards_at_first_timed_stop`.
  - `stops_outside_keep_are_not_loaded`.
- [ ] **Step 2:** Run `cargo test -q --offline --lib planner::timetable`. Expected: FAIL.
- [ ] **Step 3:** Implementar `load_runs`, con consultas SQL por feed y día de servicio, como en `queries::departures`.
- [ ] **Step 4:** Run `cargo test -q --offline`. Expected: PASS, todo verde.
- [ ] **Step 5:** Commit «Planificador: horario del día con frecuencias y viajes sin hora».

### Task 3: Transbordos a pie

**Files:**
- Create: `core/src/planner/footpaths.rs`

**Interfaces:**
- Produces:
  - `pub(crate) fn walk_seconds(meters: f64) -> u32`
  - `pub(crate) const SAME_STATION_S: u32 = 180;` y `pub(crate) const SAME_STATION_CERCANIAS_S: u32 = 300;`
  - `pub(crate) struct Footpath { to: usize, seconds: u32, meters: u32 }`
  - `pub(crate) fn footpaths(stops: &[StopNode]) -> Vec<Vec<Footpath>>`, donde `StopNode { feed: String, stop_id: String, parent: Option<String>, lat: f64, lon: f64 }` se define en `planner/mod.rs`.
- Reglas:
  - Mismo `feed` y mismo `parent` (o uno es padre del otro): tiempo fijo según la constante y `meters` = distancia real.
  - En cualquier otro caso, a ≤ 300 m: `walk_seconds`.
  - Para no cruzar todas las parejas, se ordena por latitud y se hace una ventana deslizante, como el `bbox` de `lines.rs`.

- [ ] **Step 1: Pruebas.**
  - `walk_seconds_rounds_up_to_the_minute`: 0 → 120, 100 → 240, 300 → 480.
  - `platforms_of_the_same_station_use_fixed_time`: Metro → 180; si una de las paradas es de Cercanías → 300.
  - `stations_further_than_300_m_are_not_linked`.
- [ ] **Step 2:** Run `cargo test -q --offline --lib planner::footpaths`. Expected: FAIL.
- [ ] **Step 3:** Implementar.
- [ ] **Step 4:** Run `cargo test -q --offline`. Expected: PASS.
- [ ] **Step 5:** Commit «Planificador: transbordos a pie».

### Task 4: RAPTOR, alternativas, «llegar a las…» y trayectos

**Files:**
- Create: `core/src/planner/raptor.rs`
- Modify: `core/src/planner/mod.rs` (tipos `Journey`, `Leg`, `StopRef`, `StopTime` y la función `plan`)
- Test: `core/tests/planner.rs`

**Interfaces:**
- Consumes: `resolve` (tarea 1), `load_runs` (tarea 2), `footpaths` y `walk_seconds` (tarea 3).
- Produces (UniFFI):
  - `StopRef { feed_id: String, stop_id: String, name: String, lat: f64, lon: f64 }` (Record)
  - `StopTime { stop: StopRef, time: i64 }` (Record)
  - `enum Leg { Ride { feed_id, route_id, line, color: Option<String>, text_color: Option<String>, mode: TransportMode, headsign: String, from: StopRef, to: StopRef, departure: i64, arrival: i64, stops: Vec<StopTime>, approximate: bool }, Walk { from: StopRef, to: StopRef, seconds: u32, meters: u32 } }` (Enum)
  - `Journey { departure: i64, arrival: i64, transfers: u32, approximate: bool, legs: Vec<Leg>, notices: Vec<String> }` (Record)
  - `pub fn plan(conn: &Connection, origin: &PlaceRef, destination: &PlaceRef, time: i64, arrive_by: bool, max_results: u32) -> Result<Vec<Journey>>`
- Reglas:
  - **Rondas:** como mucho 5 (4 transbordos).
  - **Estaciones de partida:**
    - hacia delante, se empieza en todas las paradas del origen a la hora `time`;
    - en `arrive_by`, RAPTOR inverso desde el destino con llegada ≤ `time`.
  - **Varias salidas:** tras cada búsqueda, se vuelve a buscar 60 s después de la salida del mejor resultado (en `arrive_by`, 60 s antes de su llegada). Se para al tener `max_results` o al salir de la ventana de 2 h.
  - **Resultados que se descartan:** los que salen antes o a la vez, llegan después o a la vez y tienen los mismos transbordos o más.
  - **Orden de los resultados:** por salida ascendente; en `arrive_by`, por llegada descendente.
  - **Tramos a pie:**
    - no se permiten dos seguidos;
    - entre dos tramos en tren va como mucho uno;
    - un tramo a pie de 0 m dentro de la misma estación no se muestra como `Walk` si los dos viajes son del mismo andén.
  - **Paradas intermedias:** `Ride.stops` incluye la de origen y la de destino del tramo. `line` = `short_name` de la ruta o, si no tiene, `long_name`. `headsign` = `trips.headsign` o, si no tiene, el nombre de la última parada.
  - **Aviso de líneas sin horarios:** si alguna estación del origen o del destino aparece en `line_itineraries` de una ruta sin viajes (`itineraries::routes_without_trips`), se añade a `notices` de cada `Journey` el texto «La línea {short_name} no tiene horarios en los datos del CRTM; puede haber un camino más corto por ella.». Si no hay resultados y hay aviso, se devuelve `CoreError::NotFound { msg: <aviso> }`.
  - **Errores:**
    - el origen y el destino comparten alguna parada, o son el mismo grupo: `CoreError::data("El origen y el destino son el mismo lugar")`;
    - `local_date(time)` fuera de `[window_start, window_end]` en todas las redes del origen y del destino: `CoreError::data("Descarga horarios para ese día en Datos")`;
    - sin resultados: `CoreError::NotFound { msg: "No hay trayectos en las próximas 2 horas" }`.
  - **Ámbito de Cercanías:** `keep_stop` acepta las paradas de Cercanías a ≤ 60 km del centro del origen o del destino. El resto de redes se aceptan siempre que estén instaladas.

- [ ] **Step 1: Pruebas en `core/tests/planner.rs`** (ZIP sintéticos de `renfe-cercanias`, `crtm-metro` y `fgv-metrovalencia`, con día 11/12/2026):
  - `direct_trip_lists_next_departures`: línea con salidas cada 10 min y `max_results` 3. Da 3 trayectos de 1 tramo con 0 transbordos y salidas 10 min separadas.
  - `combines_cercanias_and_metro_with_a_walk`: de Cercanías A a la estación Metro Z, sin línea directa. Da un trayecto `[Ride (renfe-cercanias), Walk (≤ 300 m, segundos = walk_seconds), Ride (crtm-metro)]` con 1 transbordo.
  - `keeps_fewer_transfers_alternative`: un directo lento (60 min) y una opción con 1 transbordo que llega 20 min antes. Salen los dos.
  - `arrive_by_returns_latest_departure`: llegar a las 09:00. La primera opción llega como mucho a las 09:00 y es la que sale más tarde.
  - `plans_across_midnight`: a las 23:50, con un viaje a las 24:10:00 del día de servicio. Lo encuentra.
  - `frequency_legs_are_approximate`: en `crtm-metro` con `frequencies.txt`, `Journey.approximate == true`.
  - `untimed_trip_is_not_boarded_mid_route`.
  - `line_without_trips_adds_a_notice`: el destino está en el `line_itineraries` de una ruta sin viajes; los `notices` contienen «La línea 3 no tiene horarios».
  - `same_place_is_an_error`, `date_outside_window_is_an_error` y `unknown_stop_is_not_found`.
  - `ride_lists_intermediate_stops_in_order`.
- [ ] **Step 2:** Run `cargo test -q --offline --test planner`. Expected: FAIL.
- [ ] **Step 3:** Implementar `raptor.rs`.
  - Las estructuras internas quedan a tu criterio. Recomendado: agrupar las `TripRun` por patrón (misma secuencia de paradas), con índices `u32` y arrays planos por patrón ordenados por salida, y guardar etiquetas por ronda para reconstruir el camino.
  - Implementar `plan` en `mod.rs`.
- [ ] **Step 4:** Run `cargo test -q --offline`. Expected: PASS, más clippy y fmt limpios.
- [ ] **Step 5:** Commit «Planificador: RAPTOR con alternativas, llegada y avisos».

### Task 5: API del motor, versión y prueba con datos reales

**Files:**
- Modify: `core/src/engine.rs`, `core/Cargo.toml` y `Cargo.lock` (0.6.0)
- Create (temporal, se borra antes del commit): `core/examples/planificar_tmp.rs`

**Interfaces:**
- Produces (en `#[uniffi::export] impl EgTrans`):
  - `pub fn search_places(&self, query: String, limit: u32) -> Result<Vec<PlaceHit>>`
  - `pub fn plan_journeys(&self, origin: PlaceRef, destination: PlaceRef, time: i64, arrive_by: bool, max_results: u32) -> Result<Vec<Journey>>`. Usa la conexión con `lock(&self.conn)`, igual que `lines`.

- [ ] **Step 1: Prueba.** `engine_plans_with_the_public_api` en `core/tests/planner.rs`: crear `EgTrans::new(tmp)`, importar los ZIP con `import_feed_file`, llamar a `search_places` y a `plan_journeys`, y comprobar que sale ≥ 1 trayecto.
- [ ] **Step 2:** Run. Expected: FAIL (el método no existe).
- [ ] **Step 3:** Implementar los métodos y subir la versión a 0.6.0.
- [ ] **Step 4:** Run las comprobaciones del núcleo. Expected: PASS.
- [ ] **Step 5: Datos reales**, con el ejemplo temporal y los datos descargados en el scratchpad:
  - (a) **Metrovalencia, Paiporta → Colón**, viernes 11/12/2026 a las 22:33: anotar lo que salga. Si los horarios coinciden con el vídeo, debe ser la línea 7 → Machado, de 22:38 a 22:52.
  - (b) **Madrid, Cercanías + Metro + ML:** medir el tiempo de `plan_journeys` de «Guadalajara» a «Sol» y de «Aluche» a «Nuevos Ministerios». Si pasa de 1 s en el contenedor, cachear los patrones del día en `EgTrans`, con una clave (fecha, redes, `imported_at`).
  - (c) **Rodalies:** comprobar si el GTFS de `renfe-cercanias` tiene paradas en Barcelona (lat 41,3–41,5). Anotarlo para el informe final.
  - Borrar el ejemplo.
- [ ] **Step 6:** Commit «Motor: planificador y búsqueda de lugares; versión 0.6.0».

### Task 6: Pestaña «Planificador» en la app

**Files:**
- Create: `android/app/src/main/java/es/egtrans/app/ui/planner/PlannerViewModel.kt`, `PlannerScreen.kt`, `JourneyDetail.kt` y `PlannerFormat.kt` (funciones puras)
- Modify: `data/Repository.kt`, `data/SettingsStore.kt` (trayectos recientes) y `MainActivity.kt` (pestaña y rutas)
- Test: `android/app/src/test/java/es/egtrans/app/ui/planner/PlannerFormatTest.kt`, `RecentTripsTest.kt`

**Interfaces:**
- Consumes: `searchPlaces` y `planJourneys` (tarea 5), y los tipos generados `PlaceHit`, `PlaceRef`, `Journey` y `Leg`.
- Produces:
  - `Repository.searchPlaces(query: String): List<PlaceHit>`
  - `Repository.planJourneys(origin: PlaceRef, destination: PlaceRef, timeEpoch: Long, arriveBy: Boolean): List<Journey>`
  - `PlannerFormat`:
    - `fun durationText(seconds: Long): String`: «14 min», «1 h 05 min»;
    - `fun transfersText(n: Int): String`: «Directo», «1 transbordo», «2 transbordos»;
    - `fun walkText(seconds: Long, meters: Long): String`: «Andando 4 min · 250 m».
  - `SettingsStore`:
    - `recentTrips: Flow<List<RecentTrip>>` y `suspend fun addRecentTrip(t: RecentTrip)`, con un máximo de 5, sin repetir (el último va primero);
    - `RecentTrip(originName, originStops: List<Pair<String,String>>, destName, destStops)`, serializado como texto con `RecentValue`, si encaja; si no, con un formato propio y escapes. Guardado solo en el dispositivo.
  - Pestaña `Tab("planner", "Planificador", Icons.Filled.AltRoute)` entre «Líneas» y «Paradas».
- **Interfaz (Aurora, `GlassCard`):**
  - Campos Origen y Destino con búsqueda: cada resultado muestra el nombre y los distintivos de línea de colores, como en «Líneas».
  - Botón para intercambiar origen y destino.
  - Fecha y hora con los selectores de Material 3, por defecto «ahora».
  - Selector «Salir a las / Llegar a las» y botón «Calcular».
  - Opción «Estación cercana»: usa `nearby_stops`, si ya hay permiso de ubicación; no se pide el permiso aquí.
  - Debajo, los trayectos recientes.
  - Tarjetas de resultado con: «22:38 → 22:52», duración, transbordos, distintivos en orden y la etiqueta «hora aproximada» si `approximate`.
  - Los `notices` se muestran encima de los resultados.
  - Detalle (`JourneyDetail`):
    - línea de tiempo vertical;
    - por cada `Ride`: distintivo, «→ {headsign}», hora de salida y de llegada, y las paradas intermedias plegadas con su hora;
    - los `Walk`, con `walkText`;
    - tocar una estación abre `Routes.stop(feed, stop)`;
    - el botón atrás vuelve a los resultados.
  - Sin ninguna red del planificador instalada: el texto «Descarga horarios de trenes o metro para planificar» y un botón a «Datos».
  - Los errores del núcleo se muestran con `userMessage()`.
  - El estado vive en `PlannerViewModel`, para no perder los resultados al volver de una parada.
  - El cálculo va en `Dispatchers.IO` mediante `Repository`.
- **Accesibilidad:** cada tarjeta lleva una descripción para TalkBack («Sale 22:38, llega 22:52, 14 minutos, directo, línea 7»).

- [ ] **Step 1: Pruebas.**
  - `PlannerFormatTest`: `durationText(840) == "14 min"`, `durationText(3900) == "1 h 05 min"`, `transfersText(0) == "Directo"`, `transfersText(2) == "2 transbordos"`, `walkText(240, 250) == "Andando 4 min · 250 m"`.
  - `RecentTripsTest`: al añadir 6 trayectos quedan 5; al repetir uno, pasa al principio sin duplicarse; los nombres con «|» o «;» sobreviven al guardarlos y leerlos.
- [ ] **Step 2:** Run `./gradlew -q --offline :app:testDebugUnitTest --tests '*Planner*' --tests '*RecentTrips*'`. Expected: FAIL.
- [ ] **Step 3:** Implementar el formato, los recientes, el repositorio, el ViewModel, las pantallas y la navegación.
- [ ] **Step 4:** Run la compilación y las pruebas completas de Android. Expected: PASS, y el lint con solo los 5 avisos conocidos.
- [ ] **Step 5:** Commit «App: pestaña Planificador».

### Task 7: Descarga y actualización automáticas

**Files:**
- Modify: `android/gradle/libs.versions.toml` (`work = "<última estable 2.x>"`, `androidx-work-runtime-ktx`), `android/app/build.gradle.kts`, `android/gradle/verification-metadata.xml` (regenerar con `./gradlew --write-verification-metadata sha256 :app:assembleDebug`, con red; revisar el diff: solo entradas de `androidx.work` y sus dependencias nuevas)
- Create: `data/AutoSync.kt` (función pura), `data/SyncWorker.kt` (`CoroutineWorker`), `data/AutoSyncScheduler.kt`
- Modify: `SettingsStore.kt` (claves `auto_sync` por defecto true, `auto_inicial_hecha`, `redes_borradas_a_mano`), `DataScreen.kt` (interruptor; borrar a mano añade la red a la lista y descargarla a mano la quita; al verificar las claves de TMB se pone `tmb-metro` en cola), `EgTransApp.kt` (programar el trabajo periódico), `MainActivity.kt` o `LiveScreen.kt` (barra de progreso de la primera descarga, aviso de caducidad con «Actualizar ahora» y diálogo de datos móviles)
- Test: `android/app/src/test/java/es/egtrans/app/data/AutoSyncPlanTest.kt`

**Interfaces:**
- Produces:
  - `data class FeedState(val id: String, val installed: Boolean, val windowEnd: LocalDate?, val requiresKey: Boolean, val keyAvailable: Boolean)`
  - `data class AutoSyncInput(val today: LocalDate, val autoSync: Boolean, val initialDone: Boolean, val deletedByUser: Set<String>, val unmetered: Boolean, val userConfirmedMobile: Boolean, val feeds: List<FeedState>)`
  - `data class AutoSyncPlan(val download: List<String>, val expiringNotice: List<String>, val askMobileConfirmation: Boolean, val markInitialDone: Boolean)`
  - `fun planAutoSync(input: AutoSyncInput): AutoSyncPlan`
- Reglas de `planAutoSync`:
  - Con `autoSync = false`: el plan está vacío.
  - Mientras no se ha hecho la descarga inicial (`!initialDone`): se descargan las redes iniciales que no estén instaladas ni en `deletedByUser`, más `tmb-metro` si tiene clave.
    - Si `!unmetered && !userConfirmedMobile`: `askMobileConfirmation = true` y no se descarga nada.
    - Si la descarga sigue adelante: `markInitialDone = true`.
  - Una vez hecha la descarga inicial: se vuelven a descargar las redes instaladas con `windowEnd ≤ today + 2`, solo si `unmetered`. Sin wifi, las que tengan `windowEnd ≤ today + 1` van a `expiringNotice`.
  - Las redes que requieren clave y no la tienen nunca se descargan.
- `SyncWorker`:
  - lee el estado (`repo.feeds()`, ajustes y conectividad), llama a `planAutoSync` y ejecuta `repo.syncFeed` para cada red, una a una;
  - si una red falla, la registra y sigue con las demás (`Result.success`, y `Result.retry()` solo si fallaron todas por red);
  - informa del progreso con `setProgress` («2 de 5»).
- Programación:
  - `PeriodicWorkRequest` diario con `Constraints(UNMETERED, batteryNotLow)` y nombre único `actualizar-horarios` (`KEEP`);
  - la descarga inicial es un `OneTimeWorkRequest` con `NetworkType.CONNECTED`, que solo se encola cuando el plan no pide confirmación o el usuario ya aceptó;
  - textos del diálogo: «Se van a descargar unos 25 MB de horarios.», con los botones «Ahora» y «Solo con wifi».
- La descarga manual y la automática no se pisan: se usa el `Mutex` del repositorio si ya existe; si no, se añade un `Mutex` a `Repository.syncFeed`.

- [ ] **Step 1: Pruebas en `AutoSyncPlanTest`.**
  - `primeraVezDescargaLasRedesInicialesConWifi`
  - `primeraVezSinWifiPideConfirmacion`
  - `borradaAManoNoSeVuelveABajar`
  - `tmbSoloConClave`
  - `actualizaLasQueCaducanEnDosDias`
  - `sinWifiSoloAvisa`
  - `desactivadoNoHaceNada`
  - `ouigoYAutobusesNuncaSeDescarganSolos`
- [ ] **Step 2:** Run `./gradlew -q --offline :app:testDebugUnitTest --tests '*AutoSyncPlanTest'`. Expected: FAIL.
- [ ] **Step 3:** Añadir WorkManager. Es la única vez que Gradle se ejecuta sin `--offline`: `./gradlew -q :app:dependencies` para descargarlo y después regenerar la verificación. Implementar el resto.
- [ ] **Step 4:** Run la compilación y las pruebas completas de Android. Expected: PASS, y el lint con solo los 5 avisos conocidos.
- [ ] **Step 5:** Commit «App: descarga y actualización automáticas de horarios».

### Task 8: Documentación y versión de la app

**Files:**
- Modify: `android/app/build.gradle.kts` (`versionCode` 9 y `versionName` «0.6.0»), `CHANGELOG.md` (sección 0.6.0 «Sin publicar»), `PRIVACY.md` (versión 6), `NOTICE` y `android/app/src/main/assets/licenses/egtrans.txt` (línea «WorkManager (AndroidX) — Apache-2.0»), `README.md` (si enumera las funciones)
- **`PRIVACY.md`, qué añadir:**
  - La descarga automática usa los mismos hosts que la manual.
  - El planificador no envía nada: todo se calcula en el dispositivo.
  - Los trayectos recientes se guardan solo en el dispositivo y se borran con los datos de la app.

- [ ] **Step 1:** Editar los documentos y la versión.
- [ ] **Step 2:** Run las comprobaciones completas del núcleo y de Android. Expected: PASS.
- [ ] **Step 3:** Commit «Documentación y versión 0.6.0» y push a `claude/gracious-carson-qqn63y`.

### Task 9: Revisión independiente y auditoría

- [ ] **Step 1:** Subagente revisor en modelo opus, con el rango completo de la rama: revisión de código (Rust y Kotlin), seguridad y privacidad, y atención especial a la lista de Review Focus.
- [ ] **Step 2:** Corregir con TDD los hallazgos críticos e importantes. Los menores, al informe.
- [ ] **Step 3:** Commit, push e informe al usuario en español:
  - resultados con datos reales (Valencia, Madrid y si hay Rodalies);
  - riesgos;
  - decisiones tomadas.
