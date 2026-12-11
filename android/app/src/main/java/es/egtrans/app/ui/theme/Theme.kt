package es.egtrans.app.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** Colores de la paleta y el modo activos. */
val LocalPalette = staticCompositionLocalOf { paletteFor(PaletteId.NIGHT, AppearanceSettings.DEFAULT_SEED).dark }

/** Cómo se pintan los paneles con el estilo activo. */
val LocalGlassTokens = staticCompositionLocalOf { glassTokens(GlassStyle.FROSTED, paletteFor(PaletteId.NIGHT, 0).dark, true) }

/** `true` si se está mostrando el modo oscuro. */
val LocalIsDark = staticCompositionLocalOf { true }

private fun c(argb: Int) = Color(argb)

/**
 * Las superficies son transparentes: lo que se ve detrás es el fondo de luces o el
 * panel. Los menús y diálogos usan el color del panel casi opaco para leerse siempre.
 */
private fun colorScheme(p: PaletteColors, dark: Boolean): ColorScheme {
    val panel = c(ColorMath.withAlpha(p.panel, 0.95f))
    val glass = c(ColorMath.withAlpha(p.onSurface, if (dark) 0.12f else 0.06f))
    val base = if (dark) darkColorScheme() else lightColorScheme()
    return base.copy(
        primary = c(p.primary),
        onPrimary = c(ColorMath.onColor(p.primary)),
        primaryContainer = c(ColorMath.withAlpha(p.primary, 0.35f)),
        onPrimaryContainer = c(p.onSurface),
        secondary = c(p.secondary),
        onSecondary = c(ColorMath.onColor(p.secondary)),
        secondaryContainer = c(ColorMath.withAlpha(p.secondary, 0.4f)),
        onSecondaryContainer = c(p.onSurface),
        tertiary = c(p.tertiary),
        onTertiary = c(ColorMath.onColor(p.tertiary)),
        background = Color.Transparent,
        onBackground = c(p.onSurface),
        surface = Color.Transparent,
        onSurface = c(p.onSurface),
        surfaceVariant = glass,
        onSurfaceVariant = c(p.onSurfaceVariant),
        surfaceContainerLowest = panel,
        surfaceContainerLow = panel,
        surfaceContainer = panel,
        surfaceContainerHigh = panel,
        surfaceContainerHighest = glass,
        surfaceTint = Color.Transparent,
        outline = c(ColorMath.withAlpha(p.onSurface, 0.4f)),
        outlineVariant = c(ColorMath.withAlpha(p.onSurface, 0.15f)),
        error = c(p.late),
        onError = c(ColorMath.onColor(p.late)),
    )
}

private val AppShapes = Shapes(
    extraSmall = RoundedCornerShape(10.dp),
    small = RoundedCornerShape(14.dp),
    medium = RoundedCornerShape(20.dp),
    large = RoundedCornerShape(28.dp),
    extraLarge = RoundedCornerShape(36.dp),
)

private val AppType = Typography().let { t ->
    t.copy(
        headlineSmall = t.headlineSmall.copy(fontWeight = FontWeight.Black),
        titleLarge = t.titleLarge.copy(fontWeight = FontWeight.ExtraBold),
        titleMedium = t.titleMedium.copy(fontWeight = FontWeight.Bold),
        titleSmall = t.titleSmall.copy(fontWeight = FontWeight.Bold),
        labelLarge = t.labelLarge.copy(fontWeight = FontWeight.Bold),
    )
}

/** Colores de puntualidad de la paleta activa (legibles sobre sus paneles). */
object Punctuality {
    val onTime: Color @Composable @ReadOnlyComposable get() = c(LocalPalette.current.onTime)
    val slight: Color @Composable @ReadOnlyComposable get() = c(LocalPalette.current.slight)
    val late: Color @Composable @ReadOnlyComposable get() = c(LocalPalette.current.late)
}

/**
 * Tema de la app según la apariencia elegida. `dark` es el modo ya resuelto
 * (con «Como el sistema», lo decide quien llama con `isSystemInDarkTheme()`).
 */
@Composable
fun EgTransTheme(settings: AppearanceSettings, dark: Boolean, content: @Composable () -> Unit) {
    val palette = remember(settings.palette, settings.customSeed) { paletteFor(settings.palette, settings.customSeed) }
    val colors = if (dark) palette.dark else palette.light
    val scheme = remember(colors, dark) { colorScheme(colors, dark) }
    val tokens = remember(settings.style, colors, dark) { glassTokens(settings.style, colors, dark) }
    CompositionLocalProvider(LocalPalette provides colors, LocalGlassTokens provides tokens, LocalIsDark provides dark) {
        MaterialTheme(colorScheme = scheme, shapes = AppShapes, typography = AppType, content = content)
    }
}
