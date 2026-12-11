# Apariencia — plan de implementación

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Objetivo:** pantalla «Apariencia» para elegir modo, estilo de los paneles y paleta, con Android 14 como versión mínima.

**Arquitectura:** los ajustes se guardan en el DataStore existente (`SettingsStore`). `EgTransTheme` construye el `ColorScheme` a partir de la paleta y el modo, y publica dos `CompositionLocal`: los colores de la paleta (`LocalPalette`) y los valores del estilo (`LocalGlassTokens`). Los componentes de `Glass.kt` y las pantallas leen esos valores en vez de los colores fijos de `Aurora`. Los colores se calculan en Kotlin puro sobre enteros ARGB, para probarlos en la JVM sin dispositivo.

**Tecnología:** Kotlin, Jetpack Compose, Material 3, DataStore Preferences y Haze 2.2.0, que ya están en el proyecto. **Sin dependencias nuevas.**

**Diseño:** `docs/superpowers/specs/2026-12-11-apariencia-design.md`

## Restricciones globales

- `minSdk = 34` (Android 14). `targetSdk` y `compileSdk` no cambian.
- Valores por defecto: modo **Como el sistema**, estilo **Desenfocado**, paleta **Noche**.
- Textos exactos de la interfaz:
  - Pantalla: «Apariencia».
  - Grupos: «Modo», «Estilo», «Paleta».
  - Modos: «Oscuro», «Claro», «Como el sistema».
  - Estilos: «Sólido», «Vidrio», «Desenfocado», «Cristal», «Transparente».
  - Paletas: «Noche», «Océano», «Bosque», «Atardecer», «Personalizada».
- Contraste WCAG AA: al menos **4,5:1** entre el texto (`onSurface`, `onSurfaceVariant`, `primary` como texto y los tres colores de puntualidad) y cada fondo efectivo de cada combinación de paleta, modo y estilo.
- Los colores de puntualidad (a tiempo, retraso leve, retraso o cancelado) deben distinguirse: una diferencia de tono de al menos 30° entre cada par.
- Los cambios se aplican sin reiniciar la app y se conservan entre sesiones.
- No cambian las tipografías, los tamaños ni la disposición de las pantallas.
- Interfaz y comentarios en español, como el resto del proyecto.

## Puntos a vigilar en la revisión

1. **Color personalizado extremo** (amarillo puro `0xFFFFFF00`, casi negro `0xFF050505`, gris sin saturación `0xFF808080`, blanco): la paleta derivada debe seguir legible. Lo cubre `PaletteContrastTest` en la tarea 2.
2. **Ajustes guardados ilegibles o de una versión futura** (un valor de enumerado desconocido, un color no numérico): se usan los valores por defecto sin fallar. Lo cubre `AppearanceSettingsTest` en la tarea 1.
3. **El sistema cambia a oscuro por la noche con «Como el sistema»**: la app cambia sin reiniciar, porque usa `isSystemInDarkTheme()`, que es reactivo. Comprobación manual en la tarea 5.
4. **Modo claro**: los iconos de la barra de estado y de navegación tienen que verse (oscuros sobre fondo claro). Comprobación manual en la tarea 5.
5. **Estilo «Transparente» sobre las luces más intensas del fondo**: el texto sigue siendo legible porque se mide contra cada luz a su opacidad máxima. Lo cubre `PaletteContrastTest` en la tarea 2.

---

### Tarea 1: Modelo de ajustes y guardado

**Ficheros:**
- Crear: `android/app/src/main/java/es/egtrans/app/ui/theme/Appearance.kt`
- Modificar: `android/app/src/main/java/es/egtrans/app/data/SettingsStore.kt`, añadiendo las claves `K.themeMode`, `K.glassStyle`, `K.palette` y `K.customSeed`.
- Prueba: `android/app/src/test/java/es/egtrans/app/ui/theme/AppearanceSettingsTest.kt`

**Interfaces:**
- Produce:
  - `enum class ThemeMode(val label: String) { DARK("Oscuro"), LIGHT("Claro"), SYSTEM("Como el sistema") }`
  - `enum class GlassStyle(val label: String) { SOLID("Sólido"), TINTED("Vidrio"), FROSTED("Desenfocado"), CRYSTAL("Cristal"), CLEAR("Transparente") }`
  - `enum class PaletteId(val label: String) { NIGHT("Noche"), OCEAN("Océano"), FOREST("Bosque"), SUNSET("Atardecer"), CUSTOM("Personalizada") }`
  - `data class AppearanceSettings(val mode: ThemeMode = ThemeMode.SYSTEM, val style: GlassStyle = GlassStyle.FROSTED, val palette: PaletteId = PaletteId.NIGHT, val customSeed: Int = 0xFF8B5CF6.toInt())`
  - `fun AppearanceSettings.Companion.fromStored(mode: String?, style: String?, palette: String?, seed: String?): AppearanceSettings`
  - `SettingsStore.appearance: Flow<AppearanceSettings>`
  - `suspend fun SettingsStore.setAppearance(value: AppearanceSettings)`, que guarda los nombres de los enumerados y el color como texto decimal.

- [ ] **Paso 1: escribir la prueba que falla**

```kotlin
class AppearanceSettingsTest {
    @Test fun defaults() =
        assertEquals(AppearanceSettings(ThemeMode.SYSTEM, GlassStyle.FROSTED, PaletteId.NIGHT, 0xFF8B5CF6.toInt()), AppearanceSettings())
    @Test fun nothingStoredGivesDefaults() =
        assertEquals(AppearanceSettings(), AppearanceSettings.fromStored(null, null, null, null))
    @Test fun storedValuesAreRead() =
        assertEquals(
            AppearanceSettings(ThemeMode.LIGHT, GlassStyle.CRYSTAL, PaletteId.CUSTOM, 0xFF00AA55.toInt()),
            AppearanceSettings.fromStored("LIGHT", "CRYSTAL", "CUSTOM", (0xFF00AA55.toInt()).toString()),
        )
    @Test fun unknownOrBrokenValuesFallBackOneByOne() =
        assertEquals(
            AppearanceSettings(ThemeMode.DARK, GlassStyle.FROSTED, PaletteId.NIGHT, 0xFF8B5CF6.toInt()),
            AppearanceSettings.fromStored("DARK", "HOLOGRAM", "", "verde"),
        )
}
```

- [ ] **Paso 2: comprobar que falla**

Ejecutar: `cd android && ./gradlew :app:testDebugUnitTest --tests '*AppearanceSettingsTest'`
Esperado: no compila, porque `AppearanceSettings` no existe.

- [ ] **Paso 3: implementar** `Appearance.kt` y las dos funciones de `SettingsStore`. El color se guarda siempre con alfa opaco (`seed or 0xFF000000.toInt()`).

- [ ] **Paso 4: comprobar que pasa**

Ejecutar el mismo comando. Esperado: 4 pruebas OK.

- [ ] **Paso 5: commit** («Apariencia: modelo de ajustes y guardado»).

### Tarea 2: Colores, paletas y estilos (Kotlin puro)

**Ficheros:**
- Crear: `ui/theme/ColorMath.kt`, `ui/theme/Palettes.kt` y `ui/theme/GlassTokens.kt`, en `android/app/src/main/java/es/egtrans/app/`.
- Pruebas: `ColorMathTest.kt` y `PaletteContrastTest.kt`, en `android/app/src/test/java/es/egtrans/app/ui/theme/`.

**Interfaces:**
- Consume: `PaletteId` y `GlassStyle` (tarea 1).
- Produce:
  - `object ColorMath`, sobre enteros ARGB:
    - `fun contrast(a: Int, b: Int): Double` (relación WCAG 2.x)
    - `fun over(top: Int, bottom: Int): Int` (composición alfa, devuelve un color opaco)
    - `fun withAlpha(c: Int, a: Float): Int`
    - `fun hue(c: Int): Float`
    - `fun hsl(h: Float, s: Float, l: Float): Int`
  - `data class PaletteColors(val bgTop: Int, val bgBottom: Int, val glows: List<Pair<Int, Float>>, val primary: Int, val secondary: Int, val tertiary: Int, val onSurface: Int, val onSurfaceVariant: Int, val panel: Int, val onTime: Int, val slight: Int, val late: Int)`
    - `glows` lleva 4 pares (color, opacidad máxima), en el orden de las cuatro luces actuales del fondo.
  - `data class Palette(val dark: PaletteColors, val light: PaletteColors)`
  - `fun paletteFor(id: PaletteId, customSeed: Int): Palette`
  - `fun derivePalette(seed: Int): Palette`
  - `data class GlassTokens(val fill: Int, val blur: Dp, val borderAlpha: Float, val highlight: Boolean)`
  - `fun glassTokens(style: GlassStyle, colors: PaletteColors, dark: Boolean): GlassTokens`
  - `fun backdrops(colors: PaletteColors): List<Int>`: `bgTop`, `bgBottom` y cada luz a su opacidad máxima sobre `bgBottom`.

**Valores:**
- **Noche oscura** = los colores actuales de `Aurora` y `Punctuality`, para que quien no toque nada vea la app igual que en la v0.2.1 en modo oscuro.
- **Océano, Bosque y Atardecer** (azules y turquesas, verdes y tierra, naranja, rosa y morado): los valores exactos los elige quien implemente, siempre que pasen las pruebas.
- **Personalizada**:
  - `primary` = la semilla, con la luminosidad ajustada hasta cumplir 4,5:1 sobre los fondos.
  - `secondary` y `tertiary` = tono +40° y −40°.
  - Fondos con el tono de la semilla y luminosidad baja (oscuro) o alta (claro).
- **Valores por estilo:**

| Estilo | Relleno | Desenfoque | Borde | Reflejo |
|---|---|---|---|---|
| SOLID | `panel` opaco | 0.dp | 0,15 | no |
| TINTED | `panel` con alfa 0,55 | 0.dp | 0,35 | no |
| FROSTED | blanco con alfa 0,12 en oscuro, `panel` con alfa 0,45 en claro | 28.dp | 0,5 | no |
| CRYSTAL | como FROSTED | 36.dp | 0,8 | sí |
| CLEAR | `panel` con alfa 0,06 | 0.dp | 0,35 | no |

- [ ] **Paso 1: escribir las pruebas que fallan**

```kotlin
class ColorMathTest {
    @Test fun blackOnWhiteIs21() = assertEquals(21.0, ColorMath.contrast(0xFF000000.toInt(), 0xFFFFFFFF.toInt()), 0.01)
    @Test fun sameColorIs1() = assertEquals(1.0, ColorMath.contrast(0xFF336699.toInt(), 0xFF336699.toInt()), 0.001)
    @Test fun halfWhiteOverBlackIsMidGrey() = assertEquals(0xFF808080.toInt(), ColorMath.over(0x80FFFFFF.toInt(), 0xFF000000.toInt()))
}

class PaletteContrastTest {
    private val seeds = listOf(0xFF8B5CF6, 0xFFFFFF00, 0xFF050505, 0xFF808080, 0xFFFFFFFF, 0xFF00AA55).map { it.toInt() }
    private fun all() = PaletteId.entries.flatMap { id ->
        (if (id == PaletteId.CUSTOM) seeds else listOf(0)).flatMap { s ->
            paletteFor(id, s).let { listOf(Triple("$id/$s/oscuro", it.dark, true), Triple("$id/$s/claro", it.light, false)) }
        }
    }

    @Test fun textIsReadableOnEveryStyleAndBackdrop() {
        for ((name, c, dark) in all()) for (style in GlassStyle.entries) for (b in backdrops(c)) {
            val bg = ColorMath.over(glassTokens(style, c, dark).fill, b)
            for (fg in listOf(c.onSurface, c.onSurfaceVariant, c.primary, c.onTime, c.slight, c.late))
                assertTrue("$name $style", ColorMath.contrast(fg, bg) >= 4.5)
        }
    }

    @Test fun punctualityColoursAreDistinct() {
        for ((name, c, _) in all()) {
            val h = listOf(c.onTime, c.slight, c.late).map(ColorMath::hue)
            for (i in h.indices) for (j in i + 1 until h.size) {
                val d = abs(h[i] - h[j]).let { minOf(it, 360 - it) }
                assertTrue("$name", d >= 30f)
            }
        }
    }

    @Test fun nightDarkKeepsTodaysColours() {
        val n = paletteFor(PaletteId.NIGHT, 0).dark
        assertEquals(0xFFFF3D9A.toInt(), n.primary)
        assertEquals(0xFF22D3EE.toInt(), n.secondary)
        assertEquals(0xFF0B0620.toInt(), n.bgBottom)
    }
}
```

- [ ] **Paso 2: comprobar que fallan**

Ejecutar: `cd android && ./gradlew :app:testDebugUnitTest --tests '*ColorMathTest' --tests '*PaletteContrastTest'`
Esperado: no compila.

- [ ] **Paso 3: implementar** `ColorMath`, `paletteFor`, `derivePalette`, `glassTokens` y `backdrops`, con los valores de arriba.

  Si con los colores actuales «Noche oscura» no llega a 4,5:1 en algún estilo (por ejemplo, el rosa sobre el cristal en CLEAR), se corrige ese estilo (su relleno), no los colores actuales de Noche.

- [ ] **Paso 4: comprobar que pasan**

Ejecutar el mismo comando. Esperado: todas OK.

- [ ] **Paso 5: commit** («Apariencia: paletas, estilos y contraste»).

### Tarea 3: El tema y el cristal leen la apariencia

**Ficheros:**
- Modificar `ui/theme/Theme.kt`:
  - `EgTransTheme(settings: AppearanceSettings, content: @Composable () -> Unit)`.
  - Construye un `darkColorScheme` o un `lightColorScheme` desde `PaletteColors`, con las mismas superficies transparentes que hoy y `panel` en los `surfaceContainer*`.
  - Publica `LocalPalette`, `LocalGlassTokens` y `LocalIsDark`.
  - `Punctuality` pasa a ser un `object` con propiedades `@Composable @ReadOnlyComposable get()` que leen `LocalPalette`.
  - El objeto `Aurora` desaparece.
- Modificar `ui/theme/Glass.kt`:
  - `glass()`, `glassRow()` y `frostedGlass()` pasan a ser `@Composable fun Modifier.…` y usan `LocalGlassTokens`. Sin desenfoque (`blur == 0.dp`), no aplican Haze.
  - Con `highlight`, añaden un degradado blanco diagonal de alfa 0,18 a 0 en la mitad superior.
  - `AuroraBackground` pinta `bgTop`, `bgBottom` y `glows` de `LocalPalette`.
  - `AuroraAccent` pasa a ser una función `@Composable`.
- Modificar las pantallas para quitar `Aurora.*`:
  - `Aurora.pink` → `MaterialTheme.colorScheme.primary`
  - `Aurora.cyan` → `MaterialTheme.colorScheme.secondary`
  - `Aurora.glass` → `MaterialTheme.colorScheme.surfaceVariant`
  - Ficheros: `MainActivity.kt:109-110`, `ui/lines/LineScreen.kt:117,130`, `ui/lines/LinesScreen.kt:115-116,157,179`.
- Modificar `MainActivity.kt`:
  - Lee `app.settings.appearance` con `collectAsStateWithLifecycle(AppearanceSettings())`.
  - Resuelve si es oscuro: `SYSTEM` → `isSystemInDarkTheme()`.
  - Llama a `EgTransTheme(settings)`.
  - Ajusta las barras del sistema con `enableEdgeToEdge(SystemBarStyle.auto(…))` o `SystemBarStyle.light/dark` según el modo resuelto, en un `LaunchedEffect(isDark)`.

**Interfaces:**
- Consume: tareas 1 y 2.
- Produce:
  - `val LocalPalette: ProvidableCompositionLocal<PaletteColors>`
  - `val LocalGlassTokens: ProvidableCompositionLocal<GlassTokens>`
  - `val LocalIsDark: ProvidableCompositionLocal<Boolean>`
  - `@Composable fun EgTransTheme(settings: AppearanceSettings, content: @Composable () -> Unit)`

- [ ] **Paso 1: compilar con los cambios.** Ejecutar `cd android && ./gradlew :app:assembleDebug :app:lintDebug`. Esperado: compila y no salen avisos de lint nuevos (hoy hay 5).
- [ ] **Paso 2: buscar restos.** Ejecutar `grep -rn "Aurora\." android/app/src/main/java`. Esperado: sin resultados.
- [ ] **Paso 3: pasar las pruebas.** Ejecutar `./gradlew :app:testDebugUnitTest`. Esperado: todas OK.
- [ ] **Paso 4: commit** («Apariencia: el tema y el cristal siguen los ajustes»).

### Tarea 4: Pantalla «Apariencia»

**Ficheros:**
- Crear: `ui/settings/AppearanceScreen.kt`.
- Modificar:
  - `MainActivity.kt`: ruta `"appearance"` en el `NavHost`.
  - `ui/settings/DataScreen.kt`: una `GlassCard` al principio, «Apariencia», con el resumen actual (por ejemplo «Como el sistema · Desenfocado · Noche») que navega a la pantalla.

**Interfaces:**
- Consume: `SettingsStore.appearance` y `setAppearance` (tarea 1), `paletteFor` (tarea 2) y `EgTransTheme` (tarea 3).
- Produce: `@Composable fun AppearanceScreen(repo: Repository, onBack: () -> Unit)`. Si `Repository` no expone `settings`, se usa `SettingsStore` como lo hace `DataScreen`.

**Contenido:**
- Una barra superior «Apariencia» con botón atrás.
- Una **vista previa**: una `GlassCard` de ejemplo con una fila de salida («5 Casa de Campo · 2 min · Puntual») dibujada con los componentes reales.
- Tres grupos:
  - **Modo:** `SingleChoiceSegmentedButtonRow` con los 3 modos.
  - **Estilo:** 5 opciones en fichas seleccionables, cada una con su nombre y una muestra en miniatura del panel.
  - **Paleta:** 5 círculos con los colores de cada paleta y su nombre debajo. Al elegir «Personalizada» aparece un selector con 12 tonos (cada 30°) y un deslizador de luminosidad, que calcula `customSeed` con `ColorMath.hsl`.
- Cada cambio llama a `setAppearance` y se aplica al momento: el tema lee el `Flow`.
- Accesibilidad:
  - Cada opción tiene `Modifier.semantics { selected = … ; role = Role.RadioButton }`.
  - La descripción de contenido de los círculos de paleta es el nombre de la paleta.
  - Las áreas táctiles miden al menos 48.dp.

- [ ] **Paso 1: implementar la pantalla y la navegación.**
- [ ] **Paso 2: compilar.** Ejecutar `./gradlew :app:assembleDebug :app:lintDebug :app:testDebugUnitTest`. Esperado: compila, sin avisos nuevos de lint y con las pruebas en verde.
- [ ] **Paso 3: commit** («Apariencia: pantalla de ajustes con vista previa»).

### Tarea 5: Android 14 como mínimo, versión 0.3.0 y comprobación en un emulador

**Ficheros:**
- Modificar `android/app/build.gradle.kts`: `minSdk = 34`, `versionCode = 4`, `versionName = "0.3.0"`.
- Modificar `core/Cargo.toml` y `core/Cargo.lock`: versión 0.3.0.
- Quitar las comprobaciones de `Build.VERSION.SDK_INT` que siempre se cumplen a partir de la API 34:
  - `ui/stops/StopsScreen.kt:204,206`
  - `data/SecretBox.kt:28,51`
- Añadir la sección v0.3.0 a `CHANGELOG.md`: Apariencia y Android 14 como mínimo, con el aviso de que Android 8 a 13 se queda en la v0.2.1.
- Añadir a `README.md` el requisito de Android 14 o superior.
- Revisar `docs/PUBLICAR.md` (ejemplo de etiqueta `v0.3.0`).

- [ ] **Paso 1: aplicar los cambios y compilar.** Ejecutar `./gradlew :app:assembleDebug :app:lintDebug :app:testDebugUnitTest` y `cd core && cargo test`. Esperado: todo en verde; lint puede avisar de comprobaciones de versión obsoletas: hay que quitarlas.
- [ ] **Paso 2: comprobar en un emulador con API 34**, con capturas a `deviceScaleFactor` 1 para revisión propia. Hay que verificar:
  - las 3 × 5 × 5 combinaciones se aplican sin reiniciar;
  - en modo claro, los iconos de la barra de estado son oscuros;
  - con «Como el sistema», al cambiar el modo oscuro del emulador (`adb shell cmd uimode night yes/no`) la app cambia sola;
  - en el mapa (pestaña En directo) los controles se leen con «Transparente».
- [ ] **Paso 3: commit** («Versión 0.3.0: Apariencia y Android 14 como mínimo»).
