package es.egtrans.app.ui.lines

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.egtrans_core.LineInfo
import uniffi.egtrans_core.LineStopMatch
import uniffi.egtrans_core.TransportMode

class LineFilterTest {
    private fun line(id: String, short: String, long: String) =
        LineInfo("renfe-cercanias", id, "Madrid", short, long, null, null, TransportMode.CERCANIAS, true)

    private val c5 = line("10|C5", "C5", "Móstoles-El Soto ⇄ Humanes")
    private val c3 = line("10|C3", "C3", "El Escorial ⇄ Aranjuez")

    @Test fun sinBusquedaSalenTodas() =
        assertEquals(listOf(c5 to null, c3 to null), filterLines(listOf(c5, c3), " ", emptyList()).map { it.line to it.via })

    @Test fun porNombreIgnorandoPalabrasDeRelleno() =
        assertEquals(listOf(c3), filterLines(listOf(c5, c3), "el de aranj", emptyList()).map { it.line })

    @Test fun porEstacionConSuNombre() {
        val shown = filterLines(listOf(c5, c3), "puente de al", listOf(LineStopMatch("10|C5", "Puente Alcocer")))
        assertEquals(listOf(c5 to "Puente Alcocer"), shown.map { it.line to it.via })
    }

    @Test fun siCoincideElNombreNoSeDicePorQueEstacion() {
        val shown = filterLines(listOf(c5), "c5", listOf(LineStopMatch("10|C5", "C5 algo")))
        assertEquals(listOf(c5 to null), shown.map { it.line to it.via })
    }
}
