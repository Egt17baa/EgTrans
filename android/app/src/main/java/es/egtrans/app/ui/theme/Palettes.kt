package es.egtrans.app.ui.theme

/** Colores de una paleta en un modo (claro u oscuro), como ARGB. */
data class PaletteColors(
    val bgTop: Int,
    val bgBottom: Int,
    /** Las cuatro luces del fondo: color y opacidad en su centro. */
    val glows: List<Pair<Int, Float>>,
    val primary: Int,
    val secondary: Int,
    val tertiary: Int,
    val onSurface: Int,
    val onSurfaceVariant: Int,
    /** Color base de los paneles; cada estilo decide su opacidad. */
    val panel: Int,
    val onTime: Int,
    val slight: Int,
    val late: Int,
)

data class Palette(val dark: PaletteColors, val light: PaletteColors)

/** Intensidad de las luces del fondo en modo oscuro (1 = la aurora original de la v0.2). */
private const val GLOW = 0.45f
private val DARK_GLOW_ALPHA = listOf(0.75f, 0.55f, 0.45f, 0.25f).map { it * GLOW }
private val LIGHT_GLOW_ALPHA = listOf(0.55f, 0.45f, 0.40f, 0.30f)

/** Contraste que se busca al ajustar colores (algo por encima de 4,5 por el redondeo). */
private const val TARGET = 4.6

private fun hsl(h: Float, s: Float, l: Float) = ColorMath.hsl(h, s, l)

/**
 * Aclara (oscuro) u oscurece (claro) `color` sin cambiar su tono hasta que se lea con
 * `TARGET` sobre cualquier cosa que pueda tener detrás (ver [textBackgrounds]).
 */
private fun readable(color: Int, base: PaletteColors, dark: Boolean): Int {
    val (h, s, l0) = ColorMath.toHsl(color).let { Triple(it[0], it[1], it[2]) }
    val surfaces = textBackgrounds(base, dark)
    var l = l0
    repeat(60) {
        val c = hsl(h, s, l)
        if (surfaces.all { ColorMath.contrast(c, it) >= TARGET }) return c
        l = if (dark) minOf(1f, l + 0.02f) else maxOf(0f, l - 0.02f)
    }
    return hsl(h, s, l)
}

/**
 * Paleta a partir de unos tonos: fondo `h`, luces `glowHues`, acentos `ph`, `sh`, `th`.
 * El texto, el acento principal y la puntualidad se ajustan para cumplir el contraste.
 */
private fun build(
    h: Float, glowHues: List<Float>, ph: Float, sh: Float, th: Float, dark: Boolean,
    sat: Float = 0.6f,
    /** Luminosidad del acento principal antes del ajuste; null = la de siempre. */
    primaryL: Float? = null,
): PaletteColors {
    val base = if (dark) {
        PaletteColors(
            bgTop = hsl(h, sat, 0.14f), bgBottom = hsl(h, sat, 0.06f),
            glows = glowHues.zip(DARK_GLOW_ALPHA).map { (g, a) -> hsl(g, 0.85f, 0.6f) to a },
            primary = hsl(ph, 0.9f, primaryL ?: 0.62f), secondary = hsl(sh, 0.8f, 0.6f), tertiary = hsl(th, 0.8f, 0.6f),
            onSurface = 0xFFFFFFFF.toInt(), onSurfaceVariant = hsl(h, minOf(sat, 0.5f), 0.88f),
            panel = hsl(h, sat * 0.8f, 0.13f),
            onTime = 0xFF3DF5A6.toInt(), slight = 0xFFFFC94D.toInt(), late = 0xFFFF5C8A.toInt(),
        )
    } else {
        PaletteColors(
            bgTop = hsl(h, sat, 0.97f), bgBottom = hsl(h, sat * 0.8f, 0.92f),
            glows = glowHues.zip(LIGHT_GLOW_ALPHA).map { (g, a) -> hsl(g, 0.8f, 0.72f) to a },
            primary = hsl(ph, 0.85f, primaryL ?: 0.45f), secondary = hsl(sh, 0.8f, 0.4f), tertiary = hsl(th, 0.8f, 0.4f),
            onSurface = hsl(h, 0.4f, 0.10f), onSurfaceVariant = hsl(h, 0.25f, 0.30f),
            panel = hsl(h, sat * 0.5f, 0.985f),
            onTime = hsl(155f, 0.85f, 0.32f), slight = hsl(38f, 0.95f, 0.38f), late = hsl(345f, 0.85f, 0.45f),
        )
    }
    return readableText(base, dark)
}

/** Ajusta todos los colores que se usan como texto para que se lean sobre lo que tengan detrás. */
private fun readableText(base: PaletteColors, dark: Boolean): PaletteColors = base.copy(
    onSurface = readable(base.onSurface, base, dark),
    onSurfaceVariant = readable(base.onSurfaceVariant, base, dark),
    primary = readable(base.primary, base, dark),
    secondary = readable(base.secondary, base, dark),
    tertiary = readable(base.tertiary, base, dark),
    onTime = readable(base.onTime, base, dark),
    slight = readable(base.slight, base, dark),
    late = readable(base.late, base, dark),
)

/**
 * «Noche» en oscuro: el fondo y las luces de la aurora de siempre (más suaves). Los acentos
 * mantienen su tono y se aclaran lo justo para leerse también sobre el fondo sin panel.
 */
private val NIGHT_DARK = readableText(PaletteColors(
    bgTop = 0xFF1A0B3D.toInt(), bgBottom = 0xFF0B0620.toInt(),
    glows = listOf(0xFF8B5CF6, 0xFFFF3D9A, 0xFF22D3EE, 0xFFB7F34A).map { it.toInt() }.zip(DARK_GLOW_ALPHA),
    primary = 0xFFFF3D9A.toInt(), secondary = 0xFF22D3EE.toInt(), tertiary = 0xFFB7F34A.toInt(),
    onSurface = 0xFFFFFFFF.toInt(), onSurfaceVariant = 0xFFD4CCF0.toInt(),
    panel = 0xFF1C1238.toInt(),
    onTime = 0xFF3DF5A6.toInt(), slight = 0xFFFFC94D.toInt(), late = 0xFFFF5C8A.toInt(),
), dark = true)

private val NIGHT = Palette(NIGHT_DARK, build(265f, listOf(265f, 330f, 190f, 85f), 330f, 190f, 85f, dark = false))
private val OCEAN = listOf(true, false).map { build(205f, listOf(200f, 175f, 230f, 150f), 195f, 170f, 225f, it) }.let { Palette(it[0], it[1]) }
private val FOREST = listOf(true, false).map { build(140f, listOf(130f, 95f, 165f, 60f), 145f, 95f, 45f, it) }.let { Palette(it[0], it[1]) }
private val SUNSET = listOf(true, false).map { build(330f, listOf(20f, 340f, 280f, 45f), 15f, 330f, 280f, it) }.let { Palette(it[0], it[1]) }

/**
 * Paleta personalizada: el fondo y los acentos salen del tono y la saturación del color
 * elegido; su luminosidad (0,35–0,65 en el selector) aclara u oscurece el acento principal.
 */
fun derivePalette(seed: Int): Palette {
    val (h, s, l) = ColorMath.toHsl(seed).let { Triple(it[0], it[1], it[2]) }
    val sat = s.coerceIn(0f, 0.6f)
    val shift = l.coerceIn(0.35f, 0.65f) - 0.35f
    fun one(dark: Boolean) = build(
        h, listOf(h, h + 40f, h - 40f, h + 180f), h, h + 40f, h - 40f, dark, sat,
        primaryL = if (dark) 0.5f + shift else 0.15f + shift,
    )
    return Palette(one(true), one(false))
}

fun paletteFor(id: PaletteId, customSeed: Int): Palette = when (id) {
    PaletteId.NIGHT -> NIGHT
    PaletteId.OCEAN -> OCEAN
    PaletteId.FOREST -> FOREST
    PaletteId.SUNSET -> SUNSET
    PaletteId.CUSTOM -> derivePalette(customSeed)
}
