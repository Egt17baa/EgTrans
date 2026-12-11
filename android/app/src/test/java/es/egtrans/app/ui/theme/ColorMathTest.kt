package es.egtrans.app.ui.theme

import org.junit.Assert.assertEquals
import org.junit.Test

class ColorMathTest {
    @Test fun blackOnWhiteIs21() = assertEquals(21.0, ColorMath.contrast(0xFF000000.toInt(), 0xFFFFFFFF.toInt()), 0.01)

    @Test fun sameColorIs1() = assertEquals(1.0, ColorMath.contrast(0xFF336699.toInt(), 0xFF336699.toInt()), 0.001)

    @Test fun halfWhiteOverBlackIsMidGrey() =
        assertEquals(0xFF808080.toInt(), ColorMath.over(0x80FFFFFF.toInt(), 0xFF000000.toInt()))

    @Test fun hueOfPureColours() {
        assertEquals(0f, ColorMath.hue(0xFFFF0000.toInt()), 0.5f)
        assertEquals(120f, ColorMath.hue(0xFF00FF00.toInt()), 0.5f)
        assertEquals(240f, ColorMath.hue(0xFF0000FF.toInt()), 0.5f)
    }

    @Test fun hslRoundTrip() = assertEquals(0xFFFF0000.toInt(), ColorMath.hsl(0f, 1f, 0.5f))
}
