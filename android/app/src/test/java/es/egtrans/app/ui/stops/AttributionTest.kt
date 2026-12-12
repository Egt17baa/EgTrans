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
}
