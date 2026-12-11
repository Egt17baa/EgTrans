# Tiempo real del CRTM — plan de implementación

> Ejecución en línea (superpowers:executing-plans), con TDD.

**Objetivo:** llegadas en tiempo real del CRTM en las paradas de Metro, Metro Ligero,
interurbanos, urbanos y EMT (sin cuenta).

**Spec:** `docs/superpowers/specs/2026-12-11-tiempo-real-crtm-design.md`

## Restricciones globales
- Host fijo `https://www.crtm.es/widgets/api/GetStopsTimes.php`; solo HTTPS con el cliente `Http` actual.
- Caché de 30 s por parada; mínimo 10 s entre peticiones a la misma parada aunque se fuerce.
- Un fallo del CRTM nunca rompe la pantalla de la parada.
- «Powered by CRTM» con enlace a https://www.crtm.es en la sección.
- Textos en español; versión 0.4.0 (versionCode 5).

## Review Focus
1. Respuestas con `Time` como objeto suelto en vez de lista, o sin `times`: lista vacía, sin error.
2. Horas en el pasado, repetidas o mal formadas: se descartan.
3. Códigos de parada raros (accesos `acc_4_43_127`, EMT con letras): código correcto o error claro.
4. Pulsar «Actualizar» muchas veces: como mucho una petición cada 10 s.
5. Sin red o el CRTM caído: aviso corto en la sección y el horario intacto.

### Tarea 1: núcleo `crtm.rs` (puro)
- `pub fn stop_code(feed_id: &str, stop_id: &str) -> Option<String>`:
  `crtm-metro|crtm-metro-ligero|crtm-interurbanos|crtm-urbanos` con `par_|est_|acc_|ent_<modo>_<código>[_…]` → `<modo>_<código>`;
  `emt-madrid` con id numérico → `6_<id>`; el resto → `None`.
- `pub fn parse_stop_times(v: &Value, now: i64) -> Vec<CrtmArrival>`; `CrtmArrival { route_id, line, destination, time }` (`uniffi::Record`, `time` en epoch).
  Acepta `Time` lista u objeto; descarta horas no válidas o de hace más de 60 s; quita repetidos (línea, destino, hora); ordena por hora.
- Pruebas: `stop_code` de cada red y casos inválidos; parseo con respuesta real, objeto suelto, vacío, repetidos y horas pasadas.

### Tarea 2: motor y catálogo
- `RealtimeKind::Crtm` en Metro, Metro Ligero, interurbanos y urbanos.
- `EgTrans::crtm_arrivals(feed_id, stop_id, force) -> Result<Vec<CrtmArrival>>` con caché por código.
- Función pura `fn needs_fetch(last: Option<i64>, now, force) -> bool` (30 s / 10 s) con pruebas.

### Tarea 3: app
- `Repository.crtmArrivals`; ajuste `crtm_tiempo_real` (activado por defecto) en `SettingsStore` y en Datos.
- `StopScreen`: sección «En tiempo real» con línea (color del GTFS si existe), destino y minutos;
  «Previsión del CRTM · Powered by CRTM» con enlace; aviso corto si falla.
  EMT: MobilityLabs si hay cuenta; si no, CRTM.
- Pruebas de la función de minutos/agrupado si se extrae como pura.

### Tarea 4: versión 0.4.0 y documentación
- `versionCode` 5, `versionName` 0.4.0, núcleo 0.4.0; CHANGELOG, README, NOTICE y licencias de la app.
- Comprobación real con `examples/` contra el servicio (Metro L3, ML, interurbano, EMT).
