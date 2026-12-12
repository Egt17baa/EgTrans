package es.egtrans.app.ui.common

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.egtrans_core.Journey
import uniffi.egtrans_core.Leg
import uniffi.egtrans_core.StopInfo
import uniffi.egtrans_core.StopRef
import uniffi.egtrans_core.StopTime
import uniffi.egtrans_core.TransportMode

class MapPointsTest {
    private fun ref(id: String, lat: Double, lon: Double) = StopRef("crtm-metro", id, "Parada $id", lat, lon)

    private fun ride(color: String, vararg stops: StopRef) = Leg.Ride(
        feedId = "crtm-metro", routeId = "r", line = "1", color = color, textColor = null, mode = TransportMode.METRO,
        headsign = "x", from = stops.first(), to = stops.last(), departure = 0, arrival = 60,
        stops = stops.mapIndexed { i, s -> StopTime(s, i * 60L) }, approximate = false,
    )

    @Test fun elTrayectoDibujaTodasLasParadasEnOrdenYDestacaLasDeSubidaYBajada() {
        val a = ref("a", 40.0, -3.0)
        val b = ref("b", 40.1, -3.1)
        val c = ref("c", 40.2, -3.2)
        val d = ref("d", 40.21, -3.21)
        val j = Journey(
            departure = 0, arrival = 600, transfers = 1u, approximate = false,
            legs = listOf(ride("FF0000", a, b, c), Leg.Walk(c, d, 120u, 50u), ride("00FF00", d, ref("e", 40.3, -3.3))),
            notices = emptyList(),
        )
        val m = journeyMap(j)
        assertEquals(listOf(40.0 to -3.0, 40.1 to -3.1, 40.2 to -3.2, 40.21 to -3.21, 40.3 to -3.3), m.path)
        assertEquals(listOf("a", "c", "d", "e"), m.points.filter { it.emphasized }.map { it.id.substringAfterLast(':') })
        assertEquals("FF0000", m.points.first { it.id.endsWith(":a") }.color)
        assertEquals("00FF00", m.points.first { it.id.endsWith(":e") }.color)
        assertEquals("FF0000", m.color)
    }

    @Test fun lasParadasSinCoordenadasNoSeDibujan() {
        val j = Journey(0, 60, 0u, false, listOf(ride("FF0000", ref("a", Double.NaN, Double.NaN), ref("b", 40.0, -3.0))), emptyList())
        assertEquals(listOf(40.0 to -3.0), journeyMap(j).path)
        val s = listOf(
            StopInfo("f", "1", null, "Uno", 40.0, -3.0, TransportMode.METRO, null, emptyList()),
            StopInfo("f", "2", null, "Dos", null, null, TransportMode.METRO, null, emptyList()),
        )
        val pts = stopsMap(s)
        assertEquals(1, pts.size)
        assertEquals("stop:f:1", pts[0].id)
        assertTrue(pts[0].emphasized)
    }

    @Test fun elIdDelPuntoLlevaLaRedYLaParada() {
        assertEquals("f" to "1:2", stopOfPoint("stop:f:1:2"))
        assertEquals(null, stopOfPoint("vehicle"))
    }

    @Test fun variosPuntosEnElMismoSitioSeCentranConZoomFijo() {
        assertTrue(singleSpot(listOf(40.0 to -3.0, 40.0 to -3.0)))
        assertEquals(false, singleSpot(listOf(40.0 to -3.0, 40.1 to -3.0)))
    }

    @Test fun conLetraGrandeLaBarraEnseñaSoloIconos() {
        assertTrue(showTabLabels(1.0f))
        assertTrue(showTabLabels(1.15f))
        assertEquals(false, showTabLabels(1.3f))
    }
}
