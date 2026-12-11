package es.egtrans.app.ui.theme

import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * Cómo se pinta un panel en cada estilo. `fill` es el color de relleno con su alfa;
 * con `blur` 0 no se desenfoca lo que hay detrás.
 */
data class GlassTokens(val fill: Int, val blur: Dp, val borderAlpha: Float, val highlight: Boolean)

/**
 * Valores de cada estilo. Las opacidades son las mínimas con las que todo el texto
 * cumple 4,5:1 sobre las luces del fondo de todas las paletas (ver PaletteContrastTest).
 */
fun glassTokens(style: GlassStyle, colors: PaletteColors, dark: Boolean): GlassTokens {
    val p = colors.panel
    return when (style) {
        GlassStyle.SOLID -> GlassTokens(ColorMath.withAlpha(p, 1f), 0.dp, 0.15f, false)
        GlassStyle.TINTED -> GlassTokens(ColorMath.withAlpha(p, 0.72f), 0.dp, 0.35f, false)
        GlassStyle.FROSTED -> GlassTokens(ColorMath.withAlpha(p, 0.62f), 28.dp, if (dark) 0.5f else 0.7f, false)
        GlassStyle.CRYSTAL -> GlassTokens(ColorMath.withAlpha(p, 0.62f), 36.dp, 0.8f, true)
        GlassStyle.CLEAR -> GlassTokens(ColorMath.withAlpha(p, 0.40f), 0.dp, 0.35f, false)
    }
}

/** Fondos posibles detrás de un panel: los dos extremos del degradado y cada luz a su máximo. */
fun backdrops(colors: PaletteColors): List<Int> =
    listOf(colors.bgTop, colors.bgBottom) + colors.glows.map { (c, a) -> ColorMath.over(ColorMath.withAlpha(c, a), colors.bgBottom) }

/** Opacidad del reflejo blanco del estilo «Cristal». */
const val HIGHLIGHT_ALPHA = 0.18f

/**
 * Todo lo que puede quedar detrás de un texto: cada panel de cada estilo sobre cada
 * zona del fondo (con el reflejo de «Cristal» si lo lleva) y el fondo sin panel.
 */
fun textBackgrounds(colors: PaletteColors, dark: Boolean): List<Int> {
    val bare = backdrops(colors)
    val panels = GlassStyle.entries.flatMap { style ->
        val t = glassTokens(style, colors, dark)
        bare.map { ColorMath.over(t.fill, it) }.flatMap { under ->
            if (t.highlight) listOf(under, ColorMath.over(ColorMath.withAlpha(0xFFFFFFFF.toInt(), HIGHLIGHT_ALPHA), under)) else listOf(under)
        }
    }
    return panels + bare
}
