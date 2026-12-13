package es.egtrans.app.data

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.egtrans_core.CoreException

class UserMessageTest {
    @Test fun losErroresDeRedInvitanAReintentar() {
        assertEquals(
            "La conexión se ha cortado. Vuelve a intentarlo en un momento.",
            CoreException.Network("la conexión se ha cortado").userMessage(),
        )
    }

    @Test fun cadaTipoMuestraSuTextoPropio() {
        assertEquals("No queda espacio en el móvil.", CoreException.Storage("no queda espacio en el móvil").userMessage())
        assertEquals(
            "Esa parada ya no está en los horarios descargados.",
            CoreException.NotFound("esa parada ya no está en los horarios descargados").userMessage(),
        )
        assertEquals(
            "La EMT no acepta el usuario, la contraseña o las claves de MobilityLabs.",
            CoreException.Auth("la EMT no acepta el usuario, la contraseña o las claves de MobilityLabs").userMessage(),
        )
        assertEquals(
            "Datos no válidos: el fichero de la fuente tiene un formato no válido.",
            CoreException.Data("el fichero de la fuente tiene un formato no válido").userMessage(),
        )
        assertEquals("Descarga cancelada.", CoreException.Cancelled().userMessage())
    }

    @Test fun losErroresAjenosAlNucleoNoMuestranTextoTecnico() {
        assertEquals("Ha fallado la operación. Vuelve a intentarlo.", IllegalStateException("attempt to add with overflow").userMessage())
    }

    @Test fun noSeDuplicaElPunto() {
        assertEquals("Hola.", CoreException.Storage("hola.").userMessage())
    }
}
