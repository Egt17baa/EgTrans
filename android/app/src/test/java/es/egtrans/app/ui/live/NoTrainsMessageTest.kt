package es.egtrans.app.ui.live

import org.junit.Assert.assertEquals
import org.junit.Test

class NoTrainsMessageTest {
    @Test fun deMadrugadaDiceQueNoHayServicio() {
        assertEquals(
            "Ahora no circula ningún tren" to "De madrugada no hay servicio: vuelve a mirar a partir de las 5.",
            noTrainsMessage(error = false, anyTrain = false, hour = 1),
        )
    }

    @Test fun deDiaSinTrenesNoCulpaALaApp() {
        assertEquals(
            "Ahora no circula ningún tren" to "Renfe no informa ahora de ningún tren en circulación. Desliza hacia abajo para actualizar.",
            noTrainsMessage(error = false, anyTrain = false, hour = 12),
        )
    }

    @Test fun conTrenesQueNoCoincidenConElFiltro() {
        assertEquals("Sin trenes" to "No hay trenes que coincidan.", noTrainsMessage(error = false, anyTrain = true, hour = 12))
    }

    @Test fun siFallaLaDescarga() {
        assertEquals("Sin trenes" to "No se han podido obtener los datos.", noTrainsMessage(error = true, anyTrain = false, hour = 1))
    }
}
