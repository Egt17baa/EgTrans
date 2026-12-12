# Planificador de trayectos y descarga automática — diseño

Estado: aprobado por el usuario (11/12/2026).

Fecha: 11/12/2026 · Versión objetivo: 0.6.0

## Intención

El usuario quiere dos cosas (vídeo de referencia: el planificador de la app oficial de
Metrovalencia):

1. **Que los datos se descarguen solos** en vez de ir a «Datos» y bajar red por red.
2. **Una pestaña «Planificador»**, una función como «Líneas», para calcular trayectos en
   **metro y Cercanías combinando redes** en un mismo viaje (p. ej. Cercanías hasta
   Atocha y luego Metro). Siempre con el aspecto de EgTrans (tema Aurora), nunca copiando
   el diseño, colores ni logotipo de la app de Metrovalencia.

Lo que el usuario ve en el vídeo y quiere tener: origen, destino, fecha y hora, «hora de
salida / llegada», y un resultado con hora de salida y de llegada, línea con su color,
dirección («→ Machado»), duración y la lista de paradas intermedias.

## Objetivos

- Planificar sin conexión con los horarios ya descargados, en el dispositivo (sin servidor).
- Combinar en un viaje: Cercanías (Renfe), Metro de Madrid, Metro Ligero (CRTM),
  Metrovalencia y Metro de Barcelona (si el usuario tiene claves de TMB).
- Dar **varias alternativas**: como mínimo la que llega antes y la de menos transbordos
  (frente de Pareto llegada × transbordos, como RAPTOR).
- Admitir «salir a las…» y «llegar a las…».
- Descargar solos, la primera vez, los trenes y metros que no requieren clave, y
  mantenerlos actualizados en segundo plano.

## No objetivos (de esta versión)

- Autobuses (EMT, interurbanos, urbanos) en el planificador.
- Larga distancia (AVE, OUIGO…) en el planificador: viajes entre ciudades quedan fuera.
- Tiempo real (retrasos) dentro del cálculo; se planifica con horarios programados.
- Origen o destino por dirección o coordenadas libres: se eligen **estaciones**.
- Precios y zonas tarifarias.
- Mapa del trayecto (posible después; la pantalla de línea ya tiene mapa).

## Anti-objetivos (fallaría aunque funcione)

- Inventar horas: si un tramo solo se conoce por frecuencias (Metro de Madrid del CRTM),
  la app debe decir que la hora es aproximada.
- Que la app descargue 180 MB sin preguntar o por datos móviles sin que el usuario lo sepa.
- Copiar la apariencia de la app de Metrovalencia.
- Bloquear la interfaz: el cálculo va en segundo plano y debe tardar poco (objetivo < 2 s
  en un móvil medio para Madrid).

## Restricciones

- Núcleo Rust (rusqlite, UniFFI 0.33); la app solo llama a funciones del núcleo.
- Esquema actual: `stop_times(feed, trip_id, seq, stop_id, arr, dep)` con horas en segundos
  desde el inicio del día de servicio (`timeutil::service_day_base`), `service_dates`,
  `frequencies` (viajes plantilla del CRTM), `untimed_trips` (solo se conoce la primera
  salida), `stops` con `parent`/`location_type`.
- La ventana de horarios es de N días (ajuste «días», 3 por defecto): solo se puede
  planificar dentro de la ventana descargada.
- Sin clave EMT/TMB/NAP compartida: TMB solo con las claves del propio usuario.
- WorkManager no está en el proyecto: hay que añadir `androidx.work:work-runtime-ktx`
  (licencia Apache-2.0; Maven de Google accesible) y anotarlo en NOTICE/licencias.

## Enfoques considerados

1. **RAPTOR multicriterio en el núcleo (elegido).** Por día de servicio, se cargan de la base
   los viajes de las redes de la zona, se agrupan en «patrones» (secuencias de paradas
   iguales) y se hacen rondas (una por transbordo). Da el frente llegada × transbordos y,
   con la versión inversa, «llegar a las…». Funciona sin conexión. Es lo que más trabajo
   lleva.
2. **Connection Scan (CSA).** Más simple, da la llegada más temprana; las alternativas con
   menos transbordos y «llegar a las…» salen peor. Descartado por eso.
3. **Cálculo por frecuencias sin horas reales** (descartado: no diría a qué hora sales) y
   **servidor de terceros** (descartado: EgTrans no tiene servidor y no hay uno abierto
   que encaje).

Descarga: **(elegido)** bajar solos trenes y metros sin clave (~25 MB) y actualizarlos en
segundo plano; autobuses opcionales. Descartado bajarlo todo (~180 MB).

## Diseño decidido

### Núcleo: planificador

Nuevo módulo `planner.rs` con una función pública expuesta por UniFFI en `engine.rs`:

```text
plan_journeys(origin: PlaceRef, destination: PlaceRef, time: i64,
              arrive_by: bool, max_results: u32) -> Vec<Journey>
```

- `PlaceRef { stops: Vec<(feed_id, stop_id)> }` (decisión del diseñador): un **lugar** que
  agrupa las estaciones de todas las redes que están juntas. El buscador las une cuando
  tienen el mismo nombre normalizado y están a menos de 300 m, o cuando el feed las enlaza:
  por ejemplo, «Sol · Metro, Cercanías» o «Atocha · Cercanías, Metro (Atocha Renfe)».
  RAPTOR empieza en todas las paradas del origen y acaba en cualquiera del destino. Los
  andenes se suben a su estación padre. No hay tramos a pie al principio ni al final: el
  usuario elige un lugar, no una dirección.
- Redes que entran: las instaladas cuyo modo sea Cercanías, Metro o Metro Ligero
  (`renfe-cercanias`, `crtm-metro`, `crtm-metro-ligero`, `fgv-metrovalencia`, `tmb-metro`).
  Para no cargar toda España, se limitan las paradas de Cercanías a las que están a menos
  de ~60 km del origen o del destino (los núcleos de Cercanías no se tocan entre sí).
- **Tramos a pie (transbordos):**
  - dentro de una estación (andenes del mismo padre): tiempo mínimo de transbordo fijo
    (propuesta: 3 min; Cercanías 5 min);
  - entre estaciones de redes distintas o de la misma red sin enlace en el feed: a menos de
    300 m en línea recta, tiempo = distancia × 1,3 / 1,2 m/s + 2 min, redondeado al minuto;
  - se calculan al vuelo con el índice `stops_lat` (como `lines.rs` hace con 250 m).
- **Viajes por frecuencias** (CRTM): se expanden a salidas concretas dentro de la ventana de
  búsqueda (de la hora pedida a +3 h) usando `start`, `end`, `headway`; los tramos que vienen
  de ahí se marcan `approximate = true`.
- **`untimed_trips`**: solo se usa su primera salida como salida desde esa parada; no se
  permite subir ni bajar en paradas sin hora (no se inventan horas).
- **Líneas sin horarios** (decisión del usuario, opción 1). Es el caso de la línea 3 de Metro
  de Madrid, que el feed del CRTM publica sin viajes: solo guarda su recorrido en
  `line_itineraries`.
  - **No se usan** para calcular; no se inventan horas.
  - Cuando una estación del origen o del destino está en una de esas líneas (según
    `line_itineraries`, que se puede cruzar con `itineraries::routes_without_trips`), cada
    `Journey` lleva un aviso en `notices: Vec<String>`. Por ejemplo: «La línea 3 no tiene
    horarios en los datos del CRTM; puede haber un camino más corto por ella».
  - La app lo muestra encima de los resultados.
  - Si no hay ningún resultado, se muestra el mismo aviso en vez de «sin trayectos».
- Días de servicio: se consideran el día anterior (viajes después de medianoche) y el del
  día pedido, igual que `queries::departures`.
- **Varias alternativas** (decisión del diseñador): RAPTOR por rango de horas. Se buscan
  salidas sucesivas desde la hora pedida (cada búsqueda empieza un minuto después de la
  salida del mejor resultado anterior) hasta reunir `max_results` (5 por defecto) o cubrir
  2 h. En cada búsqueda se guarda el frente llegada × transbordos. Se descarta solo lo
  dominado en las tres cosas a la vez: sale antes o igual, llega después o igual y tiene
  más transbordos o los mismos. Así, un trayecto directo como Paiporta → Colón da los
  próximos trenes, y un trayecto con alternativas da también la de menos transbordos.
  Orden: por hora de salida («salir a las…») o por llegada descendente («llegar a las…»).

Tipos devueltos:

```text
Journey { departure: i64, arrival: i64, transfers: u32, approximate: bool, legs: Vec<Leg>,
          notices: Vec<String> }
Leg = Ride { feed_id, route_id, line, color, text_color, mode, headsign,
             from: StopRef, to: StopRef, departure: i64, arrival: i64,
             stops: Vec<StopTime>, approximate: bool }
    | Walk { from: StopRef, to: StopRef, seconds: u32, meters: u32 }
StopRef { feed_id, stop_id, name, lat, lon }
StopTime { stop: StopRef, time: i64 }
```

- Errores: origen = destino, estación desconocida, fecha fuera de la ventana descargada
  (mensaje «Descarga horarios para ese día en Datos»), ninguna red instalada.

### Núcleo: búsqueda de estaciones para el planificador

`search_places(query) -> Vec<PlaceHit>` sobre todas las redes de planificación, una
entrada por lugar (estaciones de varias redes agrupadas como arriba; nunca por andén), con
nombre, redes, `PlaceRef` y las líneas que pasan (reutilizando
`stop_routes` y la búsqueda normalizada que ya existe). Debe encontrar «colon» → «Colón».

### App: pestaña «Planificador»

- Nueva pestaña entre «Líneas» y «Paradas», icono de ruta/brújula.
- Formulario: Origen, Destino (buscador de estaciones con las líneas en distintivos de
  color, como en «Líneas»), botón para intercambiar, fecha y hora (por defecto ahora),
  selector «Salir a las / Llegar a las», botón «Calcular».
- «Usar estación cercana» opcional como origen si hay permiso de ubicación (ya se usa en
  «Paradas»).
- Resultados: tarjetas con salida → llegada, duración, transbordos, distintivos de línea
  en orden, y aviso «hora aproximada» si alguna parte lo es.
- Detalle de un trayecto: línea de tiempo vertical con cada tramo (línea, dirección
  «→ destino», paradas intermedias plegables con su hora) y los tramos a pie («Andando
  4 min · 250 m»). Tocar una estación abre su pantalla de parada (salidas en directo).
- Recordar los últimos 5 trayectos buscados (solo en el dispositivo).
- Si no hay ninguna red de planificación instalada: mensaje y botón a «Datos».

### Descarga automática

- **Primera vez** que se abre la app, o la primera vez tras actualizar a 0.6.0, aunque ya
  haya otras redes instaladas (decisión del diseñador): se programa la
  descarga de `renfe-cercanias`, `crtm-metro`, `crtm-metro-ligero`, `fgv-metrovalencia`
  (y `renfe-ld`, que pesa 4 MB y ya se usaba en «En directo»). Se avisa en la pantalla de
  inicio con una barra de progreso («Descargando horarios… 2 de 5»).
- Por datos móviles: la primera descarga sí se hace (son ~25 MB), pero se avisa antes con
  un diálogo de una sola vez «Se van a descargar unos 25 MB de horarios. [Ahora] [Solo con
  wifi]».
  Solo se descargan las redes de planificación que falten. Se guarda en ajustes una marca
  de «descarga inicial hecha» y la lista de redes que el usuario **borró a mano**. Esas
  redes no vuelven a bajarse solas hasta que el usuario las descargue de nuevo. El
  interruptor «Actualizar horarios automáticamente», apagado, impide también la descarga
  inicial.
- **Actualización** con WorkManager (decisión del diseñador):
  - Un trabajo periódico **diario** que solo se ejecuta con wifi (red sin medir) y la
    batería no baja.
  - Vuelve a descargar las redes instaladas cuya ventana de horarios acaba en 2 días o
    menos, incluidas las que el usuario bajó a mano (autobuses también).
  - Con el ajuste «días» = 3 por defecto, esto mantiene siempre al menos mañana disponible.
  - Si la ventana de una red acaba hoy o mañana y no ha habido wifi, no se descarga por
    datos móviles: la app muestra un aviso, «Los horarios de X caducan pronto», con un
    botón «Actualizar ahora».
- **Metro de Barcelona**: se descarga solo en cuanto se guardan y comprueban unas claves
  de TMB válidas.
- **OUIGO** (requiere clave NAP) y autobuses: siguen siendo manuales.
- Ajuste en «Datos»: «Actualizar horarios automáticamente» (activado por defecto), y la
  lista de redes sigue permitiendo descargar o borrar a mano.
- Si una red falla al descargar, se reintenta en la siguiente ejecución; no se borra lo que
  había (la importación ya es transaccional).

### Documentación

- `PRIVACY.md`: la descarga automática contacta con los mismos hosts que la manual; el
  planificador no envía nada (todo local); los trayectos recientes se guardan solo en el
  dispositivo.
- `CHANGELOG.md` v0.6.0, NOTICE y licencias (WorkManager).

## Lo que queda al criterio de quien lo construya

- Estructuras internas de RAPTOR (arrays planos por patrón, índices), y cómo cachear los
  patrones del día entre consultas.
- Iconos, textos menores y la animación de la línea de tiempo, siempre en el estilo Aurora.
- Cómo mostrar la barra de progreso de la primera descarga (en «En directo» o como aviso
  global).
- Pruebas con GTFS sintéticos para el algoritmo (transbordo a pie entre redes, medianoche,
  frecuencias, `arrive_by`, Pareto) y una prueba con los datos reales de Valencia
  (Paiporta → Colón debe dar la línea 7 → Machado, salida 22:38, llegada 22:52 un viernes
  11/12/2026, como en el vídeo, si los horarios descargados coinciden).

## Riesgos

- **Barcelona en Cercanías**: Rodalies de Catalunya puede no estar en el GTFS de Renfe
  Cercanías; hay que comprobarlo con los datos reales antes de prometer Rodalies + Metro.
- **Metro de Madrid** solo tiene frecuencias en el feed del CRTM: las horas de esos tramos
  son aproximadas y se marcan así. La línea 3 no tiene horarios y queda fuera, con aviso.
- **Memoria y tiempo** en Madrid (Cercanías Madrid + Metro + ML): hay que medirlo; si pasa
  de 2 s, cachear los patrones del día.
- Licencias de FGV y TMB siguen pendientes de confirmar (ver DATA_SOURCES.md).
