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

    @Test fun textIsReadableOnEveryStyleAndBackdrop() {
        val fails = mutableListOf<String>()
        for ((name, c, dark) in all()) for (style in GlassStyle.entries) for (b in backdrops(c)) {
            val bg = ColorMath.over(glassTokens(style, c, dark).fill, b)
            listOf("onSurface" to c.onSurface, "onSurfaceVariant" to c.onSurfaceVariant, "primary" to c.primary,
                "onTime" to c.onTime, "slight" to c.slight, "late" to c.late).forEach { (k, fg) ->
                val r = ColorMath.contrast(fg, bg)
                if (r < 4.5) fails += "$name $style $k sobre ${Integer.toHexString(bg)}: ${"%.2f".format(r)}"
            }
        }
        assertTrue(fails.take(20).joinToString("\n"), fails.isEmpty())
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
        assertEquals(0xFFFF3D9A.toInt(), n.primary)
        assertEquals(0xFF22D3EE.toInt(), n.secondary)
        assertEquals(0xFF0B0620.toInt(), n.bgBottom)
    }
}
