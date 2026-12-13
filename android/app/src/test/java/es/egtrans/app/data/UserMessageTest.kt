package es.egtrans.app.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import uniffi.egtrans_core.CoreException

class UserMessageTest {
    @Test fun unaConexionCortadaSeExplicaEnEspanol() {
        for (raw in listOf("timeout: per read", "timeout: global", "io: connection reset by peer")) {
            val m = CoreException.Network(raw).userMessage()
            assertEquals("La conexión se ha cortado o la fuente de datos no responde. Vuelve a intentarlo en un momento.", m)
            assertFalse(m.contains("timeout"))
        }
    }

    @Test fun losDemasErroresDeRedConservanElDetalle() {
        assertEquals(
            "Sin conexión con la fuente de datos. dns failed",
            CoreException.Network("dns failed").userMessage(),
        )
    }
}
