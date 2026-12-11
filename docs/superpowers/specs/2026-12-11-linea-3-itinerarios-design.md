# Línea 3 de Metro con los itinerarios del CRTM (v0.4.2)

## Intención

La línea 3 de Metro de Madrid aparece en EgTrans como «Sin viajes en los datos
oficiales». El GTFS de Metro del CRTM no se actualiza desde el 30/05/2025 y no
trae viajes de la L3 (ni la estación El Casar, abierta el 21/04/2025). El usuario
quiere que la L3 funcione «de todas las maneras posibles».

## Qué se sabe (comprobado el 11/12/2026)

- Datos abiertos del CRTM en ArcGIS, servicio `M4_Red`:
  - tabla 5 `M4_ParadasPorItinerario`: por línea (`IDFLINEA` = `route_id` del
    GTFS, p. ej. `4__3___`), itinerario (`IDFITINERARIO`), sentido (`SENTIDO`),
    orden (`NUMEROORDEN`), estación (`IDFESTACION`, p. ej. `4_43`) y nombre;
  - capa 0 `M4_Estaciones`: nombre y coordenadas de cada estación (`IDESTACION`).
- La L3 tiene ahí sus 19 estaciones en orden y en los dos sentidos.
- El tiempo real del CRTM (`GetStopsTimes`) funciona en las estaciones de la L3
  con el código `4_<estación>`, pero solo da trenes hacia Moncloa.
- No hay horarios abiertos de la L3 en ninguna fuente.

## Objetivos

- La L3 (y cualquier línea de Metro que el GTFS publique sin viajes) muestra sus
  estaciones en orden por sentido, con mapa y transbordos.
- Sus estaciones aparecen como transbordo en las demás líneas y en la búsqueda
  «Pasa por».
- La estación El Casar existe en la app.
- Cada estación abre su pantalla con el tiempo real del CRTM.
- La app explica que no hay horarios oficiales y que el CRTM no da tiempo real
  hacia El Casar (el aviso es genérico: «puede faltar algún sentido»).

## No objetivos y antiobjetivos

- No inventar horarios ni frecuencias.
- No usar la API privada de la app de Metro de Madrid.
- No sustituir datos del GTFS cuando sí trae viajes: el itinerario solo cubre
  líneas sin viajes. Si el CRTM corrige el GTFS, se usan sus horarios.
- Un fallo de la descarga del itinerario nunca hace fallar la actualización de
  Metro.

## Enfoques considerados

- **A (elegido por el usuario):** al actualizar Metro, descargar del CRTM el
  itinerario de las líneas sin viajes y guardarlo junto al feed.
- B: lista fija de la L3 dentro de la app. Descartado: se queda desfasada.
- C: API privada de Metro de Madrid. Descartado: no es dato abierto.

## Diseño

- Núcleo (Rust), módulo nuevo `itineraries`:
  - URL de consulta con los `route_id` validados (`[A-Za-z0-9_]`), `f=json`,
    sin geometría; estaciones con `outSR=4326`.
  - Análisis defensivo de las respuestas (campos validados, coordenadas dentro
    de un recuadro de España, nombres acotados), igual que `crtm.rs`.
  - Tabla nueva `line_itineraries(feed, route_id, itinerary, direction, seq,
    stop_id)`, borrada con el feed.
  - Cada estación se enlaza con la parada del GTFS `par_<código>` o
    `est_<código>`; si no existe (El Casar), se crea `par_<código>` con los datos
    de `M4_Estaciones`. Se añaden sus filas a `stop_routes`.
  - El nombre largo de la línea se toma del itinerario (p. ej. «El Casar -
    Moncloa»).
- Motor: antes de importar `crtm-metro`, descarga los itinerarios de las líneas
  que hoy no tienen viajes en los días descargados (tiempo máximo 20 s, 1 MiB) y
  los guarda dentro de la transacción de la importación; las líneas que no
  vengan conservan su recorrido anterior. Tras importar, solo se descargan las
  que aún no tengan recorrido (primera descarga). La importación desde fichero
  conserva lo guardado.
- Tiempo real en intercambiadores (`est_90_*`): se consultan todos sus andenes
  (máximo 6) y se unen las llegadas.
- `line_details`: sin viajes, construye los recorridos con el itinerario
  (`trips = 0`).
- `LineInfo.has_itinerary`: la línea no tiene horarios, pero sí recorrido.
- App: en la lista, «Sin horarios oficiales · tiempo real en cada estación»; en
  la pantalla de línea, un aviso con lo mismo.
- Privacidad y fuentes: nuevo servidor `services5.arcgis.com` (CRTM, misma
  licencia de datos abiertos). Solo se envía el identificador de la línea.

## Decisiones del implementador

- Solo Metro (`crtm-metro`); Metro Ligero no tiene el problema.
- No se descarga el trazado (`M4_Tramos`): el mapa une las estaciones.
