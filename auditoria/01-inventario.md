# Fase 1 – Inventario

Fecha: 10/12/2026 · Rama `claude/gracious-carson-qqn63y` · commit `b56aaa3`.

## Estructura

| Elemento | Valor |
|---|---|
| Módulos Gradle | `:app` (único) — `android/settings.gradle.kts` |
| Núcleo nativo | `core/` (Rust, crate `egtrans_core`, `cdylib` cargado con JNA vía UniFFI) |
| Lenguajes | Kotlin 100 % (0 ficheros Java) + Rust |
| compileSdk / minSdk / targetSdk | 37.1 / 26 / 36 — `android/app/build.gradle.kts:16-24` |
| Release | `isMinifyEnabled = true`, `isShrinkResources = true` (R8) — `build.gradle.kts:49-51` |
| `debuggable` | No se fuerza en ningún build type (por defecto: solo debug) |
| Firma release | Clave propia desde variables de entorno (secretos del environment `release` en CI); si no existen, clave de depuración — `build.gradle.kts:31-53` |
| Flavors | Ninguno |
| Repositorios Maven | google(), mavenCentral(), espejo `maven-central.storage-download.googleapis.com` — `settings.gradle.kts` |

## AndroidManifest (`android/app/src/main/AndroidManifest.xml`)

| Elemento | Valor | Comentario |
|---|---|---|
| `INTERNET`, `ACCESS_NETWORK_STATE` | Declarados | **Justificado**: la app no es 100 % local por diseño; descarga datos abiertos y consulta tiempo real (Renfe, EMT, NAP). No hay servidor propio. |
| `ACCESS_COARSE/FINE_LOCATION` | Declarados | Solo para «Paradas cercanas», se piden en tiempo de uso. |
| `allowBackup` | `false` | Correcto |
| `fullBackupContent` | `false` | Correcto |
| `dataExtractionRules` | Excluye root, file, database y sharedpref en nube y transferencia | Correcto |
| `usesCleartextTraffic` | No declarado → por defecto `false` (targetSdk ≥ 28) | Correcto |
| Componentes exportados | Solo `MainActivity` (MAIN/LAUNCHER) | Sin deep links ni otros intent-filter |
| `ContentProvider`, `Service`, `Receiver` propios | Ninguno | — |

## Librerías criptográficas y de almacenamiento

| Librería | Uso |
|---|---|
| Android Keystore (`AndroidKeyStore`) + `javax.crypto` | AES-256-GCM para secretos del usuario |
| `androidx.datastore:datastore-preferences` 1.3.0 | Ajustes y secretos (cifrados) |
| SQLite (rusqlite *bundled*, en Rust) | Horarios públicos GTFS (sin datos personales) |
| rustls 0.23 + ring + webpki-roots (Rust) | TLS de todas las conexiones del núcleo |
| BouncyCastle | **No se usa** |
| `androidx.security:security-crypto` | **No se usa** |
| SQLCipher, Room, Tink, Conscrypt | No se usan |

## Ficheros con criptografía

| Fichero | APIs |
|---|---|
| `android/app/src/main/java/es/egtrans/app/data/SecretBox.kt` | `KeyStore`, `KeyGenerator`, `KeyGenParameterSpec`, `Cipher` AES/GCM/NoPadding, `GCMParameterSpec` |
| `android/app/src/main/java/es/egtrans/app/data/SettingsStore.kt` | Consumidor de `SecretBox` (guarda contraseña EMT, passKey EMT y clave NAP cifradas) |
| `core/src/http.rs` | Configuración TLS (rustls, raíces webpki o `SSL_CERT_FILE`) |
| `core/src/emt.rs`, `core/src/engine.rs` | Envío de credenciales EMT y token `accessToken` en memoria |
