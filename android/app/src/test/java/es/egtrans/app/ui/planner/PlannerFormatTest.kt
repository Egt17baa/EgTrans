package es.egtrans.app.ui.planner

import org.junit.Assert.assertEquals
import org.junit.Test

class PlannerFormatTest {
    @Test fun duracion() {
        assertEquals("14 min", PlannerFormat.durationText(840))
        assertEquals("1 h 05 min", PlannerFormat.durationText(3900))
        assertEquals("2 h", PlannerFormat.durationText(7200))
    }

    @Test fun transbordos() {
        assertEquals("Directo", PlannerFormat.transfersText(0))
        assertEquals("1 transbordo", PlannerFormat.transfersText(1))
        assertEquals("2 transbordos", PlannerFormat.transfersText(2))
    }

    @Test fun andando() {
        assertEquals("Andando 4 min · 250 m", PlannerFormat.walkText(240, 250))
        // Mismo nombre a los dos lados: es un cambio de andén.
        assertEquals("Transbordo en Casa de Campo · 3 min", PlannerFormat.walkStepText("Casa de Campo", "Casa de Campo", 180, 3))
        assertEquals("Andando 5 min · 150 m", PlannerFormat.walkStepText("Atocha", "Atocha Renfe", 300, 150))
    }

    @Test fun descripcionParaTalkBack() {
        // 11/12/2026 22:38 y 22:52 en Madrid.
        val dep = 1797025080L
        assertEquals(
            "Sale 22:38, llega 22:52, 14 minutos, directo, línea 7",
            PlannerFormat.journeyDescription(dep, dep + 840, 0, listOf("7"), approximate = false),
        )
        assertEquals(
            "Sale 22:38, llega 23:43, 1 hora y 5 minutos, 1 transbordo, líneas C2 y 1, hora aproximada",
            PlannerFormat.journeyDescription(dep, dep + 3900, 1, listOf("C2", "1"), approximate = true),
        )
    }

    @Test fun lugaresOrdenadosPorCercania() {
        // Colón de Madrid y de Valencia; el origen está en Valencia.
        val places = listOf("Madrid" to (40.4254 to -3.6910), "Valencia" to (39.4701 to -0.3709))
        val sorted = PlannerFormat.sortedByDistance(places, 39.428, -0.417) { it.second }
        assertEquals(listOf("Valencia", "Madrid"), sorted.map { it.first })
    }

    @Test fun etiquetasDeLasRedes() {
        assertEquals("Todo", PlannerFormat.networkLabel(uniffi.egtrans_core.PlanNetwork.ALL))
        assertEquals("Cercanías", PlannerFormat.networkLabel(uniffi.egtrans_core.PlanNetwork.CERCANIAS))
        assertEquals("Metro", PlannerFormat.networkLabel(uniffi.egtrans_core.PlanNetwork.METRO))
        assertEquals(
            "Cualquier metro: Madrid, Valencia, Bilbao, Málaga, Sevilla, Granada y FGC.",
            PlannerFormat.networkHint(uniffi.egtrans_core.PlanNetwork.METRO),
        )
        assertEquals("Cualquier núcleo de Cercanías.", PlannerFormat.networkHint(uniffi.egtrans_core.PlanNetwork.CERCANIAS))
        assertEquals("Cercanías y metros, combinados.", PlannerFormat.networkHint(uniffi.egtrans_core.PlanNetwork.ALL))
    }

    @Test fun alCambiarDeRedSeRecalculaTambienSiSeEstaCalculando() {
        org.junit.Assert.assertTrue(replanOnNetworkChange(PlannerUiState(loading = true)))
        org.junit.Assert.assertTrue(replanOnNetworkChange(PlannerUiState(error = "x")))
        org.junit.Assert.assertFalse(replanOnNetworkChange(PlannerUiState()))
    }
}
