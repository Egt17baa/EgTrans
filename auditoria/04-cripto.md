# Fase 4 – Revisión criptográfica de EgTrans

Fecha: 2026-12-10 · Commit revisado: `b56aaa3` · Revisión estática, sin modificar código.

## Alcance y contexto

| Pieza | Fichero |
|---|---|
| Cifrado de secretos (AES-256-GCM, Android Keystore, alias `egtrans_secrets_v1`) | `android/app/src/main/java/es/egtrans/app/data/SecretBox.kt` |
| Persistencia (DataStore `ajustes`) | `android/app/src/main/java/es/egtrans/app/data/SettingsStore.kt` |
| Entrada de secretos en la interfaz | `android/app/src/main/java/es/egtrans/app/ui/settings/DataScreen.kt` |
| Puente Kotlin → Rust | `android/app/src/main/java/es/egtrans/app/data/Repository.kt` |
| Credenciales y login EMT | `core/src/emt.rs`, `core/src/engine.rs` |
| Cliente HTTP/TLS (ureq 3.6.0 + rustls 0.23 con `ring` y `webpki-roots`) | `core/src/http.rs` |
| Copias de seguridad | `android/app/src/main/AndroidManifest.xml`, `res/xml/data_extraction_rules.xml` |

Lo que el checklist genérico da por hecho y aquí no se cumple: la app **sí usa red** (datos abiertos y credenciales de terceros), así que está justificada. **No usa BouncyCastle**, no deriva claves de contraseñas, no tiene MAC ni firmas propias. Por eso varios puntos quedan como "No aplica".

### Flujo de los datos

1. **Origen de la clave**: `SecretBox.key()` (SecretBox.kt:22-35). La primera vez que se usa genera en el Android Keystore una clave AES de 256 bits, no exportable, solo para cifrar y descifrar en modo GCM. No pide StrongBox ni autenticación del usuario. Si la clave falta, **también se genera desde el camino de descifrado** (`decrypt` → `key()`, línea 49).
2. **Dónde vive la clave**: solo en el Keystore. No hay material de clave en código, recursos, `BuildConfig` ni preferencias.
3. **IV**: lo genera el Keystore en `c.init(ENCRYPT_MODE, key())` (línea 39) y se lee de `c.iv`. Son 12 bytes aleatorios en cada cifrado.
4. **Qué se cifra**: la contraseña EMT (SettingsStore.kt:60), el passKey EMT (l.61) y la clave del NAP (l.68). El correo y el X-ClientId se guardan en claro (l.58-59).
5. **Formato guardado**: `Base64(IV[12] || ciphertext || tag[16])`, sin versión y sin AAD, en `files/datastore/ajustes.preferences_pb`. El directorio está excluido de la copia en la nube y de la transferencia entre dispositivos (`allowBackup="false"` y `data_extraction_rules.xml`).
6. **Descifrado**: `SettingsStore.emtCredentials()` y `napKey()` (l.75-85) llaman a `SecretBox.decrypt`. Cualquier fallo da `null` (`runCatching{}.getOrNull()`, SecretBox.kt:45-51).
7. **Uso**: `Repository` (l.33, 67, 69) pasa los `String` en claro por UniFFI a Rust. `emt::login_headers` (emt.rs:33-53) los copia a cabeceras HTTP (`email`/`password` o `X-ClientId`/`passKey`) de un GET a `https://openapi.emtmadrid.es/v2/mobilitylabs/user/login/` (engine.rs:370-374). La clave del NAP va en la cabecera `ApiKey` de la descarga de `https://nap.transportes.gob.es/api/Fichero/download/1766` (engine.rs:177-186).
8. **Token EMT**: se guarda solo en memoria, en `Mutex<Option<(String, i64)>>` (engine.rs:37), con caducidad `now + tokenSecExpiration`. No se escribe en disco.
9. **Si algo falla**: si falla el cifrado, la excepción sale sin capturar desde `dataStore.edit` y cierra la app; **no hay fallback en claro**. Si falla el descifrado, el secreto queda en `null` sin distinguir la causa.

---

## Hallazgos

### CRY-001 – Las cabeceras con credenciales (EMT y NAP) se reenvían en las redirecciones HTTP, incluso a otro host o a `http://`

- **Archivo:línea**: `core/src/http.rs:39-50` (configuración del agente) y `core/src/http.rs:77-81`, `107-112` (cabeceras añadidas con `req.header`). Llamantes: `core/src/engine.rs:370-374` (login EMT con `password`/`passKey`) y `core/src/engine.rs:178-186` (descarga del NAP con `ApiKey`).

```rust
// http.rs:39-50
let agent = ureq::Agent::config_builder()
    .timeout_global(Some(Duration::from_secs(600)))
    .timeout_connect(Some(Duration::from_secs(20)))
    .user_agent(concat!(...))
    .tls_config(TlsConfig::builder().root_certs(roots).build())
    .http_status_as_error(true)
    .build()
    .new_agent();
```
```rust
// engine.rs:178-180
let headers: Vec<(&str, &str)> = match (&key, def.requires_nap_key) {
    (Some(k), true) => vec![("ApiKey", k.as_str())],
```

- **Estado**: Confirmado en cuanto al comportamiento de la librería. La explotación es **Sospechosa**: hace falta una respuesta 3xx de `openapi.emtmadrid.es` o `nap.transportes.gob.es`.
- **Severidad**: Baja, 3.1. `CVSS:3.1/AV:N/AC:H/PR:N/UI:R/S:U/C:L/I:N/A:N`
- **MASVS**: MASVS-NETWORK-1 y MASVS-STORAGE-2 (fuga de credenciales).
- **Por qué es un problema**: en ureq-proto 0.7.2 (`src/client/redirect.rs`, `as_new_call`), al seguir una redirección solo se quitan `Authorization`, `Cookie` y `Content-Length`. Su propio test `redirect_removes_sensitive_values_and_keeps_remaining_casing` comprueba que una cabecera `X-SECRET` **se conserva** al redirigir a `http://other.test/`. El agente no fija `https_only(true)` ni `max_redirects(0)`, así que la configuración por defecto sigue hasta 10 redirecciones y admite `http`. Las credenciales de esta app no van en `Authorization` sino en cabeceras propias (`password`, `passKey`, `email`, `ApiKey`). En concreto:
  - El endpoint de descarga del NAP (`/api/Fichero/download/…`) puede redirigir a un almacenamiento de blobs o CDN. Si lo hace, la `ApiKey` del usuario llega a un tercero aunque todo sea HTTPS. No se ha podido comprobar en tiempo de ejecución.
  - Un 301/302 hacia `http://` (por error de configuración o por un open redirect del servidor) enviaría la contraseña de MobilityLabs en claro por la red.
- **Corrección (Rust)**: las peticiones con credenciales no deben seguir redirecciones. Además, todo el agente debe exigir HTTPS, porque todas las URL del catálogo lo son.

```rust
// http.rs – en el builder del agente
.https_only(true)

// http.rs – nueva variante para peticiones autenticadas
pub fn get_json_auth(&self, url: &str, headers: &[(&str, &str)]) -> Result<serde_json::Value> {
    let mut req = self.agent.get(url).config().max_redirects(0).build();
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let body = req.call()?.body_mut().read_to_string()?;
    Ok(serde_json::from_str(&body)?)
}
```
  Aplica lo mismo a `post_json` (lleva `accessToken`) y a `download` cuando `headers` no esté vacío. Si el NAP necesita la redirección, síguela a mano: lee `Location` y repite la petición **sin** `ApiKey` cuando el host cambie.
- **Migración de datos**: no aplica.

---

### CRY-002 – El token de acceso EMT en caché sobrevive al borrado o cambio de credenciales

- **Archivo:línea**: `core/src/engine.rs:361-369`, `376`. Contexto en `android/app/src/main/java/es/egtrans/app/ui/settings/DataScreen.kt:195`.

```rust
// engine.rs:361-369
fn emt_token(&self, c: &EmtCredentials, force: bool) -> Result<String> {
    let t = now();
    if !force {
        if let Some((tok, exp)) = lock(&self.emt_token).as_ref() {
            if *exp > t + 60 {
                return Ok(tok.clone());
            }
        }
    }
    let headers = emt::login_headers(c)?;
```
```kotlin
// DataScreen.kt:195
if (has) OutlinedButton(onClick = { scope.launch { settings.saveEmt("", "", "", ""); email = ""; status = "Credenciales borradas." } }) {
```

- **Estado**: Confirmado.
- **Severidad**: Baja, 3.3. `CVSS:3.1/AV:L/AC:L/PR:N/UI:R/S:U/C:N/I:L/A:N`
- **MASVS**: MASVS-AUTH (gestión de sesión local).
- **Por qué es un problema**: la caché comprueba la caducidad **antes** de mirar las credenciales y no guarda a qué cuenta pertenece el token. Si el usuario pulsa "Borrar", `emtArrivals` (engine.rs:330, `force = false`) sigue entrando en MobilityLabs con el token anterior hasta que caduca. El test de emt.rs:152 usa `tokenSecExpiration: 86399`, casi 24 horas. El mensaje "Credenciales borradas." es falso durante ese tiempo. Además, `t + ttl` (engine.rs:376) usa un `ttl` del servidor sin acotar. Con un valor extremo hay desbordamiento: pánico en debug, en release el valor da la vuelta y el token se trata como caducado.
- **Corrección (Rust + Kotlin)**:

```rust
// engine.rs
struct CachedToken { token: String, exp: i64, creds: EmtCredentials }
emt_token: Mutex<Option<CachedToken>>,

fn emt_token(&self, c: &EmtCredentials, force: bool) -> Result<String> {
    let headers = emt::login_headers(c)?;          // sin credenciales => error y se descarta la caché
    let t = now();
    if !force {
        if let Some(ct) = lock(&self.emt_token).as_ref() {
            if ct.creds == *c && ct.exp > t.saturating_add(60) {   // EmtCredentials: derivar PartialEq
                return Ok(ct.token.clone());
            }
        }
    }
    // ... login ...
    let ttl = ttl.clamp(0, 24 * 3600);
    *lock(&self.emt_token) = Some(CachedToken { token: tok.clone(), exp: t.saturating_add(ttl), creds: c.clone() });
    Ok(tok)
}

pub fn emt_forget_token(&self) { *lock(&self.emt_token) = None; }   // exportar con #[uniffi::export]
```
  La comparación `ct.creds == *c` es local y no la puede observar un atacante remoto, así que no necesita tiempo constante. En Kotlin, `Repository` debe llamar a `core.emtForgetToken()` después de cada `settings.saveEmt(...)`. Además, `emtArrivals` debe devolver el error de credenciales cuando `login_headers` falle.
- **Migración de datos**: no aplica, el token solo está en memoria.

---

### CRY-003 – GCM sin AAD: los textos cifrados son intercambiables entre campos

- **Archivo:línea**: `android/app/src/main/java/es/egtrans/app/data/SecretBox.kt:37-42` y `45-51`. Los usos están en `SettingsStore.kt:60`, `61`, `68`, `79`, `81` y `85`.

```kotlin
// SecretBox.kt:39-40
c.init(Cipher.ENCRYPT_MODE, key()) // el Keystore genera el IV aleatorio
val out = c.iv + c.doFinal(plain.toByteArray(Charsets.UTF_8))
```

- **Estado**: Confirmado.
- **Severidad**: Baja, 3.0. `CVSS:3.1/AV:L/AC:H/PR:H/UI:N/S:U/C:L/I:L/A:N`
- **MASVS**: MASVS-CRYPTO-2.
- **Por qué es un problema**: los tres secretos usan la misma clave y no llevan contexto autenticado. Alguien que pueda escribir en `files/datastore/ajustes.preferences_pb` (root, una copia de `run-as` en debug o un fallo futuro en el sandbox) puede copiar el valor de `nap_key_enc` en `emt_pass_key_enc`. El tag GCM se verifica sin problema y `login_headers` envía **la clave del NAP como cabecera `passKey` a `openapi.emtmadrid.es`**, o sea, a otro proveedor. También se puede restaurar un cifrado antiguo (rollback) sin que se note.
- **Corrección (Kotlin)**: liga cada cifrado al nombre del campo y a la versión del esquema.

```kotlin
fun encrypt(plain: String, field: String): String {
    val c = Cipher.getInstance(TRANSFORM)
    c.init(Cipher.ENCRYPT_MODE, key())
    c.updateAAD(aad(field))
    val pt = plain.toByteArray(Charsets.UTF_8)
    try {
        val out = byteArrayOf(FORMAT_V2) + c.iv + c.doFinal(pt)
        return Base64.encodeToString(out, Base64.NO_WRAP)
    } finally { pt.fill(0) }
}

private fun aad(field: String) = "egtrans/secretbox/v2/$field".toByteArray(Charsets.UTF_8)
```
  Llamadas: `SecretBox.encrypt(password, "emt_password")`, `SecretBox.encrypt(passKey.trim(), "emt_pass_key")`, `SecretBox.encrypt(key.trim(), "nap_key")`. Para descifrar se pasa el mismo `field`.
- **Migración de datos**: ver el plan conjunto en CRY-004.

---

### CRY-004 – El texto cifrado no lleva versión de esquema; no hay plan de rotación

- **Archivo:línea**: `SecretBox.kt:17`, `40-41`, `46-50`.

```kotlin
private const val ALIAS = "egtrans_secrets_v1"
...
val out = c.iv + c.doFinal(plain.toByteArray(Charsets.UTF_8))
return Base64.encodeToString(out, Base64.NO_WRAP)
```

- **Estado**: Confirmado.
- **Severidad**: Informativa (sin vector CVSS: no es explotable por sí solo, pero impide corregir CRY-003 limpiamente).
- **MASVS**: MASVS-CRYPTO-2.
- **Por qué es un problema**: el alias lleva `_v1`, pero el valor guardado no indica qué alias, formato o AAD se usó. Al añadir AAD o rotar a `egtrans_secrets_v2`, `decrypt` no puede saber cómo leer cada valor. Lo único que puede hacer es probar y fallar, y el fallo queda oculto en `runCatching` (CRY-005).
- **Corrección y plan de migración (CRY-003 + CRY-004)**:
  1. Nuevo formato: `0x02 || IV[12] || ct || tag[16]` con AAD `egtrans/secretbox/v2/<campo>`. Puede seguir usando el alias `egtrans_secrets_v1`, porque la clave no cambia, solo el formato. Si se rota la clave, el byte de versión decide el alias.
  2. Lectura: si `raw.size == 12 + n + 16` y `raw[0] != 0x02`, o si el primer byte no es una versión conocida, es el formato heredado. Se descifra sin AAD con el código actual y se **vuelve a cifrar en v2** dentro de un `dataStore.edit`. Un IV aleatorio puede empezar por `0x02` (probabilidad 1/256), así que para distinguir sin ambigüedad lo mejor es cambiar también el **nombre de la clave de preferencia**, por ejemplo `emt_password_enc` → `emt_password_enc2`:

```kotlin
suspend fun migrateSecretsIfNeeded() = context.dataStore.edit { p ->
    fun move(old: Preferences.Key<String>, new: Preferences.Key<String>, field: String) {
        val legacy = p[old] ?: return
        when (val r = SecretBox.decryptLegacy(legacy)) {
            is SecretBox.Result.Ok -> p[new] = SecretBox.encrypt(r.value, field)
            else -> Unit // no se puede recuperar: se borra y se pide al usuario que la vuelva a escribir
        }
        p.remove(old)
    }
    move(K.emtPasswordLegacy, K.emtPassword, "emt_password")
    move(K.emtPassKeyLegacy, K.emtPassKey, "emt_pass_key")
    move(K.napKeyLegacy, K.napKey, "nap_key")
}
```
  3. Ejecutar `migrateSecretsIfNeeded()` una vez al arrancar (en `EgTransApp`, en segundo plano) y quitar `decryptLegacy` cuando ya no queden versiones antiguas instaladas.

---

### CRY-005 – `decrypt` se traga todos los errores (incluida `AEADBadTagException`) y crea claves desde el camino de lectura

- **Archivo:línea**: `SecretBox.kt:44-51` (y `22-35`), `SettingsStore.kt:41-45`, `79`, `81`, `85`.

```kotlin
/** Devuelve null si el dato no se puede descifrar (p. ej. clave borrada). */
fun decrypt(encoded: String): String? = runCatching {
    val raw = Base64.decode(encoded, Base64.NO_WRAP)
    require(raw.size > IV_LEN)
    val c = Cipher.getInstance(TRANSFORM)
    c.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(TAG_BITS, raw, 0, IV_LEN))
    String(c.doFinal(raw, IV_LEN, raw.size - IV_LEN), Charsets.UTF_8)
}.getOrNull()
```
```kotlin
// SettingsStore.kt:41-43
val hasEmtCredentials: Flow<Boolean> = context.dataStore.data.map {
    (!it[K.emtEmail].isNullOrBlank() && it[K.emtPassword] != null) ||
        (!it[K.emtClientId].isNullOrBlank() && it[K.emtPassKey] != null)
```

- **Estado**: Confirmado.
- **Severidad**: Baja, 1.9. `CVSS:3.1/AV:L/AC:H/PR:H/UI:N/S:U/C:N/I:N/A:L`
- **MASVS**: MASVS-CRYPTO-2 y MASVS-CODE (gestión de errores).
- **Por qué es un problema**:
  - Una manipulación (`AEADBadTagException`), un Base64 corrupto (`IllegalArgumentException`), una clave perdida (`UnrecoverableKeyException`, `InvalidKeyException`) o un fallo transitorio del Keystore (`ProviderException`) dan todos el mismo `null`. No queda rastro de un fallo de integridad.
  - `key()` **genera una clave nueva** si el alias no existe, también cuando se llama desde `decrypt`. Si el Keystore se ha borrado (por ejemplo, al restablecer el bloqueo de pantalla en algunos OEM o al migrar el dispositivo), cada lectura crea una clave nueva que nunca descifrará los datos existentes.
  - La interfaz se basa en la *presencia* del texto cifrado (`hasEmtCredentials`, `hasNapKey`). Muestra "Contraseña (guardada)" (DataScreen.kt:180) mientras el núcleo recibe `password = null` y responde "configura tu cuenta de EMT MobilityLabs en Ajustes". El dato roto nunca se borra.
  - `require(raw.size > IV_LEN)` permite entradas de 13 a 28 bytes que no pueden contener el tag de 16. `doFinal` las rechaza igualmente, pero el límite correcto es `IV_LEN + TAG_BITS / 8`.
- **Corrección (Kotlin)**:

```kotlin
sealed interface DecryptResult {
    data class Ok(val value: String) : DecryptResult
    data object Tampered : DecryptResult      // AEADBadTagException o formato inválido
    data object KeyLost : DecryptResult       // alias inexistente o clave invalidada
    data class Transient(val e: Exception) : DecryptResult
}

private fun existingKey(): SecretKey? =
    (KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        .getEntry(ALIAS, null) as? KeyStore.SecretKeyEntry)?.secretKey

fun decrypt(encoded: String, field: String): DecryptResult {
    val raw = try { Base64.decode(encoded, Base64.NO_WRAP) } catch (e: IllegalArgumentException) { return DecryptResult.Tampered }
    if (raw.size < 1 + IV_LEN + TAG_BITS / 8 || raw[0] != FORMAT_V2) return DecryptResult.Tampered
    val key = existingKey() ?: return DecryptResult.KeyLost          // nunca genera en lectura
    return try {
        val c = Cipher.getInstance(TRANSFORM)
        c.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, raw, 1, IV_LEN))
        c.updateAAD(aad(field))
        val pt = c.doFinal(raw, 1 + IV_LEN, raw.size - 1 - IV_LEN)
        try { DecryptResult.Ok(String(pt, Charsets.UTF_8)) } finally { pt.fill(0) }
    } catch (e: AEADBadTagException) {
        DecryptResult.Tampered
    } catch (e: KeyPermanentlyInvalidatedException) {
        DecryptResult.KeyLost
    } catch (e: UnrecoverableKeyException) {
        DecryptResult.KeyLost
    } catch (e: GeneralSecurityException) {
        DecryptResult.Transient(e)
    } catch (e: ProviderException) {
        DecryptResult.Transient(e)
    }
}
```
  En `SettingsStore`, ante `Tampered` o `KeyLost`, borra la preferencia y expone un estado "credenciales que hay que volver a escribir". `hasEmtCredentials` debe reflejar ese estado y no solo la presencia del valor. Ante `Transient`, no borres nada y avisa al usuario.
- **Migración de datos**: incluida en el plan de CRY-004.

---

### CRY-006 – Un fallo del Keystore al cifrar cierra la app (sin fallback en claro, lo cual es correcto)

- **Archivo:línea**: `SecretBox.kt:37-42`, `SettingsStore.kt:57-64`, `68`, `DataScreen.kt:189-193`, `220`.

```kotlin
// DataScreen.kt:189-191
scope.launch {
    settings.saveEmt(email, password, clientId, passKey)
    password = ""; passKey = ""
```

- **Estado**: Confirmado.
- **Severidad**: Baja, 2.5. `CVSS:3.1/AV:L/AC:H/PR:N/UI:R/S:U/C:N/I:N/A:L`
- **MASVS**: MASVS-CODE (gestión de errores).
- **Por qué es un problema**: `KeyGenerator.generateKey()`, `Cipher.init` o `doFinal` pueden lanzar `ProviderException`, `KeyStoreException` o `InvalidKeyException`. Ocurre en dispositivos con el Keystore dañado o con TEE ocupado. La excepción sale de `dataStore.edit` y de la corrutina de `rememberCoroutineScope` sin capturar, y cierra el proceso. **Lo positivo**: no se guarda nada en claro y `edit` es atómico, así que no queda un estado a medias. Solo falta capturar el error y mostrar un mensaje.
- **Corrección (Kotlin)**:

```kotlin
// SettingsStore
suspend fun saveEmt(...): Result<Unit> = try {
    context.dataStore.edit { p -> /* igual que ahora */ }
    Result.success(Unit)
} catch (e: GeneralSecurityException) { Result.failure(e) }
  catch (e: ProviderException) { Result.failure(e) }
```
  En `DataScreen`, si falla, muestra "No se pudo proteger la credencial en este dispositivo; no se ha guardado". **No** añadas un fallback en claro.
- **Migración de datos**: no aplica.

---

### CRY-007 – `key()` no está sincronizado: generar la clave dos veces a la vez puede dejar textos cifrados huérfanos

- **Archivo:línea**: `SecretBox.kt:22-35`.

```kotlin
(ks.getEntry(ALIAS, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
```

- **Estado**: Sospechoso (carrera de comprobar y luego actuar; no reproducida).
- **Severidad**: Informativa.
- **MASVS**: MASVS-CRYPTO-2.
- **Por qué es un problema**: `DataStore.edit` ejecuta las transformaciones en serie, pero `decrypt` se llama desde `Repository` en `Dispatchers.IO`, fuera de `edit`. Si el alias no existe (primer uso, o clave perdida con datos antiguos), un `decrypt` en IO y un `encrypt` en `saveNapKey` pueden generar cada uno su clave. La segunda sobrescribe el alias y el valor cifrado con la primera queda indescifrable. Con CRY-005 el fallo no se ve. El caso es improbable, pero se resuelve fácilmente.
- **Corrección (Kotlin)**: `@Synchronized private fun getOrCreateKey()`, usado **solo** al cifrar. Para descifrar, `existingKey()` (ver CRY-005). La `SecretKey` se puede guardar en caché en un `@Volatile var`, porque es un handle y no contiene material de clave.
- **Migración de datos**: no aplica.

---

### CRY-008 – La clave no pide StrongBox

- **Archivo:línea**: `SecretBox.kt:26-33`.

```kotlin
KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
    .setKeySize(256)
    .setRandomizedEncryptionRequired(true)
    .build(),
```

- **Estado**: Confirmado (falta la opción).
- **Severidad**: Informativa. La clave ya es no exportable y en la práctica estará respaldada por TEE. Los secretos son credenciales de API gratuitas.
- **MASVS**: MASVS-CRYPTO-2.
- **Por qué importa poco aquí**: StrongBox solo añade resistencia frente a ataques físicos al SoC. Con `minSdk = 26` la API exige comprobar `SDK_INT >= 28` y prever un fallback.
- **Corrección (Kotlin)**, si se quiere aplicar:

```kotlin
fun spec(strongBox: Boolean) = KeyGenParameterSpec.Builder(ALIAS, PURPOSE_ENCRYPT or PURPOSE_DECRYPT)
    .setBlockModes(BLOCK_MODE_GCM).setEncryptionPaddings(ENCRYPTION_PADDING_NONE)
    .setKeySize(256).setRandomizedEncryptionRequired(true)
    .apply { if (strongBox && Build.VERSION.SDK_INT >= 28) setIsStrongBoxBacked(true) }
    .build()
try { gen.init(spec(true)); gen.generateKey() }
catch (e: StrongBoxUnavailableException) { gen.init(spec(false)); gen.generateKey() }
```
  Ojo: algunos StrongBox no admiten AES-256 y lanzan otra excepción. Prueba en dispositivos reales.
- **Migración de datos**: solo afecta a claves nuevas. Para migrar las existentes hay que rotar a `egtrans_secrets_v2` con el byte de versión de CRY-004.

---

### CRY-009 – Higiene de memoria: los secretos viven como `String` inmutables en Kotlin y Rust, y los buffers intermedios no se ponen a cero

- **Archivo:línea**:
  - `DataScreen.kt:166-168`, `208` (estado de Compose con `String`)
  - `SecretBox.kt:40` (`plain.toByteArray(...)` no se pone a cero), `SecretBox.kt:50` (el `ByteArray` de `doFinal` no se pone a cero)
  - `emt.rs:40`, `47` (`id.clone()`, `k.clone()`, `e.clone()`, `p.clone()`)
  - `engine.rs:37`, `376` (token en `String`)

```rust
// emt.rs:47
Ok(vec![("email", e.clone()), ("password", p.clone())])
```

- **Estado**: Confirmado.
- **Severidad**: Baja/Informativa, 1.9. `CVSS:3.1/AV:L/AC:H/PR:H/UI:N/S:U/C:L/I:N/A:N`
- **MASVS**: MASVS-STORAGE-2.
- **Por qué es un problema (y por qué es limitado)**: cada credencial deja varias copias en el heap: el `String` de Compose, el `String` descifrado, la copia UniFFI en `RustBuffer`, el `String` de Rust, el clon en `login_headers` y el buffer de cabeceras de ureq. Ninguna se pone a cero, y solo se pueden leer con un volcado de memoria del proceso (root o depurador). El `TextField` de Compose y la API de cabeceras de ureq obligan a usar `String`, así que **no tiene sentido intentar eliminarlas todas**. Basta con poner a cero los buffers que controla `SecretBox`.
- **Corrección**:
  - Kotlin: `pt.fill(0)` en `finally` después de `doFinal` y de `toByteArray` (ver código de CRY-003 y CRY-005).
  - Rust (opcional): `zeroize::Zeroizing<String>` para `headers` en `emt_token` y para el token en caché.

```rust
let headers: Vec<(&'static str, Zeroizing<String>)> = emt::login_headers(c)?;
```
- **Migración de datos**: no aplica.

---

### CRY-010 – `EmtCredentials` deriva `Debug` (Rust) y es un `data class` en Kotlin: un log futuro mostraría la contraseña

- **Archivo:línea**: `core/src/emt.rs:12-13`.

```rust
#[derive(Debug, Clone, uniffi::Record)]
pub struct EmtCredentials {
```

- **Estado**: Sospechoso. Hoy **no hay** ningún `println!`, `eprintln!`, `dbg!` ni `log::` en `core/src` (salvo `src/bin`), ni ningún `Log.`, `Timber` o `printStackTrace` en `android/app/src/main/java`. La feature `logging` de rustls no tiene ningún logger que la reciba (ni `android_logger` ni `env_logger` en `Cargo.lock`).
- **Severidad**: Informativa.
- **MASVS**: MASVS-STORAGE-2.
- **Por qué es un problema**: un `{:?}` en un error o en un log de depuración vuelca `password` y `pass_key`. Lo mismo pasa con `toString()` del `data class` que genera UniFFI en Kotlin.
- **Corrección (Rust)**:

```rust
#[derive(Clone, uniffi::Record)]
pub struct EmtCredentials { /* ... */ }

impl std::fmt::Debug for EmtCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmtCredentials")
            .field("email", &self.email)
            .field("password", &self.password.as_ref().map(|_| "<redactado>"))
            .field("client_id", &self.client_id)
            .field("pass_key", &self.pass_key.as_ref().map(|_| "<redactado>"))
            .finish()
    }
}
```
  En Kotlin no se puede cambiar `toString()` del tipo generado. Añade una regla en la revisión de código o en Detekt que prohíba registrar `EmtCredentials`.

---

### CRY-011 – `SSL_CERT_FILE` sustituye (no amplía) las raíces de confianza también en Android

- **Archivo:línea**: `core/src/http.rs:24-38`.

```rust
// En escritorio/CI puede haber un proxy con CA propia (SSL_CERT_FILE).
let roots = std::env::var("SSL_CERT_FILE")
    .ok()
    .and_then(|p| std::fs::read(p).ok())
    ...
    .map(|certs| RootCerts::Specific(Arc::new(certs)))
    .unwrap_or(RootCerts::WebPki);
```

- **Estado**: Sospechoso. En Android esa variable de entorno no se fija normalmente.
- **Severidad**: Informativa. El vector teórico es 3.0, `CVSS:3.1/AV:L/AC:H/PR:H/UI:N/S:U/C:L/I:L/A:N`. Para aprovecharlo hace falta ejecutar código dentro del proceso, que ya permitiría leer los secretos directamente.
- **MASVS**: MASVS-NETWORK-2.
- **Por qué es un problema**: la ruta está pensada para escritorio y CI, pero se compila también en el `.so` de Android. Si algo en el proceso hace `Os.setenv("SSL_CERT_FILE", ...)` (una SDK de terceros, un arnés de pruebas que acaba en release), **todas** las conexiones, incluido el login EMT, confiarán solo en la CA de ese fichero. Además, si el fichero existe pero no contiene certificados, se vuelve en silencio a WebPKI, lo cual es razonable.
- **Corrección (Rust)**:

```rust
#[cfg(not(target_os = "android"))]
fn roots() -> RootCerts { /* lógica actual con SSL_CERT_FILE */ }
#[cfg(target_os = "android")]
fn roots() -> RootCerts { RootCerts::WebPki }
```
- **Migración de datos**: no aplica.

---

### CRY-012 – Los campos del passKey y de la clave del NAP no desactivan el aprendizaje del teclado

- **Archivo:línea**: `DataScreen.kt:185-186`, `217-218` (el campo de contraseña de 180-182 sí usa `KeyboardType.Password`).

```kotlin
OutlinedTextField(passKey, { passKey = it }, label = { Text("passKey") }, singleLine = true,
    visualTransformation = PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth())
```

- **Estado**: Sospechoso. Depende del IME: `PasswordVisualTransformation` solo oculta el texto en pantalla y no le dice al teclado que es un campo sensible.
- **Severidad**: Baja, 2.5. `CVSS:3.1/AV:L/AC:H/PR:L/UI:N/S:U/C:L/I:N/A:N`
- **MASVS**: MASVS-STORAGE-2.
- **Por qué es un problema**: sin `KeyboardType.Password`, Gboard y otros teclados pueden añadir el passKey o la `ApiKey` del NAP a su diccionario o a las sugerencias, y en algunos casos sincronizarlo. Así el secreto acaba fuera del Keystore.
- **Corrección (Kotlin)**:

```kotlin
keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false)
```
  Aplícalo en las líneas 185 y 217.

---

### CRY-013 – El correo y el X-ClientId se guardan en claro en DataStore

- **Archivo:línea**: `SettingsStore.kt:58-59`.

```kotlin
setOrRemove(p, K.emtEmail, email.trim())
setOrRemove(p, K.emtClientId, clientId.trim())
```

- **Estado**: Confirmado (decisión de diseño).
- **Severidad**: Informativa.
- **MASVS**: MASVS-STORAGE-1 y MASVS-PRIVACY.
- **Por qué es un problema**: el X-ClientId solo es un identificador y no sirve sin el passKey, que sí está cifrado. El correo es un dato personal. Ninguno de los dos sale del dispositivo por copia de seguridad (exclusiones de `data_extraction_rules.xml` y `allowBackup="false"`). Se anota por coherencia con el texto de la interfaz ("Tus credenciales se cifran…").
- **Corrección**: opcional. Cifra `emt_email` con `SecretBox.encrypt(email, "emt_email")` y descifra en `emtEmail` cuando se muestre. La migración es la misma que en CRY-004 (clave de preferencia nueva y reescritura al arrancar).

---

## Lo que está bien

- **Clave en Keystore, no exportable**, AES-256, `PURPOSE_ENCRYPT or PURPOSE_DECRYPT` (propósito mínimo), solo `BLOCK_MODE_GCM` y `ENCRYPTION_PADDING_NONE`, `setRandomizedEncryptionRequired(true)` (SecretBox.kt:25-34). No hay claves en código, recursos, `BuildConfig` ni preferencias.
- **IV de 12 bytes generado por el Keystore** y leído de `c.iv` (SecretBox.kt:39-40). No hay contador ni IV fijo, y nada se reinicia al reinstalar. Con la randomización obligatoria, el Keystore ni siquiera aceptaría un IV impuesto por la app.
- **Tag de 128 bits** (`TAG_BITS = 128`, SecretBox.kt:19, 49).
- **Un `Cipher` nuevo en cada operación** (SecretBox.kt:38, 48), sin estado compartido entre hilos.
- **Ningún algoritmo débil**: no aparecen ECB, `Cipher.getInstance("AES")`, DES, RC4, MD5, SHA-1 ni RSA/PKCS1.
- **Aleatoriedad**: no se usa `java.util.Random`, `kotlin.random`, `Math.random` ni `SHA1PRNG` en ningún sitio relacionado con secretos. Toda la aleatoriedad criptográfica la aportan el Keystore y rustls/ring.
- **No hay fallback en claro**: si el Keystore falla al cifrar, no se guarda nada (CRY-006 es solo de disponibilidad).
- **Copias de seguridad**: `allowBackup="false"`, `fullBackupContent="false"` y `data_extraction_rules.xml` excluyen `root`, `file`, `database` y `sharedpref` en la nube y en la transferencia entre dispositivos. Esto evita restaurar textos cifrados sin su clave en otro dispositivo.
- **TLS**: rustls 0.23 con el proveedor `ring` y raíces `webpki-roots`. No hay verificadores personalizados, `dangerous()` ni desactivación de la comprobación de nombre. Las URL del catálogo y de la EMT son todas `https://` (no aparece `http://` en `core/src`). Al no usar el almacén del sistema, la app tampoco confía en CA instaladas por el usuario.
- **Los secretos nunca van en la URL**, siempre en cabeceras (emt.rs:40, 47; engine.rs:179, 338), así que no aparecen en los mensajes de error de ureq que muestra `userMessage()` (Repository.kt:73-80).
- **El token EMT solo está en memoria**, nunca en disco, y se renueva automáticamente ante el código 80 (engine.rs:339-341).
- **Sin logs de secretos**: no hay `Log`/`println!`/`dbg!` sobre credenciales y no hay logger instalado para la feature `logging` de rustls.
- **Campo de contraseña EMT** con `PasswordVisualTransformation` y `KeyboardType.Password` (DataScreen.kt:180-182). Los campos se vacían después de guardar (l.191, 220).
- **R8 activado** en release (`isMinifyEnabled = true`).

---

## Checklist de la fase 4

| # | Punto del checklist | Estado | Referencia |
|---|---|---|---|
| 1 | Claves en Android Keystore (no en código, recursos, prefs ni ficheros) | OK | SecretBox.kt:22-35 |
| 2 | StrongBox con fallback controlado | Hallazgo Confirmado (informativo) | CRY-008 |
| 3 | `setUserAuthenticationRequired` / invalidación biométrica | No aplica (justificado: credenciales de API gratuitas que se usan en segundo plano en cada consulta; pedir biometría cada vez sería desproporcionado) | SecretBox.kt:26-33 |
| 4 | Propósito mínimo y `setRandomizedEncryptionRequired(true)` | OK | SecretBox.kt:27, 31 |
| 5 | Claves BC generadas fuera del Keystore y envueltas | No aplica (no hay BouncyCastle) | — |
| 6 | Rotación y versión de clave junto al texto cifrado | Hallazgo Confirmado | CRY-004 |
| 7 | Algoritmos prohibidos (ECB, DES, 3DES, RC4, MD5, SHA-1, RSA-PKCS1) | OK | SecretBox.kt:18 |
| 8 | Algoritmo preferido (AES-256-GCM) | OK | SecretBox.kt:18, 30 |
| 9 | CBC sin MAC | No aplica | — |
| 10 | IV GCM de 12 bytes, único, generado por el Keystore | OK | SecretBox.kt:20, 39-40 |
| 11 | IV que se reinicia tras reinstalar o contador | No aplica (IV aleatorio) | — |
| 12 | Tag de 128 bits | OK | SecretBox.kt:19 |
| 13 | AAD con contexto | Hallazgo Confirmado | CRY-003 |
| 14 | `AEADBadTagException` tratada como fallo de integridad | Hallazgo Confirmado | CRY-005 |
| 15 | `runCatching` que traga errores | Hallazgo Confirmado | CRY-005 (SecretBox.kt:45-51) |
| 16 | Aleatoriedad (`SecureRandom` sin semilla; nada de `Random` ni `SHA1PRNG`) | OK | — |
| 17 | Derivación de claves (Argon2id / PBKDF2, sal) | No aplica (no se derivan claves de contraseñas) | — |
| 18 | PIN corto + Keystore + límite de intentos | No aplica | — |
| 19 | Verificación de firmas con el booleano comprobado | No aplica | — |
| 20 | ECDH / acuerdo de claves | No aplica | — |
| 21 | Comparación en tiempo constante de MAC, hash, PIN o secretos | No aplica (no se compara ningún secreto ni en Kotlin ni en Rust; `check_code` en emt.rs compara códigos de respuesta públicos) | emt.rs:55-73 |
| 22 | Misma clave para cifrar y para MAC | No aplica (no hay MAC aparte; GCM autentica) | — |
| 23 | Proveedor BC por nombre `"BC"` / versión de `bcprov` / mezcla de Keystore con BC | No aplica | — |
| 24 | Higiene de memoria (`ByteArray`/`CharArray` + `fill(0)`, `String` frente a `CharArray`) | Hallazgo Confirmado (bajo) | CRY-009 |
| 25 | Concurrencia de `Cipher` | OK (instancia por operación) | SecretBox.kt:38, 48 |
| 26 | Concurrencia en la creación de la clave | Hallazgo Sospechoso | CRY-007 |
| 27 | Fallback silencioso a almacenamiento en claro si el Keystore falla | OK (no existe; el fallo cierra la app) | CRY-006 |
| 28 | Gestión de errores al cifrar | Hallazgo Confirmado | CRY-006 |
| 29 | Texto cifrado sin versión de esquema | Hallazgo Confirmado | CRY-004 |
| 30 | Copias de seguridad que incluyan datos cifrados o claves envueltas | OK | AndroidManifest.xml:12-14, data_extraction_rules.xml |
| 31 | Validación TLS (rustls, webpki-roots, sin verificadores permisivos) | OK | http.rs:39-50 |
| 32 | Anulación de raíces por `SSL_CERT_FILE` | Hallazgo Sospechoso | CRY-011 |
| 33 | Credenciales reenviadas en redirecciones / sin `https_only` | Hallazgo Confirmado (explotación sospechosa) | CRY-001 |
| 34 | Token EMT en memoria: persistencia y ciclo de vida | Hallazgo Confirmado (no se invalida); OK en persistencia | CRY-002 |
| 35 | Secretos en logs | OK (hoy); Hallazgo Sospechoso por `Debug` derivado | CRY-010 |
| 36 | Secretos en la URL o en mensajes de error | OK | engine.rs:179, 338; Repository.kt:73-80 |
| 37 | Fuga por el teclado en campos secretos | Hallazgo Sospechoso | CRY-012 |
| 38 | Datos de cuenta en claro en DataStore | Hallazgo Confirmado (informativo) | CRY-013 |

## Prioridad recomendada

1. **CRY-001**: `https_only(true)` y `max_redirects(0)` en las peticiones con credenciales. Es un cambio pequeño y evita la única fuga por red posible.
2. **CRY-002**: invalidar el token al borrar o cambiar credenciales.
3. **CRY-005 + CRY-003 + CRY-004** juntos: un solo cambio de formato (`v2` con AAD y versión, con la migración descrita) y descifrado con resultados tipados.
4. **CRY-006, CRY-007, CRY-012**: robustez y cambios menores en la interfaz.
5. **CRY-008, CRY-009, CRY-010, CRY-011, CRY-013**: mejoras de defensa en profundidad.
