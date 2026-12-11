package es.egtrans.app.ui.planner

import es.egtrans.app.data.RecentTrip
import es.egtrans.app.data.RecentTrips
import org.junit.Assert.assertEquals
import org.junit.Test

class RecentTripsTest {
    private fun trip(i: Int) = RecentTrip("Origen $i", listOf("fgv-metrovalencia" to "$i"), "Destino $i", listOf("crtm-metro" to "par_4_$i"))

    @Test fun guardaComoMucho5() {
        var list = emptyList<RecentTrip>()
        for (i in 1..6) list = RecentTrips.add(list, trip(i))
        assertEquals(5, list.size)
        assertEquals(trip(6), list.first())
        assertEquals(trip(2), list.last())
    }

    @Test fun elRepetidoPasaAlPrincipio() {
        var list = emptyList<RecentTrip>()
        for (i in 1..3) list = RecentTrips.add(list, trip(i))
        list = RecentTrips.add(list, trip(1))
        assertEquals(listOf(trip(1), trip(3), trip(2)), list)
    }

    @Test fun nombresRarosSobreviven() {
        val raro = RecentTrip(
            "Sol | Gran Vía; 1,2 \\ fin",
            listOf("renfe-cercanias" to "18000", "crtm-metro" to "par;4|1"),
            "Línea\nnueva",
            listOf("crtm-metro" to "a,b"),
        )
        val list = listOf(raro, trip(1))
        assertEquals(list, RecentTrips.decode(RecentTrips.encode(list)))
    }

    @Test fun textoDanadoNoRompe() {
        assertEquals(emptyList<RecentTrip>(), RecentTrips.decode("basura|sin|formato"))
        assertEquals(emptyList<RecentTrip>(), RecentTrips.decode(""))
    }
}
