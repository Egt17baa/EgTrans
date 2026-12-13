package es.egtrans.app.ui.common

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OpenLinkTest {
    @Test fun abrirUnEnlaceQueFuncionaDevuelveVerdadero() {
        var opened = false
        assertTrue(openSafely { opened = true })
        assertTrue(opened)
    }

    @Test fun siElSistemaNoDejaAbrirloNoCierraLaApp() {
        assertFalse(openSafely { throw SecurityException("sin permiso") })
    }
}
