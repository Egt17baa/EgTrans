# Informe de auditoría – EgTrans – 10/12/2026

## 1. Resumen ejecutivo

**Riesgo global: Bajo** para los usuarios de la app; **Medio** para la cadena de construcción (CI y firma).

No hay hallazgos críticos en el código de la app. El cifrado de secretos está bien planteado: la clave AES-256-GCM vive en el Android Keystore, el IV lo genera el Keystore, se usa un tag de 128 bits, no hay algoritmos débiles, no se escribe ningún log y las copias de seguridad están desactivadas. Los problemas con más peso están en cómo se usan las credenciales en la red y en el pipeline de firma.

| Severidad | Nº |
|---|---|
| Crítica | 0 |
| Alta | 1 (DEP-001, *Sospechoso*: depende de cómo esté configurado el environment de GitHub) |
| Media | 4 (DEP-002, DEP-005, DEP-006, DEP-007) |
| Baja | 14 |
| Informativa | 8 |

**Acciones prioritarias**
1. **DEP-001 / DEP-002**: firmar solo en un workflow de *release* (etiquetas `v*` en `main`), restringir el environment `release` a esa rama y esas etiquetas, y pasar los secretos solo al paso de firma.
2. **CRY-001**: impedir que las credenciales (EMT y NAP) sigan redirecciones HTTP y exigir HTTPS en el cliente (`https_only`, `max_redirects(0)`).
3. **CRY-002**: invalidar el token EMT en caché cuando se borran o cambian las credenciales.
4. **CRY-003 + CRY-004 + CRY-005**: formato de cifrado v2 con byte de versión y AAD por campo, distinguiendo manipulación de clave perdida (un solo cambio con migración).
5. **DEP-004 / DEP-005 / DEP-006**: verificar la integridad del wrapper y de las dependencias de Gradle, y fijar las acciones por SHA.

## 2. Alcance y supuestos

- **Código**: rama `claude/gracious-carson-qqn63y`, commit `b56aaa3`, con módulo `:app` (Kotlin + Compose) y núcleo `core/` (Rust, UniFFI). Incluye `.github/workflows/ci.yml` y la configuración de Gradle.
- **Supuestos**:
  - La app es propia del usuario y no tiene servidor propio.
  - **Usa red** de forma justificada (datos abiertos y tiempo real), así que el permiso `INTERNET` no es un hallazgo.
  - **No usa BouncyCastle** ni `security-crypto`; el cifrado se hace solo con el Android Keystore.
  - Los datos de horarios son públicos. Los secretos del usuario son la contraseña y la passKey de MobilityLabs y la clave del NAP.
- **Herramientas ejecutadas**:
  - Gradle 9.9.4: `assembleDebug`, `testDebugUnitTest` (sin pruebas) y `lintDebug`/`lintRelease` (0 errores, 0 avisos de seguridad).
  - Núcleo Rust: `cargo test` (26 pruebas superadas), `cargo clippy` (0 avisos) y `cargo deny check` (advisories, bans, licenses y sources correctos; base RustSec del 10/12/2026).
  - Consulta a OSV de 21 paquetes.
  - Patrones de `reglas/cripto.yml` aplicados con grep.
  - Análisis del manifiesto fusionado de release.
- **Revisiones en paralelo**: un revisor de criptografía (`04-cripto.md`) y otro de dependencias (`05-dependencias.md`), con sus hallazgos verificados después leyendo el código (CRY-001, CRY-002, H-01, H-03 y H-08 confirmados).
- **Detalle por fase**: `01-inventario.md`, `02-depuracion.md`, `03-estatico.md`, `04-cripto.md`, `05-dependencias.md`, `06-dinamico.md` y `07-masvs.md`.

## 3. Hallazgos

| ID | Archivo:línea | Severidad (CVSS 3.1) | MASVS | Estado | Descripción | Corrección |
|----|---------------|----------------------|-------|--------|-------------|------------|
| DEP-001 | `.github/workflows/ci.yml:3-5`, `:36` | Alta (7.7, `AV:N/AC:H/PR:H/UI:N/S:C/C:H/I:H/A:N`) teórica | MASVS-CODE | Sospechoso | El job con `environment: release` se ejecuta en cualquier push o PR del propio repositorio. Si el environment no restringe ramas, cualquier rama compila con la clave de firma. Hoy el riesgo real es bajo, porque solo tú tienes permiso de escritura y la app no está en Google Play. | §3.1 |
| DEP-002 | `ci.yml:62`, `:68-72` | Media | MASVS-CODE | Confirmado | Las contraseñas del keystore están en el entorno de todo el build, incluidos los `build.rs` de terceros y los plugins de Gradle. | §3.1 |
| DEP-005 | `android/settings.gradle.kts:10-15` | Media | MASVS-CODE-3 | Confirmado | Sin `verification-metadata.xml` ni filtrado de contenido por repositorio. | `05` H-05 |
| DEP-006 | `ci.yml` (todas las `uses:`) | Media | MASVS-CODE | Confirmado | Acciones fijadas por etiqueta o rama (`dtolnay/rust-toolchain@stable`), no por SHA; falta la validación del wrapper. | `05` H-06 |
| DEP-007 | `ci.yml:55` | Baja/Media | MASVS-CODE | Confirmado / Sospechoso | `cargo install cargo-ndk` sin versión fija y caché de Rust en el job con secretos. | `05` H-07 |
| CRY-001 | `core/src/http.rs:39-50`; `engine.rs:178-186`, `:370-374` | Baja (3.1, `AV:N/AC:H/PR:N/UI:R/S:U/C:L/I:N/A:N`) | MASVS-NETWORK-1 | Confirmado (comportamiento) / Sospechoso (explotación) | ureq solo quita `Authorization` y `Cookie` al redirigir. Las cabeceras `password`, `passKey` y `ApiKey` seguirían viajando a otro host o a `http://`. | §3.2 |
| CRY-002 | `core/src/engine.rs:361-369` | Baja (3.3) | MASVS-AUTH | Confirmado | El token EMT en caché se sigue usando tras «Borrar credenciales» o cambiar de cuenta (hasta ~24 h). El TTL del servidor no se acota. | §3.3 |
| CRY-003 | `data/SecretBox.kt:36-41`, `:45-51` | Baja (3.0) | MASVS-CRYPTO-1 | Confirmado | GCM sin AAD: un cifrado de un campo es válido en otro (la clave NAP podría acabar enviada a la EMT). | §3.4 |
| CRY-004 | `data/SecretBox.kt:40` | Informativa | MASVS-CRYPTO-2 | Confirmado | Sin byte de versión ni plan de rotación de la clave `egtrans_secrets_v1`. | §3.4 |
| CRY-005 | `data/SecretBox.kt:45-51`, `:22-25` | Baja (1.9) | MASVS-CRYPTO-2 | Confirmado | `runCatching{}.getOrNull()` confunde manipulación (`AEADBadTagException`) con clave perdida. `decrypt` crea una clave si no existe. La interfaz dice «(guardada)» aunque no se pueda descifrar. | §3.4 |
| CRY-006 | `data/SecretBox.kt:36-41` | Baja (2.5) | MASVS-CODE | Confirmado | Un fallo del Keystore al cifrar no se captura y cierra la app. No guarda nada en claro, lo cual es correcto. | `04` |
| CRY-007 | `data/SecretBox.kt:22-35` | Baja | MASVS-CRYPTO-2 | Sospechoso | La generación de la clave no está sincronizada: dos generaciones simultáneas pueden dejar cifrados huérfanos. | `@Synchronized` en `key()` |
| CRY-008 | `data/SecretBox.kt:27-33` | Informativa | MASVS-CRYPTO-2 | Confirmado | No se pide StrongBox; se puede pedir con `SDK_INT >= 28` y fallback controlado. | `04` |
| CRY-009 | `SettingsStore.kt`, `emt.rs` | Baja (1.9) | MASVS-STORAGE | Confirmado | Los secretos viven como `String` inmutables y los buffers intermedios no se ponen a cero. | `04` |
| CRY-010 | `core/src/emt.rs:12` | Informativa | MASVS-STORAGE-2 | Sospechoso | `#[derive(Debug)]` en `EmtCredentials`: un `{:?}` futuro mostraría la contraseña. | `Debug` manual que oculte secretos |
| CRY-011 | `core/src/http.rs:25-38` | Informativa | MASVS-NETWORK-1 | Sospechoso | `SSL_CERT_FILE` reemplaza las raíces de confianza también en Android. No es explotable por otra app. | Limitar con `#[cfg(not(target_os = "android"))]` |
| STO-001 (= CRY-012) | `ui/settings/DataScreen.kt:185-186`, `:217-218` | Baja (2.4) | MASVS-STORAGE-2 | Confirmado | Los campos de passKey y clave NAP no usan `KeyboardType.Password`, así que el teclado puede aprenderlos. | §3.5 |
| STO-002 | Proyecto (sin `FLAG_SECURE`) | Informativa | MASVS-PLATFORM-3 | Confirmado | La pantalla de credenciales no está protegida frente a capturas; los campos sí están enmascarados. | `03` |
| CRY-013 | `data/SettingsStore.kt` (email, clientId) | Informativa | MASVS-STORAGE-1 | Confirmado | El email y el X-ClientId están en claro (son identificadores, no secretos). | Aceptable |
| DEP-003 | `android/gradle/wrapper/gradle-wrapper.jar` | Baja | MASVS-CODE | Confirmado | El jar es el oficial de Gradle 8.14.x (comprobado por SHA-256), pero se usa la 9.9.4. | `gradle wrapper --gradle-version 9.9.4` |
| DEP-004 | `gradle-wrapper.properties:3` | Baja/Media | MASVS-CODE | Confirmado | Sin `distributionSha256Sum`. | `05` H-04 |
| DEP-008 | Manifiesto fusionado (MapLibre) | Baja | MASVS-PRIVACY | Confirmado | `ACCESS_WIFI_STATE` no aparece en `PRIVACY.md`. | Documentar o eliminar con `tools:node="remove"` |
| DEP-009 | Haze (dependencias transitivas) | Informativa | MASVS-CODE | Confirmado | Artefactos Compose de JetBrains; sin conflicto efectivo. | — |
| DEP-010 | `core/Cargo.toml` (webpki-roots) | Baja | MASVS-NETWORK-1 | Sospechoso | Las CA están dentro del binario: no siguen las revocaciones del sistema Android. | `rustls-platform-verifier` |
| DEP-011 | `android/app/build.gradle.kts:50` | Baja | MASVS-CODE | Confirmado | La release se firma con la clave de depuración sin avisar si faltan los secretos. | Fallar si se pide release firmado sin secretos |
| DBG-001 | `android/app/src/test` (no existe) | Baja | MASVS-CODE | Confirmado | Sin pruebas en la capa Android; tampoco de ida y vuelta de `SecretBox`. | `02` |
| DBG-002 | `ui/settings/DataScreen.kt:92` | Informativa | MASVS-CODE | Confirmado | El error al borrar un feed se descarta sin avisar al usuario. | `02` |

### 3.1 DEP-001 / DEP-002 – Secretos de firma en el CI

**Evidencia**
```yaml
# .github/workflows/ci.yml
on:
  push:
  pull_request:
...
  android:
    environment: release
...
      - name: Compilar APK de release
        env:
          ANDROID_KEYSTORE_PASSWORD: ${{ secrets.ANDROID_KEYSTORE_PASSWORD }}
```
**Explicación.** Cualquier push a cualquier rama del repositorio ejecuta el build con la clave de producción, y con él el código de todas las dependencias. Si alguien consigue permiso de escritura, o una acción o crate de terceros se ve comprometida, podría robar la clave de firma.

**Corrección**
- `ci.yml`: quitar `environment: release` y compilar sin firmar o con la clave de depuración.
- Nuevo `release.yml`, que se lanza solo con `push: tags: ['v*']`:
  1. Compila sin secretos.
  2. Firma en un paso aparte con `apksigner`, que es el único paso que recibe los secretos.
  3. Borra el `.jks` con `if: always()`.
- En GitHub, *Settings → Environments → release → Deployment branches and tags*: «Selected branches and tags», con `main` y `v*`.

**Verificación.** Un push a una rama de prueba no debe tener acceso a los secretos: el paso «Preparar la clave de firma» debe decir «Sin secretos de firma».

### 3.2 CRY-001 – Credenciales en redirecciones

**Evidencia**: `core/src/http.rs:39-50`. El agente se crea sin `https_only` ni `max_redirects`.

**Corrección (Rust)**: añadir `.https_only(true)` al agente y `max_redirects(0)` en las peticiones con cabeceras de credenciales (login EMT, llegadas EMT y descarga NAP). Si el NAP redirige, seguir la redirección a mano sin enviar `ApiKey` cuando cambie el host. El código está en `04-cripto.md`.

**Verificación**: una prueba con un servidor local que responda 302 a otro host comprueba que la cabecera no se reenvía.

### 3.3 CRY-002 – Token EMT tras borrar credenciales

**Evidencia**: `core/src/engine.rs:361-369`. Se devuelve el token en caché si no ha caducado, sin mirar con qué credenciales se obtuvo.

**Corrección**:
- Guardar junto al token una huella de las credenciales con las que se obtuvo (por ejemplo, el email o el clientId) y descartarlo si no coincide.
- Exponer `emt_logout()` y llamarlo desde «Borrar».
- Acotar el TTL a 24 h como máximo.

**Verificación**: prueba unitaria que, tras cambiar las credenciales, obliga a iniciar sesión de nuevo.

### 3.4 CRY-003 / CRY-004 / CRY-005 – Formato de cifrado v2 (un solo cambio)

**Corrección (Kotlin)**:
```kotlin
private const val VERSION: Byte = 2

fun encrypt(field: String, plain: String): String {
    val c = Cipher.getInstance(TRANSFORM)
    c.init(Cipher.ENCRYPT_MODE, key())
    c.updateAAD(byteArrayOf(VERSION) + field.toByteArray())   // liga el cifrado a su campo
    val body = c.doFinal(plain.toByteArray(Charsets.UTF_8))
    return Base64.encodeToString(byteArrayOf(VERSION) + c.iv + body, Base64.NO_WRAP)
}

sealed interface Opened { data class Ok(val value: String) : Opened; data object Tampered : Opened; data object KeyLost : Opened }
```
- `decrypt` debe distinguir `AEADBadTagException` (manipulación) de `KeyPermanentlyInvalidatedException` o la ausencia de la clave (clave perdida), y no debe crear una clave nueva al leer.
- La interfaz debe mostrar «Vuelve a introducir la contraseña» cuando un secreto no se pueda abrir.

**Migración**: al arrancar, leer los valores v1 (sin versión) con el esquema antiguo, volver a cifrarlos como v2 con su AAD, guardarlos con nombres de preferencia nuevos (`*_v2`) y borrar los antiguos.

**Verificación**:
- Prueba instrumentada de ida y vuelta.
- Copiar un cifrado de un campo a otro debe dar `Tampered`.

### 3.5 STO-001 – Teclado

```kotlin
keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false),
```
Hay que añadirlo en `DataScreen.kt:185` (passKey) y `:217` (clave NAP).

## 4. Buenas prácticas presentes

**Cifrado de secretos (Android Keystore)**
- Clave AES-256 no exportable en el Android Keystore, con propósito mínimo (`ENCRYPT | DECRYPT`), modo GCM sin relleno y `setRandomizedEncryptionRequired(true)`.
- El IV de 12 bytes lo genera el Keystore y se guarda junto al texto cifrado; tag de 128 bits.
- Un `Cipher` nuevo en cada operación.
- Ningún algoritmo débil, ningún `Random` inseguro y ninguna comparación de secretos.
- Si el Keystore falla, nunca se guarda en claro.

**Copias de seguridad, logs y componentes expuestos**
- Copias de seguridad desactivadas (`allowBackup=false`, `fullBackupContent=false` y reglas de extracción que excluyen todo).
- Ningún log en Kotlin ni en Rust.
- Solo la actividad principal está expuesta a otras apps y no hay deep links. El único receptor exportado de librerías, `ProfileInstallReceiver`, está protegido con el permiso `DUMP`, reservado al sistema.

**Red**
- TLS con rustls y las raíces de Mozilla, sin validadores permisivos.
- Todas las URL usan `https`; el tráfico en claro está desactivado.
- Los secretos nunca van en la URL.
- El token EMT solo se guarda en memoria.

**Datos descargados y base de datos**
- SQL siempre con parámetros enlazados.
- Los nombres de fichero se validan contra el catálogo de redes.
- El ZIP se lee sin extraerlo a disco.

**Dependencias, build y privacidad**
- `cargo deny` y OSV sin avisos.
- Sin BouncyCastle, sin `security-crypto` y sin SDK de analítica.
- El `GITHUB_TOKEN` tiene permisos mínimos (`contents: read`).
- R8 activo en release.
- APK alineado a 16 KB.
- Ubicación pedida solo al usarla.

## 5. Plan de remediación

| Fase | Hallazgos | Esfuerzo |
|---|---|---|
| 1 – Crítico | — | — |
| 2 – Alto (inmediato) | DEP-001, DEP-002 (workflow de release separado, environment restringido, secretos solo en el paso de firma) | 1–2 h |
| 3 – Medio | DEP-005, DEP-006, DEP-007, DEP-004, DEP-003 (integridad de Gradle y del CI) · CRY-001 y CRY-002 (red y sesión EMT, con pruebas) | 3–4 h |
| 4 – Bajo / Informativo | CRY-003 + CRY-004 + CRY-005 (formato v2 con migración), CRY-006, CRY-007, STO-001, DEP-008, DEP-010, DEP-011, DBG-001 (pruebas de `SecretBox`), DBG-002, CRY-008, CRY-009, CRY-010, CRY-011, STO-002 | 4–6 h |

La migración al formato v2 está descrita en §3.4: descifrar con el esquema antiguo, volver a cifrar con el nuevo y versionar.

## 6. No verificado

- **Pruebas dinámicas (fase 6)**: no se pudieron ejecutar. El emulador de este entorno no tiene aceleración por hardware y Android no terminó de arrancar en dos intentos de 30 minutos. La guía está en `06-dinamico.md`.
- **detekt, ktlint y semgrep**: no están instalados. Se sustituyeron por revisión manual y por los patrones aplicados con grep.
- **Configuración real del environment `release` en GitHub**: no es visible desde el repositorio y la API devolvió 403. De ella depende la severidad de DEP-001.
- **SHA de las acciones de GitHub y sus últimas versiones**: sin acceso a la API de GitHub.
- **NVD**: no se consultó directamente (sí OSV). Conviene confirmar SQLite 3.55.0, incluida en `libsqlite3-sys`, y la biblioteca nativa de MapLibre.
- **Redirecciones reales del NAP y de la EMT (CRY-001)**: no se observaron en ejecución.
- **Código generado por UniFFI y bibliotecas binarias** (`libmaplibre.so`, JNA): no se revisaron por dentro.

## 7. Checklist previa a publicación

- [ ] DEP-001 y DEP-002 corregidos; environment `release` limitado a `main` y a las etiquetas `v*`.
- [ ] `https_only` y sin redirecciones con credenciales (CRY-001).
- [ ] El token EMT se invalida al borrar las credenciales (CRY-002).
- [ ] Formato de cifrado v2 con migración probada (CRY-003, CRY-004, CRY-005).
- [ ] Teclado de contraseña en todos los campos secretos (STO-001).
- [ ] `distributionSha256Sum`, wrapper actualizado y verificación de dependencias (DEP-003, DEP-004, DEP-005).
- [ ] Acciones de GitHub fijadas por SHA (DEP-006).
- [ ] `PRIVACY.md` completo: correo de contacto y permiso `ACCESS_WIFI_STATE` (DEP-008).
- [ ] Release firmada con la clave propia, comprobada con `apksigner verify --print-certs`.
- [ ] Pruebas dinámicas de `06-dinamico.md` superadas en un dispositivo real.
- [ ] `cargo deny check` y lint sin errores en el CI.

## 8. Estado de las correcciones (11/12/2026)

| ID | Estado | Cómo se ha corregido | Verificación |
|---|---|---|---|
| DEP-001 | Corregido en el código · falta un ajuste en GitHub | `ci.yml` ya no usa el environment `release`. Nuevo `release.yml` (etiquetas `v*` o lanzamiento manual en `main`): un job compila sin secretos y otro, que no descarga el código ni ejecuta Gradle ni cargo, alinea y firma con `zipalign` y `apksigner`. **Pendiente del usuario**: limitar el environment a `main` y `v*`. | Revisión del YAML; se valida en la primera ejecución |
| DEP-002 | Corregido | Los secretos solo están en el paso «Alinear y firmar»; la clave se borra con `if: always()`. | Revisión del YAML |
| DEP-003 | Corregido | Wrapper regenerado con Gradle 9.9.4; el SHA-256 del jar coincide con el oficial (`621008af…`). | `sha256sum` |
| DEP-004 | Corregido | `distributionSha256Sum` en `gradle-wrapper.properties`. | Gradle descarga y verifica la distribución |
| DEP-005 | Corregido | `verification-metadata.xml` (SHA-256), generado con la caché vacía; filtrado por grupos del repositorio de Google. | Compilación completa con la caché vacía |
| DEP-006 | Corregido | Todas las acciones fijadas por SHA en su última versión (Node 24) y validación del wrapper (`gradle/actions/wrapper-validation`); `persist-credentials: false`. | SHA obtenidos con `git ls-remote` |
| DEP-007 | Corregido | `cargo-ndk 4.1.2 --locked`; sin caché de Rust en el workflow de release. | — |
| DEP-008 | Corregido | Permisos documentados en `PRIVACY.md` (versión 2). | — |
| DEP-009 | Sin cambios (informativo) | — | — |
| DEP-010 | Corregido | `EgTrans.withSystemRoots`: el núcleo confía en las CA del sistema Android (alias `system:` de `AndroidCAStore`, sin las del usuario); si no hay, usa las de Mozilla. | Prueba unitaria `system_roots_take_precedence` |
| DEP-011 | Corregido | Sin clave, la release sale sin firmar (nunca con la de depuración). | `app-release-unsigned.apk` |
| CRY-001 | Corregido | Solo HTTPS; redirecciones seguidas a mano: nunca a `http://`, las cabeceras solo se envían dentro del mismo origen, los POST no siguen redirecciones y hay un máximo de 5 saltos. | 7 pruebas nuevas, con servidores locales, y descarga real de CRTM (redirección a otro host), Renfe LD y tiempo real |
| CRY-002 | Corregido | Token ligado a la huella SHA-256 de las credenciales, TTL de 24 h como máximo y `emt_logout()` al borrar o cambiar las credenciales. | Pruebas `token_is_bound_to_the_credentials` y `token_ttl_is_capped` |
| CRY-003, CRY-004, CRY-005 | Corregido | Formato v2 (versión + AAD por campo), clave nueva `egtrans_secrets_v2` y migración automática desde v1, tras la cual se borra la clave antigua. Se distingue un dato alterado de una clave perdida, leer no crea claves y la interfaz pide volver a introducir el dato. | 10 pruebas JVM (`SecretCodecTest`) |
| CRY-006 | Corregido | Si falla el cifrado, se lanza `SecretStorageException`, se avisa y no se escribe nada. | Prueba `encryptionFailureNeverReturnsPlaintext` |
| CRY-007 | Corregido | `@Synchronized` en la creación de la clave. | Revisión |
| CRY-008 | Corregido | StrongBox cuando existe, con alternativa al TEE. | Prueba instrumentada (pendiente de ejecutar en un dispositivo) |
| CRY-009 | Mitigado | El núcleo borra de memoria (`zeroize`) las credenciales, las cabeceras y el token; Kotlin pone a cero los buffers. Los `String` de Compose y de UniFFI no se pueden borrar: es un riesgo residual aceptado. | Prueba `zeroize_clears_credentials` |
| CRY-010 | Corregido | `Debug` manual que oculta la contraseña y la passKey. | Prueba `debug_hides_secrets` |
| CRY-011 | Corregido | `SSL_CERT_FILE` solo fuera de Android. | Compilación condicional |
| CRY-012 / STO-001 | Corregido | `KeyboardType.Password` sin autocorrección en la passKey y la clave del NAP. | Revisión |
| CRY-013 | Aceptado | El email y el ClientId no son secretos. | — |
| STO-002 | Corregido | `FLAG_SECURE` mientras se ve «Datos y ajustes». | Revisión (pendiente de comprobar en un dispositivo) |
| DBG-001 | Corregido | Pruebas JVM del cifrado y prueba instrumentada con el Keystore real; la CI ejecuta las pruebas JVM. | `testDebugUnitTest`: 10/10 |
| DBG-002 | Corregido | Se muestra el error al borrar una fuente. | Revisión |

Sigue sin verificar: ejecución en un dispositivo (pruebas dinámicas, prueba instrumentada, migración real de datos v1 y `FLAG_SECURE`).
