# EgTrans 0.9.0: descargas robustas y avisos más claros

Fecha: 2026-12-13. Rama: `claude/gracious-carson-qqn63y`.

## Por qué

En la 0.8.2 quedaron pendientes cinco mejoras, que el usuario ha pedido:
1. Poder cancelar una descarga, y que no la corte el límite de 10 minutos de Android.
2. Continuar una descarga cortada en lugar de empezar de cero.
3. No volver a bajar cada día un feed que se ha rechazado.
4. Avisar cuando al importar se saltan filas.
5. No mostrar en la interfaz texto que manda el servidor.

Cuenta lo que se nota con datos móviles y cobertura mala: descargas de 20 a 300 MB
que se cortan en un túnel y repiten la descarga entera, y una red rota en el
origen que se vuelve a bajar cada día.

## Objetivos

- Cancelar una descarga desde Datos, desde el aviso de descarga automática y
  desde la notificación. Al cancelar, se conservan los horarios anteriores.
- Las descargas que lanza el usuario siguen aunque salga de la pantalla o de la app.
- Una descarga cortada continúa desde donde se quedó si la fuente lo permite.
- Una red rechazada (datos no válidos) no se vuelve a bajar sola en 3 días.
- La tarjeta de cada red dice cuántas filas no válidas se omitieron en la última
  importación.
- Todos los mensajes de error son textos propios en español; ningún texto del
  servidor (descripción de la EMT, `Location` de una redirección, mensajes de
  ureq) llega a la pantalla.

## Fuera del alcance

- Descargas en paralelo.
- Notificaciones de otras cosas (avisos de servicio, caducidad).
- Cambiar qué redes se bajan solas ni cuándo (lo decide `planAutoSync`, igual que ahora).

## Lo que no puede pasar

- Que cancelar o un corte deje una red a medias o sin horarios.
- Que una descarga continuada mezcle dos versiones del zip y se importe.
- Que la app pida permisos de más o muestre una notificación que no se puede quitar.

## Restricciones

- minSdk 34, targetSdk 36, WorkManager 2.12.
- Android 14+ exige tipo de servicio en primer plano: `dataSync`, con
  `FOREGROUND_SERVICE_DATA_SYNC`. Android 15 lo limita a 6 h cada 24 h.
- Desde Android 12, un trabajo que arranca en segundo plano no puede pasar a
  primer plano (`ForegroundServiceStartNotAllowedException`).
- La notificación necesita `POST_NOTIFICATIONS` (Android 13+). Sin ese permiso,
  el servicio funciona igual, pero la notificación no se ve.
- Las claves (NAP) no se guardan nunca en los metadatos de la descarga parcial.

## Enfoques considerados

1. **Trabajo de WorkManager con notificación (elegido por el usuario).** Todas las
   descargas, también las manuales, van por `SyncWorker`, que pasa a primer
   plano con una notificación de progreso que incluye «Cancelar». Sobrevive a salir
   de la pantalla y no tiene el límite de 10 min. A cambio, necesita dos permisos
   nuevos y declarar el servicio.
2. Solo un botón de cancelar, sin primer plano. No necesita permisos, pero se
   queda el límite de 10 min y las descargas manuales se paran al salir de la pantalla.

## Diseño

### Núcleo (Rust)

**Cancelación.** Nuevo objeto UniFFI `CancelToken` (con un `AtomicBool`) y sus
métodos `new()`, `cancel()` e `is_cancelled()`. `sync_feed` e `import_feed_file`
reciben `Option<Arc<CancelToken>>`. El token se comprueba:
- en el bucle de descarga, en cada bloque leído;
- en la importación, cada 10 000 filas (`Table::next`);
- antes de la confirmación de la transacción.

Nuevo error `CoreError::Cancelled`. La importación ya va en una transacción: si
se cancela, se deshace y quedan los datos anteriores. Una lectura bloqueada tarda
como mucho el límite de inactividad (60 s) en notar la cancelación.

**Continuar descargas.** Junto a `{feed}.download` se guarda
`{feed}.download.json`, con `url`, `etag`, `last_modified`, `bytes` y `saved_at`.
Nunca lleva cabeceras ni claves. Si al empezar hay un parcial de la misma URL,
de menos de 24 h y de más de 0 bytes:
- Se pide `Range: bytes=N-`. Si hay ETag fuerte, o si no Last-Modified, se
  manda también `If-Range`.
- Si llega `206` y `Content-Range` empieza en `N`, se añade al final del parcial.
- Si llega `200`, se empieza de cero (vaciando el parcial).
- Con otra respuesta, o un `Content-Range` incoherente, se borra el parcial y se
  repite la descarga una vez desde cero.
- Si la fuente no da ETag ni Last-Modified (las de ArcGIS del CRTM), se continúa
  igual. El zip comprueba el CRC de cada fichero: si la importación de un fichero
  continuado falla con `Data`, se borra el parcial y se repite la descarga entera
  una vez.
- El límite de 2 GiB cuenta el total (lo ya bajado más lo nuevo).

Al cancelar o con un fallo de red durante la descarga, el parcial se conserva.
Con éxito o con un error de datos, se borran el parcial y su `.json`. Si la
descarga ya había terminado y se cancela o falla la importación, el fichero
también se borra (decisión tomada tras la revisión: guardar un fichero completo
exigiría comprobar con la fuente que sigue vigente). `delete_feed` también borra
el parcial. El parcial caduca un día después del primer intento, aunque se
continúe. Las descargas piden `Accept-Encoding: identity`, para que los rangos
cuenten los bytes tal como llegan.

**Filas omitidas.** `ImportStats.skipped_rows` cuenta las filas que se saltan
por identificadores o campos demasiado largos, y los horarios de paso y
frecuencias con una hora o un orden no válidos. No cuenta los viajes de
calendarios inexistentes o fuera de la ventana de días (no se distinguen de los
que se filtran a propósito). Se guarda en
`feeds.skipped_rows` (columna nueva, `ALTER TABLE ... ADD COLUMN ... DEFAULT 0`
si falta) y `FeedInfo.skipped_rows` lo expone.

**Mensajes propios.** Las conversiones `From<ureq::Error>`, `From<csv::Error>`,
`From<zip::ZipError>`, `From<serde_json::Error>`, `From<rusqlite::Error>` y
`From<io::Error>` dan textos fijos en español, según el tipo de fallo:

| Tipo de fallo | Mensaje |
|---|---|
| Tiempo agotado | la fuente de datos no responde |
| Corte | la conexión se ha cortado |
| DNS | no se encuentra el servidor de la fuente de datos |
| TLS | la conexión segura con la fuente de datos no es válida |
| Código HTTP | la fuente de datos ha respondido con un error (HTTP n) |
| Formato | el fichero de la fuente tiene un formato no válido |
| Disco lleno | no queda espacio en el móvil |
| Otro fallo de almacenamiento | no se han podido guardar los datos |

Además:
- La EMT deja de pasar su `description`. Con el código 80 se pide volver a
  iniciar sesión, con los 9x el usuario o la clave no son correctos, y con
  cualquier otro código el mensaje es «la EMT ha respondido con un error (código n)».
- `URL no válida: {url}` pasa a «dirección de la fuente de datos no válida».
- En Kotlin, `userMessage()` muestra ya directamente el texto de cada error,
  porque es siempre propio. La lista `CUT_CONNECTION` desaparece.

### App (Kotlin)

**Un solo camino para descargar.** `DataScreen` deja de llamar a
`repo.syncFeed`: encola `AutoSyncScheduler.download(ids, wifiOnly=false, manual=true)`.
En un trabajo manual:
- se ignora el interruptor de descarga automática;
- se descarga aunque los horarios estén al día (`stillWanted(..., manual=true)`
  solo comprueba que la red sigue existiendo y, si es del NAP, que hay clave);
- se borra el enfriamiento de la red.

**Primer plano.** Solo en las descargas que pide el usuario (redes concretas),
`SyncWorker` llama a `setForeground(...)` con la notificación del canal
«Descargas de horarios» (importancia baja, sin sonido), que muestra la red, la
fase, el progreso y la acción «Cancelar» (un receptor propio no exportado, con
un `PendingIntent` inmutable, que cancela todas las descargas como el botón de
la app). Si Android no deja pasar a primer
plano (trabajo arrancado en segundo plano), se sigue como hasta ahora, con el
presupuesto de 7 minutos. En primer plano, el presupuesto no se aplica.

Manifiesto:
- se quita el `tools:node="remove"` de `FOREGROUND_SERVICE`;
- se añaden `FOREGROUND_SERVICE_DATA_SYNC` y `POST_NOTIFICATIONS`;
- `androidx.work.impl.foreground.SystemForegroundService` se declara con
  `foregroundServiceType="dataSync"`.

El permiso de notificaciones se pide la primera vez que el usuario pulsa
«Descargar» o «Actualizar». Si lo deniega, se descarga igual.

**Cancelar.** `SyncWorker` crea un `CancelToken` por red y lo cancela cuando el
trabajo se para (`isStopped`, o `CancellationException` en la corrutina que espera
al núcleo). La llamada al núcleo va en `runInterruptible`/`async` sobre IO, y
`invokeOnCancellation` llama a `token.cancel()`.

**Estado en pantalla.** Objeto de proceso `SyncStatus`, con un
`StateFlow<Map<String, FeedSync>>`:
- `FeedSync` puede ser `Running(stage, fraction)`, `Failed(message)` o `Cancelled`;
- lo actualiza el trabajo;
- `DataScreen` y `AutoSyncBanner` lo observan;
- los botones «Cancelar» de Datos y del aviso llaman a `AutoSyncScheduler.cancelDownloads()`.

**Enfriamiento.** En `SettingsStore`, `rejected: Map<feedId, epochDay>`. Cuando
falla con `CoreException.Data`:
- se guarda `hoy`, y `planAutoSync` no incluye la red hasta `hoy + 3`;
- una descarga correcta o manual lo borra;
- la tarjeta dice: «La fuente publicó datos no válidos; se volverá a intentar
  el día D. Puedes intentarlo ya con Actualizar».

**Filas omitidas.** Si `skippedRows > 0`, la tarjeta de la red muestra
«Se omitieron N filas no válidas de la fuente».

## Pruebas

- **Núcleo:**
  - cancelar durante la descarga y durante la importación (los datos anteriores
    siguen y no queda la transacción abierta);
  - continuar con `206`, con `200` y con un `Content-Range` incoherente;
  - parcial caducado o de otra URL;
  - fichero continuado corrupto, que se repite entero una vez;
  - los metadatos no llevan la clave;
  - `skipped_rows` con un feed de filas malas y la migración de la columna;
  - los mensajes de `From<ureq::Error>` no llevan el texto del servidor, y la
    `description` de la EMT no aparece.
- **App (unitarias):**
  - `planAutoSync` con enfriamiento;
  - `stillWanted` en manual;
  - `userMessage` por tipo;
  - el texto de la tarjeta.
- Los 9 feeds reales importan igual que en la 0.8.2.

## Lo que se deja al implementador

- Nombres internos y la frecuencia exacta de las comprobaciones de cancelación.
- El icono de la notificación (uno de los existentes en monocromo).
