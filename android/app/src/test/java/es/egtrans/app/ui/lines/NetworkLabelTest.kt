package es.egtrans.app.ui.lines

import org.junit.Assert.assertEquals
import org.junit.Test

class NetworkLabelTest {
    @Test fun losAutobusesDeMadridDicenQueSonDeMadrid() {
        assertEquals("Interurbanos de Madrid", networkLabel("crtm-interurbanos", ""))
        assertEquals("Urbanos de la Comunidad de Madrid", networkLabel("crtm-urbanos", ""))
        assertEquals("EMT Madrid", networkLabel("emt-madrid", ""))
    }

    @Test fun losAutobusesDeValenciaTienenNombre() {
        assertEquals("EMT València", networkLabel("emt-valencia", ""))
        assertEquals("Interurbanos de la Comunitat Valenciana", networkLabel("gva-autobuses", ""))
    }
}
