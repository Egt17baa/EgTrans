package es.egtrans.app.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class RecentValueTest {
    private var now = 1_000_000L
    private val recent = RecentValue<List<String>>(ttlMillis = 10 * 60_000L) { now }

    @Test fun vacioAlEmpezar() = assertNull(recent.get())

    @Test fun devuelveLoGuardadoDentroDelPlazo() {
        recent.put(listOf("Sol"))
        now += 9 * 60_000L
        assertEquals(listOf("Sol"), recent.get())
    }

    @Test fun caducaPasadoElPlazo() {
        recent.put(listOf("Sol"))
        now += 10 * 60_000L + 1
        assertNull(recent.get())
    }

    @Test fun relojHaciaAtrasNoLoDaPorBueno() {
        recent.put(listOf("Sol"))
        now -= 60_000L
        assertNull(recent.get())
    }

    @Test fun clearLoBorra() {
        recent.put(listOf("Sol"))
        recent.clear()
        assertNull(recent.get())
    }
}
