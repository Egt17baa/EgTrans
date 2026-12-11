package es.egtrans.app.ui.theme

/** Claro u oscuro. */
enum class ThemeMode(val label: String) {
    DARK("Oscuro"),
    LIGHT("Claro"),
    SYSTEM("Como el sistema"),
}

/** Material de los paneles (tarjetas, barra de pestañas, filas). */
enum class GlassStyle(val label: String) {
    SOLID("Sólido"),
    TINTED("Vidrio"),
    FROSTED("Desenfocado"),
    CRYSTAL("Cristal"),
    CLEAR("Transparente"),
}

/** Juego de colores del fondo y los acentos. */
enum class PaletteId(val label: String) {
    NIGHT("Noche"),
    OCEAN("Océano"),
    FOREST("Bosque"),
    SUNSET("Atardecer"),
    CUSTOM("Personalizada"),
}

/** Lo que el usuario ha elegido en Ajustes → Apariencia. */
data class AppearanceSettings(
    val mode: ThemeMode = ThemeMode.SYSTEM,
    val style: GlassStyle = GlassStyle.FROSTED,
    val palette: PaletteId = PaletteId.NIGHT,
    /** Color principal de la paleta personalizada (ARGB, siempre opaco). */
    val customSeed: Int = DEFAULT_SEED,
) {
    companion object {
        const val DEFAULT_SEED: Int = 0xFF8B5CF6.toInt()

        /**
         * Lee los valores guardados. Cada uno que falte, esté dañado o venga de una
         * versión futura con un valor desconocido se sustituye por su valor por defecto.
         */
        fun fromStored(mode: String?, style: String?, palette: String?, seed: String?): AppearanceSettings {
            val d = AppearanceSettings()
            return AppearanceSettings(
                mode = ThemeMode.entries.firstOrNull { it.name == mode } ?: d.mode,
                style = GlassStyle.entries.firstOrNull { it.name == style } ?: d.style,
                palette = PaletteId.entries.firstOrNull { it.name == palette } ?: d.palette,
                customSeed = seed?.toIntOrNull()?.let(::opaque) ?: d.customSeed,
            )
        }

        fun opaque(color: Int): Int = color or 0xFF000000.toInt()
    }
}
