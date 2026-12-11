# Llegadas en tiempo real del CRTM — diseño

Fecha: 11/12/2026 · Versión prevista: 0.4.0

## Por qué

El GTFS de Metro del CRTM está congelado desde el 30/05/2025 y no trae la línea 3,
así que EgTrans no puede dar sus salidas. Otras apps sí las dan porque usan el
servicio de tiempo real del CRTM, el mismo que usan los widgets de crtm.es. El
usuario quiere ese tiempo real en **todas las redes** donde exista, no solo en Metro.

## Qué se ha comprobado (11/12/2026)

`https://www.crtm.es/widgets/api/GetStopsTimes.php?codStop=<modo>_<código>&type=1&orderBy=2&stopTimesByIti=<n>`
devuelve JSON, sin clave:

| Red (feed) | Código | Resultado |
|---|---|---|
| Metro (`crtm-metro`, `par_4_271`) | `4_271` | Sí, también la línea 3 |
| Metro Ligero (`crtm-metro-ligero`, `par_10_1`) | `10_1` | Sí |
| Interurbanos (`crtm-interurbanos`, `par_8_09568`) | `8_09568` | Sí |
| EMT (`emt-madrid`, `1`) | `6_1` | Sí |
| Urbanos de otros municipios | `9_…` | Sin comprobar (respuesta vacía con un código de prueba) |
| Cercanías | `5_…` | No (error); ya tiene el directo de Renfe |

Cada llegada trae: línea (`codLine`, igual que el `route_id` del GTFS, p. ej.
`4__3___`), número de línea, destino, sentido, hora prevista (ISO 8601 con zona) y
un código de incidencia opcional. No dice si la hora es medida o de horario.

## Objetivos

- En la pantalla de cada parada de Metro, Metro Ligero, interurbanos, urbanos y
  EMT, una sección **«En tiempo real (CRTM)»** con las próximas llegadas: línea con
  su color, destino y minutos que faltan.
- Que la línea 3 de Metro tenga llegadas en sus estaciones aunque el GTFS no la traiga.
- EMT: si el usuario tiene su cuenta de MobilityLabs, se sigue usando (es más
  completa); si no, se usa el CRTM, así la EMT tiene tiempo real sin cuenta.

## Fuera de alcance

- Fusionar las llegadas del CRTM con los viajes del horario (no hay identificador
  de viaje común); se muestran como sección propia, encima del horario.
- La pantalla de la línea 3 con sus estaciones en orden (este servicio no la da).
- Mapa de vehículos (no trae posiciones).

## Anti-objetivos

- Que un fallo o un cambio del servicio rompa la pantalla de la parada: si falla,
  la sección muestra un aviso corto y el horario sigue igual.
- Cargar el servicio del CRTM: nada de consultas en segundo plano ni en listas.

## Decisiones

1. **Núcleo (Rust)**: módulo `crtm.rs` con `parse_stop_times(json) -> Vec<CrtmArrival>`
   (puro, con pruebas sobre respuestas reales guardadas) y
   `Engine::crtm_arrivals(feed_id, stop_id) -> Vec<CrtmArrival>`. El código del
   CRTM se calcula a partir del feed y el `stop_id` (`par_4_271` → `4_271`,
   EMT `1` → `6_1`); los andenes y accesos usan su estación.
2. **Red**: host fijo `www.crtm.es`, solo HTTPS, el cliente actual (redirecciones
   seguras, límites de tamaño y tiempo). Caché de 30 s por parada y como mucho una
   petición cada 10 s por parada aunque se pulse «Actualizar».
3. **Catálogo**: `RealtimeKind::Crtm` en Metro, Metro Ligero, interurbanos y
   urbanos; la EMT mantiene `EmtMadrid` con el CRTM como alternativa sin cuenta.
4. **App**: sección «En tiempo real» en `StopScreen`, se carga al abrir la parada y
   al actualizar; muestra «Powered by CRTM» con enlace a crtm.es, como pide su
   licencia de uso. Ajuste en Datos y ajustes para desactivarlo (activado por defecto).
5. **Textos honestos**: «Previsión del CRTM» (no sabemos si es medida o de horario).
6. Documentación: NOTICE, licencias de la app, README y CHANGELOG (v0.4.0), con la
   nota de que es un servicio no documentado que puede cambiar.

## Riesgos

- Servicio no documentado: puede cambiar o desaparecer. Mitigación: fallo suave y
  ajuste para desactivarlo.
- Moncloa (4_53) solo devolvió llegadas de la línea 6 en la prueba: las cabeceras
  de línea pueden no tener todas las salidas. Se documenta; no se rellena.

## Lo que queda al constructor

Diseño visual de la sección (siguiendo la Apariencia), nombres internos y la forma
exacta de mostrar los errores.
