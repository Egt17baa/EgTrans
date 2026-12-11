package es.egtrans.app.ui.theme

import org.junit.Assert.assertEquals
import org.junit.Test

class AppearanceSettingsTest {
    @Test fun defaults() =
        assertEquals(AppearanceSettings(ThemeMode.SYSTEM, GlassStyle.FROSTED, PaletteId.NIGHT, 0xFF8B5CF6.toInt()), AppearanceSettings())

    @Test fun nothingStoredGivesDefaults() =
        assertEquals(AppearanceSettings(), AppearanceSettings.fromStored(null, null, null, null))

    @Test fun storedValuesAreRead() =
        assertEquals(
            AppearanceSettings(ThemeMode.LIGHT, GlassStyle.CRYSTAL, PaletteId.CUSTOM, 0xFF00AA55.toInt()),
            AppearanceSettings.fromStored("LIGHT", "CRYSTAL", "CUSTOM", (0xFF00AA55.toInt()).toString()),
        )

    @Test fun unknownOrBrokenValuesFallBackOneByOne() =
        assertEquals(
            AppearanceSettings(ThemeMode.DARK, GlassStyle.FROSTED, PaletteId.NIGHT, 0xFF8B5CF6.toInt()),
            AppearanceSettings.fromStored("DARK", "HOLOGRAM", "", "verde"),
        )

    @Test fun labelsAreTheOnesShownToTheUser() {
        assertEquals(listOf("Oscuro", "Claro", "Como el sistema"), ThemeMode.entries.map { it.label })
        assertEquals(listOf("Sólido", "Vidrio", "Desenfocado", "Cristal", "Transparente"), GlassStyle.entries.map { it.label })
        assertEquals(listOf("Noche", "Océano", "Bosque", "Atardecer", "Personalizada"), PaletteId.entries.map { it.label })
    }
}
