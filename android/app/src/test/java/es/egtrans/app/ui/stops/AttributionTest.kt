package es.egtrans.app.ui.stops

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AttributionTest {
    @Test fun losDatosDelNapEnlazanAlMinisterio() {
        assertEquals("https://www.transportes.gob.es", attributionLink("metro-granada"))
        assertEquals("https://www.transportes.gob.es", attributionLink("ouigo"))
        assertTrue(attributionFor("metro-granada").startsWith("Powered by MITRAMS"))
    }

    @Test fun fgcEnlazaLaLicenciaYDiceQueSeHanModificado() {
        assertEquals("https://creativecommons.org/licenses/by/4.0/deed.es", attributionLink("fgc"))
        assertTrue(attributionFor("fgc").contains("Modificados por EgTrans"))
    }

    @Test fun lasDemasNoLlevanEnlace() {
        assertNull(attributionLink("renfe-cercanias"))
        assertNull(attributionLink("metro-bilbao"))
    }

    @Test fun losAutobusesDeValenciaCitanSuFuenteYNoAlMinisterio() {
        val emt = attributionFor("emt-valencia")
        assertTrue(emt, emt.startsWith("Fuente de los datos: Ajuntament de València – Dades Obertes"))
        val gva = attributionFor("gva-autobuses")
        assertTrue(gva, gva.startsWith("Fuente de los datos: Generalitat Valenciana – Dades Obertes"))
        for (a in listOf(emt, gva)) {
            assertTrue(a, a.contains("CC BY 4.0") && a.contains("modificados por EgTrans"))
            assertTrue(a, "MITRAMS" !in a)
        }
        assertEquals("https://creativecommons.org/licenses/by/4.0/deed.es", attributionLink("emt-valencia"))
        assertEquals("https://creativecommons.org/licenses/by/4.0/deed.es", attributionLink("gva-autobuses"))
    }

    @Test fun laFechaDeLosDatosSeAnade() {
        assertEquals(
            "Fuente X. · Datos obtenidos el 12/12/2026",
            withDate("Fuente X.", java.time.LocalDate.of(2026, 12, 12)),
        )
        assertEquals("Fuente X.", withDate("Fuente X.", null))
    }

    @Test fun ningunaRedDelCatalogoCaeEnLaAtribucionDelMinisterioSinSerDelNap() {
        val nap = setOf("ouigo", "metro-granada")
        val all = listOf(
            "renfe-cercanias", "renfe-ld", "crtm-metro", "crtm-metro-ligero", "emt-madrid", "crtm-interurbanos",
            "crtm-urbanos", "emt-valencia", "gva-autobuses", "fgv-metrovalencia", "metro-bilbao", "metro-malaga",
            "metro-sevilla", "fgc",
        )
        for (id in all - nap) assertTrue(id, "MITRAMS" !in attributionFor(id))
    }
}
