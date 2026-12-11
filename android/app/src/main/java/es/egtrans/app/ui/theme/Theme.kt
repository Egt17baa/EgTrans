package es.egtrans.app.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/**
 * Tema «Aurora»: fondo nocturno con luces neón y paneles de cristal.
 * Siempre oscuro, para que el cristal y los colores vivos luzcan y se lean bien.
 */
object Aurora {
    val night = Color(0xFF0B0620)
    val nightTop = Color(0xFF1A0B3D)
    val violet = Color(0xFF8B5CF6)
    val pink = Color(0xFFFF3D9A)
    val cyan = Color(0xFF22D3EE)
    val lime = Color(0xFFB7F34A)

    /** Relleno del cristal: blanco muy suave sobre el fondo. */
    val glass = Color(0x1FFFFFFF)
    /** Relleno sin desenfoque (Android 8–11): algo más opaco para conservar la lectura. */
    val glassFallback = Color(0x33241450)
    /** Paneles flotantes (menús, diálogos): casi opacos para que el texto se lea siempre. */
    val panel = Color(0xF21C1238)
}

private val AuroraScheme = darkColorScheme(
    primary = Aurora.pink,
    onPrimary = Color.White,
    primaryContainer = Color(0xFF5B1A4A),
    onPrimaryContainer = Color(0xFFFFD6EA),
    secondary = Aurora.cyan,
    onSecondary = Color(0xFF00222A),
    secondaryContainer = Color(0x6622D3EE),
    onSecondaryContainer = Color.White,
    tertiary = Aurora.lime,
    onTertiary = Color(0xFF1A2600),
    background = Color.Transparent,
    onBackground = Color.White,
    // Las superficies son transparentes: lo que se ve detrás es la aurora o el cristal.
    surface = Color.Transparent,
    onSurface = Color.White,
    surfaceVariant = Aurora.glass,
    onSurfaceVariant = Color(0xFFD4CCF0),
    surfaceContainerLowest = Aurora.panel,
    surfaceContainerLow = Aurora.panel,
    surfaceContainer = Aurora.panel,
    surfaceContainerHigh = Aurora.panel,
    surfaceContainerHighest = Aurora.glass,
    surfaceTint = Color.Transparent,
    outline = Color(0x66FFFFFF),
    outlineVariant = Color(0x26FFFFFF),
    error = Color(0xFFFF6B8B),
    onError = Color(0xFF3A0010),
)

private val AuroraShapes = Shapes(
    extraSmall = RoundedCornerShape(10.dp),
    small = RoundedCornerShape(14.dp),
    medium = RoundedCornerShape(20.dp),
    large = RoundedCornerShape(28.dp),
    extraLarge = RoundedCornerShape(36.dp),
)

private val AuroraType = Typography().let { t ->
    t.copy(
        headlineSmall = t.headlineSmall.copy(fontWeight = FontWeight.Black),
        titleLarge = t.titleLarge.copy(fontWeight = FontWeight.ExtraBold),
        titleMedium = t.titleMedium.copy(fontWeight = FontWeight.Bold),
        titleSmall = t.titleSmall.copy(fontWeight = FontWeight.Bold),
        labelLarge = t.labelLarge.copy(fontWeight = FontWeight.Bold),
    )
}

/** Colores de puntualidad: vivos y legibles sobre fondo oscuro. */
object Punctuality {
    val onTime = Color(0xFF3DF5A6)
    val slight = Color(0xFFFFC94D)
    val late = Color(0xFFFF5C8A)
}

@Composable
fun EgTransTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = AuroraScheme, shapes = AuroraShapes, typography = AuroraType, content = content)
}
