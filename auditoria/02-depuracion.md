# Fase 2 – Depuración

## Herramientas

| Herramienta | Resultado |
|---|---|
| Gradle 9.9.4 / Kotlin 2.4.21 (Gradle DSL) | Disponible |
| `./gradlew :app:assembleDebug` | **Correcto** (`-PrustAbis=x86_64`) |
| `./gradlew :app:testDebugUnitTest` | Se ejecuta, pero **no hay tests** (`android/app/src/test` no existe) |
| `./gradlew :app:lintDebug` | 0 errores, 2 avisos, 3 sugerencias; **0 en la categoría Security** |
| `cargo test` (núcleo) | 26 pruebas superadas (14 unitarias, 12 de integración) |
| `cargo clippy --all-targets` | 0 avisos |
| detekt, ktlint, semgrep | **No instalados** → revisión manual y patrones con grep (ver «No verificado») |

### Lint (debug)

| Severidad | Id | Ubicación | Valoración |
|---|---|---|---|
| Warning | OldTargetApi | `build.gradle.kts:23` | targetSdk 36 deliberado (37 en vista previa). Informativo |
| Warning | ChromeOsAbiSupport | `build.gradle.kts:28` | Solo aparece al compilar una ABI. Informativo |
| Hint | AutoboxingStateCreation | `LineScreen.kt:82`, `LiveScreen.kt:61`, `StopScreen.kt:76` | Rendimiento menor, no seguridad |

## Hallazgos

### DBG-001 – Sin pruebas automáticas en la capa Android (incluido el cifrado)
- **Estado:** Confirmado · **Severidad:** Baja (CVSS 3.1: 0.0 — sin impacto directo; riesgo de regresión) · **MASVS:** MASVS-CODE
- **Evidencia:** no existe `android/app/src/test` ni `android/app/src/androidTest`; `SecretBox.kt` no tiene prueba de ida y vuelta.
- **Impacto:** un cambio futuro en `SecretBox` (p. ej. el tamaño del IV) podría dejar credenciales ilegibles sin que nada lo detecte.
- **Corrección:** prueba instrumentada (necesita el Keystore real):
  ```kotlin
  @RunWith(AndroidJUnit4::class)
  class SecretBoxTest {
      @Test fun idaYVuelta() {
          val c = SecretBox.encrypt("secreto")
          assertEquals("secreto", SecretBox.decrypt(c))
          assertNotEquals(SecretBox.encrypt("secreto"), c) // IV distinto en cada cifrado
      }
      @Test fun manipulacionDetectada() {
          val raw = Base64.decode(SecretBox.encrypt("x"), Base64.NO_WRAP).also { it[it.lastIndex] = (it.last() + 1).toByte() }
          assertNull(SecretBox.decrypt(Base64.encodeToString(raw, Base64.NO_WRAP)))
      }
  }
  ```

### DBG-002 – Error al borrar un feed se descarta en silencio
- **Estado:** Confirmado · **Severidad:** Informativa · **MASVS:** MASVS-CODE
- **Evidencia:** `ui/settings/DataScreen.kt:92` — `scope.launch { runCatching { repo.deleteFeed(f.id) }; reload() }`
- **Impacto:** si el borrado falla (p. ej. base de datos bloqueada), el usuario no recibe aviso. No afecta a datos sensibles (son horarios públicos).
- **Corrección:**
  ```kotlin
  scope.launch {
      runCatching { repo.deleteFeed(f.id) }.onFailure { errors[f.id] = it.userMessage() }
      reload()
  }
  ```

## Revisión manual (sin hallazgo)

- **Excepciones tragadas alrededor de cripto:** `SecretBox.decrypt` (`SecretBox.kt:45`) devuelve `null` ante cualquier fallo, documentado: la app trata el secreto como ausente y pide reintroducirlo; no guarda nada en claro. Revisado en profundidad en la fase 4.
- **Frontera Java↔Kotlin:** no hay Java; el código generado por UniFFI usa tipos Kotlin con nulabilidad explícita.
- **Fugas de memoria:** sin `GlobalScope`; los `object` (`SecretBox`, `Aurora`, `Routes`) no guardan `Context`. `SettingsStore` guarda el `Context` de la aplicación (`EgTransApp`), no de una Activity.
- **Concurrencia de `Cipher`:** se crea una instancia nueva en cada operación (`SecretBox.kt:38,48`).
- **Logs:** no hay `Log.*`, `println` ni Timber en Kotlin; en Rust no hay `println!`/`eprintln!` ni `log::` fuera de pruebas.
- **Secretos en `String`:** contraseña y claves viajan como `String` (UI → DataStore → Rust). Ver fase 4.
