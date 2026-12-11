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
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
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

/** Estado del desenfoque: el fondo de luces es la fuente que se ve a través del cristal. */
val LocalHazeState = staticCompositionLocalOf<HazeState?> { null }

/** Borde de luz del panel, más o menos visible según el estilo. */
@Composable
private fun borderBrush(t: GlassTokens): Brush {
    val edge = if (LocalIsDark.current) Color.White else Color(LocalPalette.current.onSurface)
    return remember(t, edge) {
        Brush.linearGradient(
            listOf(edge.copy(alpha = 0.5f * t.borderAlpha), edge.copy(alpha = 0.08f * t.borderAlpha), edge.copy(alpha = 0.25f * t.borderAlpha)),
        )
    }
}

/** Reflejo del estilo «Cristal»: una luz diagonal en la mitad superior. */
private val Highlight = Brush.linearGradient(
    0f to Color.White.copy(alpha = 0.18f),
    0.5f to Color.White.copy(alpha = 0f),
    start = Offset.Zero,
    end = Offset(600f, 600f),
)

private fun Modifier.highlight(on: Boolean): Modifier =
    if (!on) this else drawWithContent {
        drawContent()
        drawRect(Highlight)
    }

/** Panel sin desenfoque (barato para listas largas): relleno y borde del estilo activo. */
@Composable
fun Modifier.glass(shape: Shape = RoundedCornerShape(22.dp)): Modifier {
    val t = LocalGlassTokens.current
    return clip(shape).background(Color(t.fill), shape).border(1.dp, borderBrush(t), shape).highlight(t.highlight)
}

/** Fila de lista con el aspecto del estilo activo. */
@Composable
fun Modifier.glassRow(): Modifier = padding(horizontal = 12.dp, vertical = 4.dp).glass(RoundedCornerShape(20.dp))

/** Panel que desenfoca el fondo que hay detrás si el estilo lo pide. */
@Composable
fun Modifier.frostedGlass(state: HazeState?, shape: Shape = RoundedCornerShape(24.dp)): Modifier {
    val t = LocalGlassTokens.current
    if (state == null || t.blur.value <= 0f) return glass(shape)
    val style = remember(t) {
        HazeBlurStyle {
            blurRadius(t.blur)
            noiseFactor(0.06f)
            colorEffects(listOf(HazeColorEffect.tint(Color(t.fill))))
            fallbackColorEffect(HazeColorEffect.tint(Color(t.fill)))
        }
    }
    return clip(shape).hazeBlur(HazeInput.Sources(state), style = style).border(1.dp, borderBrush(t), shape).highlight(t.highlight)
}

@Composable
fun GlassCard(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(modifier.fillMaxWidth().frostedGlass(LocalHazeState.current), content = content)
}

@Composable
fun GlassBox(modifier: Modifier = Modifier, shape: Shape = RoundedCornerShape(32.dp), content: @Composable BoxScope.() -> Unit) {
    Box(modifier.frostedGlass(LocalHazeState.current, shape), content = content)
}

/** Fondo de la app: degradado de la paleta con sus cuatro luces. */
@Composable
fun AuroraBackground(modifier: Modifier = Modifier) {
    val p = LocalPalette.current
    Canvas(modifier) {
        drawRect(Brush.verticalGradient(listOf(Color(p.bgTop), Color(p.bgBottom))))
        val spots = listOf(
            Offset(size.width * 0.1f, size.height * 0.12f) to size.width * 0.9f,
            Offset(size.width * 0.95f, size.height * 0.35f) to size.width * 0.8f,
            Offset(size.width * 0.05f, size.height * 0.7f) to size.width * 0.85f,
            Offset(size.width * 0.85f, size.height * 0.95f) to size.width * 0.55f,
        )
        p.glows.zip(spots).forEach { (g, s) -> glow(Color(g.first), s.first, s.second, g.second) }
    }
}

private fun DrawScope.glow(color: Color, center: Offset, radius: Float, alpha: Float) {
    drawCircle(
        Brush.radialGradient(listOf(color.copy(alpha = alpha), color.copy(alpha = 0f)), center = center, radius = radius),
        radius = radius,
        center = center,
    )
}
