# Fase 3 – Análisis estático

`semgrep` no está instalado: los patrones de `reglas/cripto.yml` se aplicaron con grep sobre `android/app/src/main/java` y `core/src`. Cada coincidencia se revisó a mano.

## Patrones buscados

| Patrón | Coincidencias | Resultado |
|---|---|---|
| `Cipher.getInstance("AES")`, ECB, DES/3DES, RC4, Blowfish, MD5, SHA-1 | 0 | — |
| `java.util.Random`, `kotlin.random`, `Math.random`, `SHA1PRNG`, `setSeed` | 0 | — |
| Comparaciones `==` / `contentEquals` / `Arrays.equals` sobre secretos | 0 | — |
| `Log.*`, `println`, Timber; `println!`, `eprintln!`, `log::` (Rust) | 0 | — |
| WebView, `addJavascriptInterface`, `setAllowFileAccess` | 0 | — |
| `PendingIntent` | 0 | — |
| `ContentProvider` / `openFile` | 0 | — |
| Portapapeles (`ClipboardManager`, `LocalClipboard`) | 0 | — |
| `FLAG_SECURE` | 0 | Ver STO-002 |
| `startActivity` / `Intent(` | 1 — `DataScreen.kt:104` | Abre URL **fijas** https (GitHub, OSM) con `ACTION_VIEW`: correcto |
| `TrustManager` / `HostnameVerifier` permisivos | 0 | TLS con rustls y verificación estándar |
| SQL construido con `format!` | `queries.rs`, `lines.rs:529`, `db.rs:103` | Solo inserta marcadores `?N` o nombres de tabla de una lista fija; valores siempre enlazados |
| Escritura de ficheros a partir de datos externos | `engine.rs:175` | Ruta `"{feed_id}.download"` con `feed_id` validado contra el catálogo (`engine.rs:167`): sin path traversal. El ZIP se lee en streaming (`import.rs:88`), no se extrae a disco |

## Plataforma

- Único componente exportado: `MainActivity` con MAIN/LAUNCHER. Sin deep links (`navDeepLink`) — las rutas internas de navegación codifican sus argumentos con `Uri.encode` (`MainActivity.kt`).
- Sin servicios, receptores ni proveedores propios.

## Almacenamiento

| Dato | Dónde | Protección |
|---|---|---|
| Contraseña EMT, passKey EMT, clave NAP | DataStore `ajustes` | AES-256-GCM, clave del Keystore |
| Email y X-ClientId de EMT | DataStore | En claro (identificadores, no secretos) — aceptable |
| Favoritas, días de horarios | DataStore | En claro (no sensibles) |
| Horarios GTFS | SQLite en `filesDir` | En claro (datos públicos) |
| Copias de seguridad | — | Desactivadas (`allowBackup=false`, reglas de extracción excluyen todo) |

## Hallazgos

### STO-001 – Campos de passKey EMT y clave NAP sin teclado de tipo contraseña
- **Estado:** Confirmado · **Severidad:** Baja (CVSS 3.1: 2.4 — `AV:P/AC:L/PR:N/UI:R/S:U/C:L/I:N/A:N`) · **MASVS:** MASVS-STORAGE-2
- **Evidencia:**
  - `ui/settings/DataScreen.kt:185-186` — `OutlinedTextField(passKey, …, visualTransformation = PasswordVisualTransformation(), modifier = …)` sin `keyboardOptions`.
  - `ui/settings/DataScreen.kt:217-218` — `OutlinedTextField(key, …, visualTransformation = PasswordVisualTransformation(), …)` sin `keyboardOptions`.
  - En cambio, la contraseña sí lo tiene (`DataScreen.kt:182`: `KeyboardType.Password`).
- **Impacto:** sin `KeyboardType.Password`, el teclado puede aprender el texto y ofrecerlo como sugerencia o guardarlo en su diccionario personal.
- **Corrección:**
  ```kotlin
  keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false),
  ```

### STO-002 – La pantalla «Datos» (donde se escriben credenciales) no usa FLAG_SECURE
- **Estado:** Confirmado · **Severidad:** Informativa · **MASVS:** MASVS-PLATFORM-3
- **Evidencia:** ninguna llamada a `WindowManager.LayoutParams.FLAG_SECURE` en el proyecto.
- **Impacto:** bajo: los campos están enmascarados, así que una captura o la miniatura de «Recientes» no muestra el secreto. Se anota por completitud.
- **Corrección (opcional, solo mientras se muestra esa tarjeta):**
  ```kotlin
  val activity = LocalActivity.current
  DisposableEffect(Unit) {
      activity?.window?.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
      onDispose { activity?.window?.clearFlags(WindowManager.LayoutParams.FLAG_SECURE) }
  }
  ```

## Red

`INTERNET` está justificado (ver inventario). Tráfico en claro desactivado por defecto; todas las URL son `https://`. El núcleo usa rustls con las raíces de Mozilla (webpki-roots). La variable `SSL_CERT_FILE` puede sustituir esas raíces; en Android otra app no puede fijar variables de entorno de este proceso, así que no es explotable (ver fase 4 para la recomendación de limitarlo a escritorio).
