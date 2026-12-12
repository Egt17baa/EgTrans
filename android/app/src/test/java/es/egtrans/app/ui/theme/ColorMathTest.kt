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

    @Test fun elGrisDeLaLinea6SeAclaraParaVerseSobreElFondoOscuro() {
        val fondo = 0xFF10142A.toInt()
        val l6 = ColorMath.readableBadge(0xFF98989B.toInt())
        org.junit.Assert.assertTrue(ColorMath.contrast(l6, fondo) >= 7.0)
        org.junit.Assert.assertTrue(ColorMath.toHsl(l6)[1] < 0.1f) // sigue siendo gris
        org.junit.Assert.assertTrue(ColorMath.contrast(l6, ColorMath.onColor(l6)) >= 4.5)
        // Los colores con tono no se tocan (rojo de la L2, amarillo de la L3).
        assertEquals(0xFFED1C24.toInt(), ColorMath.readableBadge(0xFFED1C24.toInt()))
        assertEquals(0xFFFFD000.toInt(), ColorMath.readableBadge(0xFFFFD000.toInt()))
    }

    @Test fun lasLineasClarasSeOscurecenParaVerseSobreElMapa() {
        val mapa = 0xFFF2EFE9.toInt()
        // Blanco o gris claro (AVANT, la L6) se oscurecen hasta leerse sobre el mapa.
        for (c in listOf(0xFFFFFFFF.toInt(), 0xFFDDDDDD.toInt(), 0xFF98989B.toInt(), 0xFFFFD000.toInt())) {
            org.junit.Assert.assertTrue(ColorMath.contrast(ColorMath.onMap(c), mapa) >= 3.0)
        }
        // El amarillo sigue siendo amarillo (mismo tono).
        val amarillo = ColorMath.onMap(0xFFFFD000.toInt())
        org.junit.Assert.assertEquals(ColorMath.toHsl(0xFFFFD000.toInt())[0], ColorMath.toHsl(amarillo)[0], 2f)
        // Los colores que ya se ven no se tocan.
        assertEquals(0xFFED1C24.toInt(), ColorMath.onMap(0xFFED1C24.toInt()))
    }

    @Test fun conTemaClaroElGrisSeOscureceEnLugarDeAclararse() {
        val fondoClaro = 0xFFF4F4F8.toInt()
        val l6 = ColorMath.readableBadge(0xFF98989B.toInt(), dark = false)
        org.junit.Assert.assertTrue(ColorMath.contrast(l6, fondoClaro) >= 4.5)
        assertEquals(0xFFED1C24.toInt(), ColorMath.readableBadge(0xFFED1C24.toInt(), dark = false))
    }
}
