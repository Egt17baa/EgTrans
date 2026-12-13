# Descargas robustas (0.9.0): plan de implementación

> **Para agentes:** SUB-SKILL OBLIGATORIA: superpowers:executing-plans (en línea; lo ha elegido la sesión).

**Objetivo:** que las descargas se puedan cancelar, continúen tras un corte y
vayan en primer plano con notificación; que una red rechazada no se repita a
diario; que se avise de las filas omitidas; y que los errores se muestren con
textos propios.

**Arquitectura:** cambios en el núcleo Rust (errores, `CancelToken`, descarga
por rangos y `skipped_rows`) expuestos por UniFFI, y en la app (`SyncWorker` con
`setForeground`, `SyncStatus`, enfriamiento en `SettingsStore`).

**Especificación:** `docs/superpowers/specs/2026-12-13-descargas-robustas-design.md`

## Restricciones generales
- Textos de usuario en español y sin texto del servidor.
- Nunca guardar ni registrar claves (la del NAP va solo en la cabecera `ApiKey`).
- Verificación del núcleo: `cargo fmt && cargo clippy -q --offline --all-targets -- -D warnings && cargo test -q --offline`.
- Verificación de Android: `./gradlew -q --offline :app:assembleDebug :app:lintDebug :app:testDebugUnitTest`. El lint debe dar solo los 5 avisos de siempre.

## Puntos que hay que revisar
1. Cancelar justo antes de confirmar la transacción: deben quedar los datos antiguos.
2. Un `206` con un `Content-Range` que no empieza en N: no se añade nada.
3. El parcial de un feed NAP sin clave nueva: el `.json` no lleva la clave.
4. Un trabajo periódico que no puede pasar a primer plano: sigue con el presupuesto de 7 min.
5. Permiso de notificaciones denegado: la descarga se hace igual.

---

### Tarea 1: Mensajes propios (núcleo)
**Ficheros:** `core/src/error.rs`, `core/src/emt.rs`, `core/src/http.rs`. Pruebas en los mismos módulos.
- [ ] Prueba `ureq_errors_do_not_carry_server_text`: un `StatusCode(500)` da `Network` con «HTTP 500»; un tiempo agotado da «no responde».
- [ ] Prueba `emt_description_is_not_shown`: `check_code` con `{"code":"98","description":"SECRETO"}` no contiene «SECRETO».
- [ ] Prueba `invalid_url_does_not_echo_it`.
- [ ] Verlas fallar, implementar los mensajes de la tabla de la especificación y verlas pasar.
- [ ] Commit.

### Tarea 2: Cancelación (núcleo)
**Ficheros:** `core/src/engine.rs`, `core/src/import.rs`, `core/src/http.rs`, `core/src/error.rs`, `core/src/lib.rs`.
**Produce:** `#[derive(uniffi::Object)] pub struct CancelToken` con `new()`, `cancel()` e `is_cancelled()`; `CoreError::Cancelled`. `sync_feed(feed_id, nap_api_key, days_ahead, listener, cancel: Option<Arc<CancelToken>>)`; lo mismo en `import_feed_file`.
- [ ] Prueba `cancelled_download_keeps_old_data`: un servidor local lento y el token cancelado desde el listener; da `Cancelled` y `feed_window_end` no cambia.
- [ ] Prueba `cancelled_import_rolls_back`: `import_feed_file` con un token cancelado al llegar a «stop_times»; da `Cancelled`, los datos anteriores siguen y luego se puede importar.
- [ ] Implementar y actualizar los usos (ejemplos y pruebas).
- [ ] Commit.

### Tarea 3: Continuar descargas (núcleo)
**Ficheros:** `core/src/http.rs` (`download` con `resume: Option<Resume>` → `Downloaded { bytes, resumed, etag, last_modified }`), `core/src/engine.rs` (metadatos `{feed}.download.json` y repetición única).
- [ ] Pruebas con un servidor local:
  - `resume_appends_on_206`;
  - `resume_restarts_on_200`;
  - `resume_rejects_wrong_content_range`;
  - `stale_or_other_url_partial_is_discarded`;
  - `corrupt_resumed_zip_is_downloaded_again_once`;
  - `partial_metadata_has_no_key`.
- [ ] Implementar, conservando el parcial al cancelar o con un fallo de red, y borrándolo con éxito, con un error de datos y en `delete_feed`.
- [ ] Commit.

### Tarea 4: Filas omitidas (núcleo)
**Ficheros:** `core/src/import.rs`, `core/src/db.rs`, `core/src/catalog.rs`, `core/src/engine.rs`.
- [ ] Prueba `skipped_rows_are_counted_and_stored`: un feed con un id de 300 bytes y un `stop_time` de un viaje inexistente da `skipped_rows >= 2`, y `FeedInfo.skipped_rows` coincide.
- [ ] Prueba `old_databases_get_the_column`.
- [ ] Implementar y comprobar los 9 feeds reales.
- [ ] Commit.

### Tarea 5: App, descargas en primer plano
**Ficheros:**
- `data/SyncWorker.kt`, `data/SyncStatus.kt` (nuevo), `data/SyncNotification.kt` (nuevo);
- `data/AutoSyncScheduler.kt`, `data/AutoSync.kt`, `data/Repository.kt`;
- `ui/settings/DataScreen.kt`, `ui/common/AutoSyncBanner.kt`;
- `AndroidManifest.xml`.
- [ ] Pruebas unitarias:
  - `stillWanted` con `manual=true` devuelve true aunque la red esté al día;
  - `stillWanted` con `manual=true` devuelve false si es del NAP sin clave;
  - `shouldPause` no se aplica en primer plano.
- [ ] Implementar según la especificación.
- [ ] Commit.

### Tarea 6: App, enfriamiento, filas omitidas y mensajes
**Ficheros:** `data/AutoSync.kt`, `data/SettingsStore.kt`, `data/Repository.kt`, `ui/settings/DataScreen.kt`.
- [ ] Pruebas:
  - `planAutoSync` excluye una red rechazada hasta hoy+3 y la incluye después;
  - `feedNotes` («Se omitieron N filas…» y «se volverá a intentar el día…»);
  - `userMessage` por tipo, sin `CUT_CONNECTION`.
- [ ] Implementar.
- [ ] Commit.

### Tarea 7: Documentación y versión
- [ ] CHANGELOG 0.9.0, PRIVACY (notificación y permisos), README, «Acerca de» si hace falta, versionCode 15 y versionName 0.9.0.
- [ ] Revisiones: doctor Rust, ingeniero móvil senior, auditoría con code review y abogado digital. Corregir lo importante con TDD.
- [ ] Commit y subida.
