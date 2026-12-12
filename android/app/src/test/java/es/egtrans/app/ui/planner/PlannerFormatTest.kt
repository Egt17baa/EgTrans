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
        assertEquals("Autobuses", PlannerFormat.networkLabel(uniffi.egtrans_core.PlanNetwork.BUS))
        assertEquals(
            "Autobuses de Madrid y de la Comunitat Valenciana.",
            PlannerFormat.networkHint(uniffi.egtrans_core.PlanNetwork.BUS),
        )
        // El orden del selector: Todo, Cercanías, Metro y Autobuses.
        assertEquals(
            listOf("Todo", "Cercanías", "Metro", "Autobuses"),
            uniffi.egtrans_core.PlanNetwork.entries.map { PlannerFormat.networkLabel(it) },
        )
    }

    @Test fun sinParadasCercaDiceDeQueRed() {
        assertEquals("No hay paradas de autobús cerca.", PlannerFormat.nothingNearby(uniffi.egtrans_core.PlanNetwork.BUS))
        assertEquals("No hay estaciones de metro cerca.", PlannerFormat.nothingNearby(uniffi.egtrans_core.PlanNetwork.METRO))
    }

    private fun hit(name: String, vararg feeds: String) = uniffi.egtrans_core.PlaceHit(
        name, uniffi.egtrans_core.PlaceRef(feeds.map { uniffi.egtrans_core.PlaceStop(it, "s") }), emptyList(), 40.0, -3.0,
    )

    @Test fun lasSugerenciasDicenDeQueRedSon() {
        assertEquals("Metro de Madrid · Cercanías", PlannerFormat.networksText(hit("Sol", "crtm-metro", "renfe-cercanias", "crtm-metro")))
        assertEquals("Metro Bilbao", PlannerFormat.networksText(hit("Abando", "metro-bilbao")))
    }

    @Test fun sinElegirSugerenciaSeUsaLaQueCoincide() {
        val hits = listOf(hit("Nuevos Ministerios Renfe", "renfe-cercanias"), hit("Nuevos Ministerios", "crtm-metro"))
        assertEquals("Nuevos Ministerios", PlannerFormat.bestHit("nuevos  ministerios ", hits)?.name)
        assertEquals("Pacífico", PlannerFormat.bestHit("Pacifico", listOf(hit("Pacífico", "crtm-metro")))?.name)
        assertEquals("Nuevos Ministerios Renfe", PlannerFormat.bestHit("Nuevos Min", hits)?.name)
        assertEquals(null, PlannerFormat.bestHit("x", emptyList()))
    }

    @Test fun unaErrataNoEligeOtraEstacionSinAvisar() {
        val hits = listOf(hit("Atocha", "crtm-metro"), hit("Atocha Renfe", "renfe-cercanias"))
        assertEquals(null, PlannerFormat.bestHit("Atocha xyz", hits))
        // Con una única sugerencia, se usa aunque no empiece igual.
        assertEquals("Atocha", PlannerFormat.bestHit("atoch", listOf(hit("Atocha", "crtm-metro")))?.name)
        assertEquals("Atocha", PlannerFormat.bestHit("Ato", hits)?.name)
    }

    @Test fun cambiarDeRedDejaElPlanificadorLimpio() {
        val sucio = PlannerUiState(
            originText = "Oporto", destText = "Sol", journeys = emptyList(), error = "x",
            notices = listOf("n"), editing = Field.ORIGIN, network = uniffi.egtrans_core.PlanNetwork.METRO,
        )
        val limpio = sucio.withNetwork(uniffi.egtrans_core.PlanNetwork.CERCANIAS)
        assertEquals(PlannerUiState(network = uniffi.egtrans_core.PlanNetwork.CERCANIAS, hasNetworks = sucio.hasNetworks), limpio)
    }

    @Test fun calcularSeActivaConTextoEscrito() {
        org.junit.Assert.assertTrue(PlannerUiState(originText = "Oporto", destText = "Sol").canCalculate)
        org.junit.Assert.assertFalse(PlannerUiState(originText = "Oporto", destText = " ").canCalculate)
    }

    @Test fun elTiempoRealSalePorLasParadasDelCrtm() {
        val p = uniffi.egtrans_core.PlaceRef(
            listOf(
                uniffi.egtrans_core.PlaceStop("crtm-metro", "par_4_273"),
                uniffi.egtrans_core.PlaceStop("renfe-cercanias", "37001"),
                uniffi.egtrans_core.PlaceStop("crtm-metro-ligero", "x"),
            ),
        )
        assertEquals(listOf("crtm-metro" to "par_4_273", "crtm-metro-ligero" to "x"), PlannerFormat.realtimeStops(p))
    }

    @Test fun elCampoCompletaElNombreQueSeEstaEscribiendo() {
        assertEquals("isterios", PlannerFormat.completion("nuevos min", "Nuevos Ministerios"))
        assertEquals("ífico", PlannerFormat.completion("Pac", "Pacífico"))
        assertEquals("ico", PlannerFormat.completion("Pacif", "Pacífico"))
        assertEquals(null, PlannerFormat.completion("Sol", "Puerta del Sol"))
        assertEquals(null, PlannerFormat.completion("Sol", "Sol"))
        assertEquals(null, PlannerFormat.completion("", "Sol"))
    }

    @Test fun laPrediccionEsLaPrimeraQueEmpiezaIgual() {
        val hits = listOf(hit("Puerta del Sol", "crtm-metro"), hit("Sol", "crtm-metro", "renfe-cercanias"), hit("Sol de Mayo", "crtm-metro"))
        assertEquals("Sol", PlannerFormat.prediction("so", hits)?.name)
        assertEquals(null, PlannerFormat.prediction("x", hits))
        assertEquals("Metro de Madrid · Cercanías", PlannerFormat.networksText(hits[1].place))
    }

    @Test fun conSoloAutobusesSeEligeAutobuses() {
        val trains = setOf("renfe-cercanias", "crtm-metro")
        val buses = setOf("emt-madrid", "emt-valencia")
        val n = { installed: Set<String> -> PlannerFormat.defaultNetwork(installed, trains, buses) }
        assertEquals(uniffi.egtrans_core.PlanNetwork.BUS, n(setOf("emt-valencia")))
        assertEquals(uniffi.egtrans_core.PlanNetwork.ALL, n(setOf("emt-valencia", "crtm-metro")))
        assertEquals(uniffi.egtrans_core.PlanNetwork.ALL, n(emptySet()))
    }
}
