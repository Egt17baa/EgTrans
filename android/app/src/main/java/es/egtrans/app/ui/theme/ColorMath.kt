package es.egtrans.app.ui.theme

import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt

/** Operaciones de color sobre enteros ARGB, sin Android, para poder probarlas en la JVM. */
object ColorMath {
    private fun ch(c: Int, shift: Int) = (c ushr shift) and 0xFF

    private fun linear(v: Int): Double {
        val s = v / 255.0
        return if (s <= 0.04045) s / 12.92 else ((s + 0.055) / 1.055).pow(2.4)
    }

    /** Luminancia relativa (WCAG 2.x). */
    fun luminance(c: Int): Double = 0.2126 * linear(ch(c, 16)) + 0.7152 * linear(ch(c, 8)) + 0.0722 * linear(ch(c, 0))

    /** Relación de contraste WCAG entre dos colores opacos (1 a 21). */
    fun contrast(a: Int, b: Int): Double {
        val la = luminance(a)
        val lb = luminance(b)
        return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)
    }

    /** Pinta `top` (con su alfa) sobre `bottom`; el resultado es opaco. */
    fun over(top: Int, bottom: Int): Int {
        val a = ch(top, 24) / 255.0
        fun mix(shift: Int) = (ch(top, shift) * a + ch(bottom, shift) * (1 - a)).roundToInt()
        return (0xFF shl 24) or (mix(16) shl 16) or (mix(8) shl 8) or mix(0)
    }

    fun withAlpha(c: Int, alpha: Float): Int = ((alpha.coerceIn(0f, 1f) * 255).roundToInt() shl 24) or (c and 0xFFFFFF)

    /** Tono en grados (0–360). */
    fun hue(c: Int): Float = toHsl(c)[0]

    /** [tono 0–360, saturación 0–1, luminosidad 0–1]. */
    fun toHsl(c: Int): FloatArray {
        val r = ch(c, 16) / 255f
        val g = ch(c, 8) / 255f
        val b = ch(c, 0) / 255f
        val mx = max(r, max(g, b))
        val mn = min(r, min(g, b))
        val l = (mx + mn) / 2
        if (mx == mn) return floatArrayOf(0f, 0f, l)
        val d = mx - mn
        val s = if (l <= 0.5f) d / (mx + mn) else d / (2 - mx - mn)
        val h = when (mx) {
            r -> ((g - b) / d).let { if (it < 0) it + 6 else it }
            g -> (b - r) / d + 2
            else -> (r - g) / d + 4
        } * 60f
        return floatArrayOf(h % 360f, s, l)
    }

    /**
     * Color de una insignia de línea que se lea sobre el fondo: los grises (p. ej.
     * la línea 6 de Metro de Madrid) se aclaran con tema oscuro y se oscurecen con
     * tema claro; los colores con tono se dejan como los publica el operador.
     */
    fun readableBadge(c: Int, dark: Boolean = true): Int {
        val (h, s, l) = toHsl(c).let { Triple(it[0], it[1], it[2]) }
        return when {
            s >= 0.12f -> c
            dark && l < 0.78f -> hsl(h, s, 0.78f)
            !dark && l > 0.42f -> hsl(h, s, 0.42f)
            else -> c
        }
    }

    /**
     * Color de una línea o parada dibujada sobre el mapa claro: los colores claros
     * (blanco de AVANT, gris de la L6, amarillo) se oscurecen, con el mismo tono,
     * hasta tener un contraste de 3:1 con el fondo del mapa.
     */
    fun onMap(c: Int): Int {
        val map = 0xFFF2EFE9.toInt()
        if (contrast(c, map) >= 3.0) return c
        val (h, s, l0) = toHsl(c).let { Triple(it[0], it[1], it[2]) }
        var l = l0
        var out = c
        while (contrast(out, map) < 3.0 && l > 0f) {
            l = (l - 0.02f).coerceAtLeast(0f)
            out = hsl(h, s, l)
        }
        return out
    }

    /** Color del texto sobre `bg`. */
    fun onColor(bg: Int): Int {
        val white = 0xFFFFFFFF.toInt()
        val black = 0xFF000000.toInt()
        return if (contrast(white, bg) >= contrast(black, bg)) white else black
    }

    fun hsl(h: Float, s: Float, l: Float): Int {
        val hh = ((h % 360f) + 360f) % 360f
        val ss = s.coerceIn(0f, 1f)
        val ll = l.coerceIn(0f, 1f)
        val c = (1 - abs(2 * ll - 1)) * ss
        val x = c * (1 - abs((hh / 60f) % 2 - 1))
        val m = ll - c / 2
        val (r, g, b) = when {
            hh < 60 -> Triple(c, x, 0f)
            hh < 120 -> Triple(x, c, 0f)
            hh < 180 -> Triple(0f, c, x)
            hh < 240 -> Triple(0f, x, c)
            hh < 300 -> Triple(x, 0f, c)
            else -> Triple(c, 0f, x)
        }
        fun v(f: Float) = ((f + m) * 255).roundToInt().coerceIn(0, 255)
        return (0xFF shl 24) or (v(r) shl 16) or (v(g) shl 8) or v(b)
    }
}
