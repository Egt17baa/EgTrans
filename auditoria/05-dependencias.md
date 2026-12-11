# Fase 5 — Auditoría de dependencias

- Proyecto: EgTrans (app Android en Kotlin + Compose, núcleo Rust vía UniFFI/JNA)
- Fecha de referencia: 10/12/2026
- Commit revisado: `b56aaa3`
- Alcance: `android/gradle/libs.versions.toml`, `android/app/build.gradle.kts`, `android/settings.gradle.kts`, `android/gradle/wrapper/*`, `core/Cargo.toml`, `core/Cargo.lock`, `core/deny.toml`, `.github/workflows/ci.yml`
- Este documento no incluye cambios de código; solo propone correcciones.

## 1. Método y herramientas

| Comprobación | Comando / fuente | Resultado |
|---|---|---|
| Árbol de dependencias Android | `./gradlew --offline :app:dependencies --configuration releaseRuntimeClasspath` | Se ejecutó bien (rc=0, 1086 líneas) |
| Avisos y licencias Rust | `cd core && cargo deny check` (cargo-deny 0.22.3) | `advisories ok, bans ok, licenses ok, sources ok` |
| Antigüedad de la base RustSec | `~/.cargo/advisory-dbs/advisory-db-*` | Último commit: 10/12/2026 09:44 +0100 (`b6bd079d`), es decir, al día |
| Vulnerabilidades Maven y crates | API de OSV (`/v1/querybatch`, que incluye GHSA y RustSec), 21 paquetes y versiones exactas | 0 avisos en todos (detalle en §3) |
| Permisos que añaden las librerías | `app/build/intermediates/merged_manifest/release/...` y el informe *manifest-merger-blame* | Ver H-08 |
| Librerías nativas del APK | `unzip -l app-release.apk` | `libegtrans_core.so`, `libmaplibre.so`, `libjnidispatch.so`, `libdatastore_shared_counter.so`, `libandroidx.graphics.path.so` |
| Integridad del wrapper de Gradle | SHA-256 local frente a `services.gradle.org/.../*.sha256` | Ver H-03 |
| Últimas versiones de GitHub Actions | `gh api` | **No disponible**: la API devolvió 403 porque esta sesión no tiene acceso a GitHub |
| OWASP Dependency-Check | `dependencyCheckAnalyze` | **No configurado** (ver §5) |

## 2. Confirmaciones solicitadas

| Elemento | Estado | Evidencia |
|---|---|---|
| BouncyCastle (`org.bouncycastle:bcprov-*`, `-jdk15on`/`-jdk18on`) | **Confirmado: AUSENTE** | No aparece en `libs.versions.toml`, `app/build.gradle.kts` ni en el árbol `releaseRuntimeClasspath` (buscando `bouncycastle\|bcprov` no hay resultados) |
| `androidx.security:security-crypto` | **Confirmado: AUSENTE** | Misma búsqueda, 0 resultados |
| SQLCipher / Room | **Confirmado: AUSENTES** en Android | El almacenamiento SQL está en el núcleo Rust (`rusqlite` con `bundled`, `core/Cargo.toml:26`), sin cifrado |
| DataStore | Presente: `androidx.datastore:datastore-preferences:1.3.0` | `libs.versions.toml:9,22`; `build.gradle.kts:125`. Guarda en claro dentro del sandbox de la app; en la fase de almacenamiento conviene comprobar que no guarda nada sensible |
| SDK de analítica o crash reporting (Firebase, Crashlytics, etc.) | **Confirmado: AUSENTES** | Ni en los ficheros de build ni en el árbol resuelto |
| Telemetría en MapLibre | **Confirmado: no hay clases de telemetría** | No hay entradas `telemetry\|analytics\|events/` en `classes.jar` de `android-sdk-13.8.0.aar` |

## 3. Tabla de dependencias

Leyenda de estado: **OK** = sin avisos en las fuentes consultadas; **Confirmado** = hallazgo con evidencia; **Sospechoso** = posible problema que no se ha podido verificar del todo.

### 3.1 Android (resuelto en `releaseRuntimeClasspath`)

| Librería | Versión actual | Versión recomendada | CVE / motivo | Severidad | Estado | Fuente |
|---|---|---|---|---|---|---|
| `org.jetbrains.kotlin:kotlin-stdlib` | 2.5.0 | Mantener | Sin avisos | — | OK | OSV; `libs.versions.toml:3` |
| `org.jetbrains.kotlinx:kotlinx-coroutines-*` | 1.11.0 | Mantener | Sin avisos | — | OK | OSV; `libs.versions.toml:10` |
| `androidx.compose:compose-bom` | 2026.12.00 (ui 1.13.1, material3 1.5.0) | Mantener | Sin avisos | — | OK | árbol Gradle; `libs.versions.toml:4` |
| `androidx.compose.material:material-icons-extended` | 1.7.8 (fijada por el BOM) | Sustituir por iconos vectoriales propios o Material Symbols | Google ya no la publica en versiones nuevas; tamaño grande (R8 la reduce) | Informativa | Confirmado (versión) | árbol Gradle, línea 823; `build.gradle.kts:130` |
| `androidx.activity:activity-compose` | 1.13.0 | Mantener | Sin avisos | — | OK | `libs.versions.toml:5` |
| `androidx.lifecycle:*` | 2.11.1 | Mantener | Sin avisos | — | OK | `libs.versions.toml:6` |
| `androidx.navigation:navigation-compose` | 2.10.2 | Mantener | Sin avisos | — | OK | OSV; `libs.versions.toml:7` |
| `androidx.core:core-ktx` | 1.19.1 | Mantener | Sin avisos | — | OK | `libs.versions.toml:8` |
| `androidx.datastore:datastore-preferences` (+ `external-protobuf`) | 1.3.0 | Mantener | Sin avisos | — | OK | OSV; `libs.versions.toml:9` |
| `com.squareup.okio:okio` | 3.17.0 (gana a 3.6.0) | Mantener | Sin avisos | — | OK | OSV; árbol Gradle, líneas 641 y 897 |
| `net.java.dev.jna:jna` (`@aar`) | 5.19.1 | Mantener | Sin avisos. Incluye `libjnidispatch.so`; las reglas ProGuard conservan `com.sun.jna.**` completo (`proguard-rules.pro:2-3`) | Baja | OK | OSV; `libs.versions.toml:11`; `build.gradle.kts:132` |
| `org.maplibre.gl:android-sdk` | 13.8.0 | Mantener y vigilar versiones nuevas | Sin avisos. Trae `libmaplibre.so` (13,6 MB), OkHttp, Gson y Timber, y **añade el permiso `ACCESS_WIFI_STATE`** (H-08) | Baja | OK / Confirmado (permiso) | OSV; `libs.versions.toml:12`; manifest-merger-blame, línea 43 |
| `com.squareup.okhttp3:okhttp` (transitiva de MapLibre) | 4.12.0 | La que fije MapLibre (no forzar la 5.x sin probar) | Sin avisos en OSV. Rama 4.x en mantenimiento | Baja | OK | OSV; árbol Gradle, línea 896 |
| `com.google.code.gson:gson` (transitiva) | 2.10.1 | ≥ 2.11 si MapLibre lo admite | Sin avisos en OSV (el CVE-2022-25647 afecta a < 2.8.9) | Informativa | OK | OSV; árbol Gradle, línea 837 |
| `com.jakewharton.timber:timber` (transitiva) | 5.0.1 | Mantener | Sin avisos | — | OK | OSV; árbol Gradle, línea 902 |
| `androidx.fragment:fragment` (transitiva) | 1.8.9 | Mantener | Sin avisos | — | OK | OSV; árbol Gradle, línea 839 |
| `dev.chrisbanes.haze:haze` / `haze-blur` | 2.2.0 | Mantener | Sin avisos. Arrastra artefactos `org.jetbrains.compose.*` y `org.jetbrains.androidx.*` (H-09) | Informativa | OK | OSV; `libs.versions.toml:13` |
| `org.jetbrains.kotlin:kotlin-stdlib-jdk7/jdk8` (transitivas de OkHttp) | 1.8.21 | Ninguna acción | Artefactos vacíos desde Kotlin 1.8; el plugin de Kotlin los alinea y no hay conflicto | Informativa | OK | árbol Gradle, líneas 898-901 |
| `junit:junit` (solo tests) | 4.13.2 | Mantener | No se empaqueta en el APK | — | OK | `libs.versions.toml:14` |
| AGP (`com.android.application`) | 9.5.3 | Mantener | Herramienta de build | — | OK | `libs.versions.toml:2` |
| Distribución de Gradle | 9.9.4 | Mantener y añadir `distributionSha256Sum` (H-04) | — | — | OK | `gradle-wrapper.properties:3` |

### 3.2 Núcleo Rust (`core/Cargo.lock`)

| Crate | Versión actual | Versión recomendada | CVE / motivo | Severidad | Estado | Fuente |
|---|---|---|---|---|---|---|
| `rusqlite` (`bundled`) → `libsqlite3-sys` | 0.44.0 → 0.41.0, **SQLite 3.55.0** | Mantener y seguir las versiones de SQLite | RustSec/OSV sin avisos. OSV no indexa bien SQLite por versión: **no verificado en NVD** | Baja | Sospechoso (sin verificar) | `Cargo.toml:26`; `sqlite3.h:149` del crate |
| `ring` | 0.17.14 | Mantener | El RUSTSEC-2025-0009 (pánico en AES con overflow-checks) afecta a < 0.17.12, así que **esta versión ya lo corrige**. El RUSTSEC-2025-0007 («ring is unmaintained») está **retirado** desde el 22/02/2025 | — | OK | OSV `/v1/vulns/RUSTSEC-2025-0009` y `-0007`; `Cargo.toml:32` |
| `rustls` | 0.23.48 | Mantener | Sin avisos. Solo usa el proveedor `ring` y `tls12` | — | OK | OSV; cargo-deny; `Cargo.toml:32` |
| `rustls-webpki` | 0.103.17 | Mantener | Sin avisos | — | OK | OSV; cargo-deny |
| `webpki-roots` | 1.0.12 | Mantener actualizada, o pasar a `rustls-platform-verifier` (H-10) | Las raíces de confianza se compilan dentro del binario y no siguen las revocaciones del sistema Android | Baja | Sospechoso (diseño) | `Cargo.toml:31` (`rustls-webpki-roots`) |
| `ureq` | 3.6.0 | Mantener | Sin avisos | — | OK | OSV; `Cargo.toml:31` |
| `zip` | 9.9.0 (solo `deflate`) | Mantener | Sin avisos. Tener solo `deflate` reduce la superficie de ataque. La protección frente a *zip-slip* y bombas de descompresión se revisa en otra fase | — | OK | OSV; `Cargo.toml:33` |
| `flate2` / `miniz_oxide` / `zlib-rs` | 1.1.11 / 0.9.1 / 0.6.9 | Mantener | Sin avisos (cargo-deny) | — | OK | cargo-deny |
| `jiff` (`tzdb-bundle-always`) | 1.1.1 | Mantener actualizada | Sin avisos. La base de zonas horarias va dentro del binario y se queda desactualizada si no se actualiza la crate | Informativa | OK | `Cargo.toml:34` |
| `uniffi` | 0.33.0 | Mantener | Sin avisos. La feature `cli` solo entra con `bindgen` (`Cargo.toml:22`) | — | OK | OSV; `Cargo.toml:30` |
| `serde`, `serde_json`, `csv`, `thiserror` | 1.0.230 / 1.0.157 / 1.4.0 / 2.0.21 | Mantener | Sin avisos | — | OK | cargo-deny |
| Licencias (todas) | — | — | Todas permitidas por `deny.toml:6-21` (MPL-2.0 incluida por UniFFI) | — | OK | `cargo deny check` |
| Duplicados de crates | — | — | `cargo tree -d -e no-dev` no muestra duplicados | — | OK | cargo tree |

## 4. Hallazgos

### H-01 — Los secretos de firma de *release* están disponibles en cualquier push y PR del mismo repositorio — **Sospechoso** (depende de la configuración del environment) — Severidad: **Alta**

- Evidencia: `.github/workflows/ci.yml:3-5` (`on: push` y `pull_request` sin filtro de ramas); `ci.yml:36` (`environment: release` en el job `android`); `ci.yml:56-72` (se descodifica el keystore y se pasan `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` y `ANDROID_KEY_PASSWORD`).
- Riesgo: si el environment `release` no limita las ramas de despliegue ni pide aprobación, cualquier push a cualquier rama (o un PR desde una rama del propio repo) compila código arbitrario con la clave de producción. Los PR desde forks no reciben secretos. Desde el repositorio no se puede ver cómo está configurado el environment.
- Corrección: separar un workflow `release.yml` que se lance solo con `push: tags: ['v*']` (o `workflow_dispatch`) en `main`, y que sea el único con `environment: release`. En *Settings → Environments → release*, activar *Deployment branches and tags* (solo `main` y las etiquetas `v*`) y *Required reviewers*. El job de CI normal debe compilar sin el environment, con la clave de depuración.

### H-02 — Las contraseñas del keystore llegan al entorno de todo el build, incluidos los `build.rs` de terceros — **Confirmado** — Severidad: **Media**

- Evidencia: `ci.yml:68-72` define las variables en el paso `./gradlew ... assembleRelease`. Ese paso ejecuta `cargoNdk` y `uniffiBindings` (`app/build.gradle.kts:78-117`), y con ellos los scripts `build.rs` y las macros procedurales de todas las crates (por ejemplo `ring` y `libsqlite3-sys`), además de los plugins de Gradle. `ANDROID_KEYSTORE_PATH` se exporta con `$GITHUB_ENV` (`ci.yml:62`) para todos los pasos siguientes.
- Corrección: compilar primero el núcleo Rust y el APK sin firmar en un paso sin secretos. Después, firmar en un paso aparte con `apksigner` (build-tools) y los secretos solo en ese paso, y borrar el `.jks` al terminar (`if: always()`).

### H-03 — El `gradle-wrapper.jar` versionado es de Gradle 8.14.x, no de la 9.9.4 que se usa — **Confirmado** — Severidad: **Baja**

- Evidencia: el SHA-256 local es `7d3a4ac4de1c32b59bc6a4eb8ecb8e612ccd0cf1ae1e99f66902da64df296172`. El oficial de `gradle-9.9.4-wrapper.jar.sha256` es `621008af…cdaf8`, que no coincide. El hash local sí coincide con los publicados para 8.14 a 8.14.5, así que el jar es **legítimo** (no está manipulado), pero está desfasado. Fichero: `android/gradle/wrapper/gradle-wrapper.jar`, introducido en el commit `0bc5db6`.
- Corrección: `./gradlew wrapper --gradle-version 9.9.4 --gradle-distribution-sha256-sum b2e9488498a2495d12f499d55c9a16fc48b1961ef051d384e13276e333de9f9b` y añadir `gradle/actions/wrapper-validation` al CI (H-06).

### H-04 — `gradle-wrapper.properties` no incluye `distributionSha256Sum` — **Confirmado** — Severidad: **Baja/Media**

- Evidencia: `android/gradle/wrapper/gradle-wrapper.properties:3` tiene `distributionUrl`, pero el fichero no contiene la clave `distributionSha256Sum`.
- Corrección: añadir `distributionSha256Sum=b2e9488498a2495d12f499d55c9a16fc48b1961ef051d384e13276e333de9f9b` (valor oficial de `gradle-9.9.4-bin.zip.sha256`, obtenido el 10/12/2026). Así el wrapper verifica la distribución que descarga.

### H-05 — Gradle no verifica las dependencias y los repositorios no filtran por contenido — **Confirmado** — Severidad: **Media**

- Evidencia: no existe `android/gradle/verification-metadata.xml`. En `android/settings.gradle.kts:10-15` hay tres repositorios (`google()`, `mavenCentral()` y el espejo `https://maven-central.storage-download.googleapis.com/maven2/`), todos sin `content { includeGroup… }` ni `exclusiveContent`.
- Espejo (`settings.gradle.kts:14`): es el espejo público de Maven Central que mantiene Google en GCS. Usa HTTPS y es de un operador fiable. Al estar declarado después de `mavenCentral()`, en la práctica solo se consulta cuando Central devuelve 404. Gradle **no** recurre al siguiente repositorio cuando hay errores 429 o 5xx, así que el comentario «por si Central limita peticiones» no se cumple. Riesgo bajo, pero es un origen más sin verificación de integridad. — **Sospechoso** (bajo).
- Corrección:
  1. Generar la verificación: `./gradlew --write-verification-metadata sha256 :app:assembleRelease :app:assembleDebug` y versionar `gradle/verification-metadata.xml`.
  2. Filtrar por contenido: `google()` con `content { includeGroupByRegex("androidx\\..*"); includeGroupByRegex("com\\.android.*"); includeGroupByRegex("com\\.google\\..*") }`, y `mavenCentral()` para el resto.
  3. Quitar el espejo, o usarlo **en lugar de** `mavenCentral()` (no además). Si se mantiene, que sea con verificación de dependencias activa.

### H-06 — GitHub Actions fijadas por etiqueta o rama en lugar de por SHA — **Confirmado** — Severidad: **Media** (el job `android` tiene acceso a los secretos)

- Evidencia (`ci.yml`): `actions/checkout@v4` (18, 38), `dtolnay/rust-toolchain@stable` (19, 49; `stable` es una **rama**), `Swatinem/rust-cache@v2` (22, 52), `EmbarkStudios/cargo-deny-action@v2` (28), `actions/setup-java@v4` (39), `android-actions/setup-android@v3` (43), `actions/upload-artifact@v4` (73). Las de terceros (`dtolnay`, `Swatinem`, `android-actions`, `EmbarkStudios`) se ejecutan en el mismo job que los secretos de firma (excepto `cargo-deny-action`).
- Tampoco hay validación del wrapper de Gradle (`gradle/actions/wrapper-validation`).
- Corrección: fijar cada acción por SHA completo con un comentario de la versión (`uses: actions/checkout@<sha40> # v4.x.y`) y mantenerlas con Dependabot (`.github/dependabot.yml`, ecosistemas `github-actions`, `gradle` y `cargo`). Añadir el paso `gradle/actions/wrapper-validation@<sha>` antes de compilar. **No verificado**: los SHA y las últimas versiones de cada acción, porque `gh api` devolvió 403 sin acceso a GitHub en esta sesión.

### H-07 — Herramientas sin fijar y caché compartida en el job con secretos — **Confirmado** (sin versión fijada) / **Sospechoso** (envenenamiento de caché) — Severidad: **Baja/Media**

- Evidencia: `ci.yml:55`: `cargo install cargo-ndk --locked` sin `--version`, así que instala la última versión publicada en cada ejecución. `ci.yml:49-51`: toolchain `stable` sin fijar. `ci.yml:52-54`: `Swatinem/rust-cache` en un job que tiene secretos.
- Corrección: `cargo install cargo-ndk --locked --version <x.y.z>`, fijar la toolchain (`rust-toolchain.toml` con versión concreta) y no restaurar la caché en el job que firma (o usar una clave de caché separada para *release*).

### H-08 — MapLibre añade el permiso `ACCESS_WIFI_STATE` — **Confirmado** — Severidad: **Baja**

- Evidencia: el manifiesto fusionado de *release*, línea 25, tiene `<uses-permission android:name="android.permission.ACCESS_WIFI_STATE" />`, y el informe *blame* (línea 43-45) lo atribuye a `org.maplibre.gl:android-sdk:13.8.0`. No está en `app/src/main/AndroidManifest.xml:4-8`.
- Contexto: es un permiso normal, sin diálogo para el usuario, pero no aparece en `PRIVACY.md` como permiso declarado por la app. Los demás componentes fusionados (`InitializationProvider` sin exportar y `ProfileInstallReceiver` protegido con `DUMP`) son los estándar de AndroidX.
- Corrección: si no se necesita, quitarlo con `<uses-permission android:name="android.permission.ACCESS_WIFI_STATE" tools:node="remove" />` en el manifiesto de la app (y comprobar que el mapa sigue funcionando). En cualquier caso, documentarlo en `PRIVACY.md`.

### H-09 — Artefactos Compose de JetBrains mezclados con los de AndroidX (vía Haze) — **Confirmado** — Severidad: **Informativa**

- Evidencia: el árbol resuelto incluye `org.jetbrains.compose.ui:ui:1.12.2`, `org.jetbrains.androidx.lifecycle:*:2.11.0` y `org.jetbrains.androidx.savedstate:*:1.3.6`, que llegan con `haze` y `haze-blur` (árbol Gradle, líneas 1073-1084). En Android son *redirecciones* a AndroidX y Gradle las resuelve con restricciones `(c)`, sin conflicto de versión efectivo (AndroidX gana: ui 1.13.1, lifecycle 2.11.1). Hay muchas subidas de versión transitivas (`x -> y`), todas hacia arriba y coherentes con el BOM.
- Corrección: ninguna obligatoria. Opcionalmente, `./gradlew :app:dependencyInsight --dependency org.jetbrains.compose.ui --configuration releaseRuntimeClasspath` en cada subida de Haze.

### H-10 — Raíces TLS compiladas en el binario (`webpki-roots`) — **Sospechoso** (decisión de diseño) — Severidad: **Baja**

- Evidencia: `core/Cargo.toml:31` (`rustls-webpki-roots`) y `webpki-roots 1.0.12` en `Cargo.lock`.
- Riesgo: si se revoca o se añade una CA, no se refleja hasta publicar una nueva versión de la app. El almacén del sistema Android y la Network Security Config no se aplican al tráfico del núcleo Rust.
- Corrección: valorar `rustls-platform-verifier` (que usa el verificador de Android vía JNI), o al menos actualizar `webpki-roots` en cada release. Si el núcleo solo habla con unos pocos dominios (Renfe, EMT), valorar también el *pinning* de la CA emisora.

### H-11 — El build de *release* se firma con la clave de depuración si faltan los secretos — **Confirmado** — Severidad: **Baja**

- Evidencia: `android/app/build.gradle.kts:50` (`signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")`) y `ci.yml:63-64`. El artefacto `egtrans-apk` (`ci.yml:73-76`) puede acabar firmado con la clave de depuración sin que el build falle.
- Corrección: hacer que falle el build *release* en CI si falta la firma (por ejemplo, comprobar `System.getenv("CI") != null && keystorePath == null` y lanzar `GradleException`), o nombrar el artefacto según la firma que lleve.

### H-12 — Puntos positivos (Confirmados)

- `permissions: contents: read` a nivel de workflow (`ci.yml:7-8`): el `GITHUB_TOKEN` tiene permisos mínimos y ningún job los amplía.
- El keystore se escribe en `$RUNNER_TEMP` (`ci.yml:61`), y `.gitignore:13-14` excluye `*.keystore` y `*.jks`. Las únicas librerías binarias versionadas son el `gradle-wrapper.jar`; no hay `.so`, `.aar` ni `.jar` de terceros en el repositorio (`.gitignore:11` excluye `jniLibs/`).
- R8 y la reducción de recursos están activos en *release* (`build.gradle.kts:47-48`); `allowBackup="false"` (`AndroidManifest.xml:12`).
- `cargo deny` se ejecuta en CI (`ci.yml:28-30`) con una política de licencias explícita (`deny.toml`).
- Núcleo Rust con superficie reducida: `ureq` sin las features por defecto, `zip` solo con `deflate` y `rustls` solo con `ring` y `tls12`.

## 5. No verificado / pendiente

1. **OWASP Dependency-Check no está configurado.** Para añadirlo, en `android/app/build.gradle.kts` (o en el `build.gradle.kts` raíz):
   ```kotlin
   plugins { id("org.owasp.dependencycheck") version "<última estable>" }
   dependencyCheck {
       nvd { apiKey = System.getenv("NVD_API_KEY") }   // clave gratuita de NVD
       scanConfigurations = listOf("releaseRuntimeClasspath")
       failBuildOnCVSS = 7.0f
       formats = listOf("HTML", "SARIF")
   }
   ```
   Después, ejecutar `./gradlew dependencyCheckAnalyze`. Alternativas más ligeras: `osv-scanner --lockfile=android/gradle/verification-metadata.xml` (si se genera, ver H-05), o el *dependency graph* de GitHub con Dependabot alerts.
2. **NVD no se ha consultado directamente.** Las comprobaciones de CVE se hicieron con OSV (que agrega GHSA y RustSec) y cargo-deny. Pedimos al usuario que confirme en NVD, sobre todo **SQLite 3.55.0** (incluida en `libsqlite3-sys 0.41.0`) y el código nativo de **MapLibre Native** (`libmaplibre.so`), que OSV no indexa por versión de artefacto Maven.
3. **Configuración del environment `release` en GitHub** (ramas permitidas, revisores obligatorios): no se puede ver desde el repositorio. Determina la severidad real de H-01.
4. **SHA de las GitHub Actions y sus últimas versiones**: `gh api` devolvió 403 (esta sesión no tiene acceso a GitHub).
5. No se ha comprobado si existen versiones más nuevas de las librerías Maven (MapLibre, Haze, AndroidX). La columna «Versión recomendada» dice «Mantener» cuando no hay avisos, no porque la versión sea la última.
6. Los APK locales de `app/build/outputs` solo contienen la ABI `x86_64` (build de desarrollo). No se han inspeccionado las `.so` de `arm64-v8a`/`armeabi-v7a` de un build completo.

## 6. Resumen de prioridades

| Prioridad | Hallazgo | Acción |
|---|---|---|
| 1 | H-01 (Alta, Sospechoso) | Limitar el environment `release` a etiquetas o `main` con revisores; separar el workflow de *release* |
| 2 | H-02, H-06 (Media) | Firmar en un paso aislado con `apksigner`; fijar las acciones por SHA; añadir Dependabot y wrapper-validation |
| 3 | H-05 (Media) | `verification-metadata.xml` y filtros de contenido; quitar o sustituir el espejo |
| 4 | H-03, H-04, H-07 (Baja) | Regenerar el wrapper 9.9.4 con `distributionSha256Sum`; fijar `cargo-ndk` y la toolchain |
| 5 | H-08, H-10, H-11 (Baja) | Quitar o documentar `ACCESS_WIFI_STATE`; valorar el verificador de la plataforma; que *release* falle sin firma |
| — | Dependencias | Ninguna CVE conocida en las versiones resueltas según OSV y RustSec (al 10/12/2026); BouncyCastle y security-crypto no están |
