package es.egtrans.app.ui.theme

import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PaletteContrastTest {
    private val seeds = listOf(0xFF8B5CF6, 0xFFFFFF00, 0xFF050505, 0xFF808080, 0xFFFFFFFF, 0xFF00AA55).map { it.toInt() }

    private fun all() = PaletteId.entries.flatMap { id ->
        (if (id == PaletteId.CUSTOM) seeds else listOf(0)).flatMap { s ->
            paletteFor(id, s).let { listOf(Triple("$id/${Integer.toHexString(s)}/oscuro", it.dark, true), Triple("$id/${Integer.toHexString(s)}/claro", it.light, false)) }
        }
    }

    /** Lo que puede haber detrás de un texto: cada panel sobre cada fondo, con y sin reflejo, y el fondo solo. */
    private fun behindText(c: PaletteColors, dark: Boolean): List<Int> {
        val panels = GlassStyle.entries.flatMap { style ->
            val t = glassTokens(style, c, dark)
            backdrops(c).map { ColorMath.over(t.fill, it) }.flatMap { under ->
                if (t.highlight) listOf(under, ColorMath.over(ColorMath.withAlpha(0xFFFFFFFF.toInt(), 0.18f), under)) else listOf(under)
            }
        }
        return panels + backdrops(c)
    }

    @Test fun everyTextColourIsReadableOnPanelsHighlightsAndBareBackground() {
        val fails = mutableListOf<String>()
        for ((name, c, dark) in all()) for (bg in behindText(c, dark)) {
            listOf("onSurface" to c.onSurface, "onSurfaceVariant" to c.onSurfaceVariant, "primary" to c.primary,
                "secondary" to c.secondary, "tertiary" to c.tertiary,
                "onTime" to c.onTime, "slight" to c.slight, "late" to c.late).forEach { (k, fg) ->
                val r = ColorMath.contrast(fg, bg)
                if (r < 4.5) fails += "$name $k sobre ${Integer.toHexString(bg)}: ${"%.2f".format(r)}"
            }
        }
        assertTrue("${fails.size} fallos\n" + fails.take(20).joinToString("\n"), fails.isEmpty())
    }

    @Test fun textOnAccentsIsReadable() {
        for ((name, c, _) in all()) for ((k, accent) in listOf("primary" to c.primary, "secondary" to c.secondary, "tertiary" to c.tertiary)) {
            val on = ColorMath.onColor(accent)
            val r = ColorMath.contrast(on, accent)
            assertTrue("$name: texto sobre $k ${"%.2f".format(r)}", r >= 4.5)
        }
    }

    @Test fun customLightnessChangesThePalette() {
        for (h in listOf(0f, 60f, 120f, 200f, 280f)) {
            val darkSeed = derivePalette(ColorMath.hsl(h, 0.75f, 0.35f))
            val lightSeed = derivePalette(ColorMath.hsl(h, 0.75f, 0.65f))
            assertTrue("tono $h, modo oscuro", darkSeed.dark.primary != lightSeed.dark.primary)
            assertTrue("tono $h, modo claro", darkSeed.light.primary != lightSeed.light.primary)
        }
    }

    @Test fun punctualityColoursAreDistinct() {
        for ((name, c, _) in all()) {
            val h = listOf(c.onTime, c.slight, c.late).map(ColorMath::hue)
            for (i in h.indices) for (j in i + 1 until h.size) {
                val d = abs(h[i] - h[j]).let { minOf(it, 360 - it) }
                assertTrue("$name: $h", d >= 30f)
            }
        }
    }

    @Test fun nightDarkKeepsTodaysColours() {
        val n = paletteFor(PaletteId.NIGHT, 0).dark
        assertEquals(0xFF0B0620.toInt(), n.bgBottom)
        assertEquals(0xFF1A0B3D.toInt(), n.bgTop)
        // Los acentos conservan su tono aunque se aclaren para leerse sobre el fondo.
        assertEquals(ColorMath.hue(0xFFFF3D9A.toInt()), ColorMath.hue(n.primary), 1f)
        assertEquals(ColorMath.hue(0xFF22D3EE.toInt()), ColorMath.hue(n.secondary), 1f)
    }
}
