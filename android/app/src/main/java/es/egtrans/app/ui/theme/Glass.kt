package es.egtrans.app.ui.theme

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.unit.dp
import dev.chrisbanes.haze.HazeInput
import dev.chrisbanes.haze.HazeState
import dev.chrisbanes.haze.blur.HazeBlurStyle
import dev.chrisbanes.haze.blur.HazeColorEffect
import dev.chrisbanes.haze.blur.hazeBlur

/** Estado del desenfoque: la aurora del fondo es la fuente que se ve a través del cristal. */
val LocalHazeState = staticCompositionLocalOf<HazeState?> { null }

private val GlassBorder = Brush.linearGradient(listOf(Color(0x80FFFFFF), Color(0x14FFFFFF), Color(0x40FFFFFF)))

private val GlassBlurStyle = HazeBlurStyle {
    blurRadius(28.dp)
    noiseFactor(0.06f)
    colorEffects(listOf(HazeColorEffect.tint(Aurora.glass)))
    // Android 8–11 no puede desenfocar lo que hay detrás: se usa un cristal tintado.
    fallbackColorEffect(HazeColorEffect.tint(Aurora.glassFallback))
}

/** Borde de luz del cristal y relleno translúcido, sin desenfoque (barato para listas largas). */
fun Modifier.glass(shape: Shape = RoundedCornerShape(22.dp)): Modifier =
    clip(shape).background(Aurora.glass, shape).border(1.dp, GlassBorder, shape)

/** Fila de lista con aspecto de cristal. */
fun Modifier.glassRow(): Modifier = padding(horizontal = 12.dp, vertical = 4.dp).glass(RoundedCornerShape(20.dp))

/** Cristal esmerilado de verdad: desenfoca la aurora que hay detrás (Android 12+). */
fun Modifier.frostedGlass(state: HazeState?, shape: Shape = RoundedCornerShape(24.dp)): Modifier {
    val clipped = clip(shape)
    val filled = if (state != null) clipped.hazeBlur(HazeInput.Sources(state), style = GlassBlurStyle) else clipped.background(Aurora.glassFallback)
    return filled.border(1.dp, GlassBorder, shape)
}

@Composable
fun GlassCard(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(modifier.fillMaxWidth().frostedGlass(LocalHazeState.current), content = content)
}

@Composable
fun GlassBox(modifier: Modifier = Modifier, shape: Shape = RoundedCornerShape(32.dp), content: @Composable BoxScope.() -> Unit) {
    Box(modifier.frostedGlass(LocalHazeState.current, shape), content = content)
}

/** Fondo de la app: noche violeta con manchas de luz neón. */
@Composable
fun AuroraBackground(modifier: Modifier = Modifier) {
    Canvas(modifier) {
        drawRect(Brush.verticalGradient(listOf(Aurora.nightTop, Aurora.night)))
        glow(Aurora.violet, Offset(size.width * 0.1f, size.height * 0.12f), size.width * 0.9f, 0.75f)
        glow(Aurora.pink, Offset(size.width * 0.95f, size.height * 0.35f), size.width * 0.8f, 0.55f)
        glow(Aurora.cyan, Offset(size.width * 0.05f, size.height * 0.7f), size.width * 0.85f, 0.45f)
        glow(Aurora.lime, Offset(size.width * 0.85f, size.height * 0.95f), size.width * 0.55f, 0.25f)
    }
}

private fun DrawScope.glow(color: Color, center: Offset, radius: Float, alpha: Float) {
    drawCircle(
        Brush.radialGradient(listOf(color.copy(alpha = alpha), color.copy(alpha = 0f)), center = center, radius = radius),
        radius = radius,
        center = center,
    )
}

/** Degradado de marca para acentos (títulos, indicadores). */
val AuroraAccent = Brush.horizontalGradient(listOf(Aurora.pink, Aurora.violet, Aurora.cyan))
