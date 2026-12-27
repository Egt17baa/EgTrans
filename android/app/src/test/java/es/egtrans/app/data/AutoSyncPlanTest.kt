package es.egtrans.app.data

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AutoSyncPlanTest {
    private val today = LocalDate.of(2026, 12, 11)

    private fun feed(id: String, installed: Boolean = false, end: LocalDate? = null, requiresKey: Boolean = false, key: Boolean = false) =
        FeedState(id, installed, end, requiresKey, key)

    private val catalog = listOf(
        feed("renfe-cercanias"), feed("renfe-ld"), feed("crtm-metro"), feed("crtm-metro-ligero"),
        feed("fgv-metrovalencia"), feed("metro-granada", requiresKey = true), feed("ouigo", requiresKey = true),
        feed("metro-malaga"),
        feed("emt-madrid"), feed("crtm-interurbanos"),
    )

    private fun input(
        feeds: List<FeedState> = catalog,
        autoSync: Boolean = true,
        initialDone: Boolean = false,
        deleted: Set<String> = emptySet(),
        unmetered: Boolean = true,
        confirmed: Boolean = false,
    ) = AutoSyncInput(today, autoSync, initialDone, deleted, unmetered, confirmed, feeds)

    @Test fun primeraVezDescargaLasRedesInicialesConWifi() {
        val plan = planAutoSync(input())
        // Con wifi se baja todo lo que no pide clave, empezando por trenes y metros.
        assertEquals(
            listOf("renfe-cercanias", "renfe-ld", "crtm-metro", "crtm-metro-ligero", "fgv-metrovalencia", "metro-malaga", "emt-madrid", "crtm-interurbanos"),
            plan.download,
        )
        assertTrue(plan.markInitialDone)
        assertFalse(plan.askMobileConfirmation)
    }

    @Test fun primeraVezSinWifiPideConfirmacion() {
        val plan = planAutoSync(input(unmetered = false))
        assertTrue(plan.askMobileConfirmation)
        assertTrue(plan.download.isEmpty())
        assertFalse(plan.markInitialDone)
        // Si el usuario ya aceptó los datos móviles, se descarga.
        val ok = planAutoSync(input(unmetered = false, confirmed = true))
        assertFalse(ok.askMobileConfirmation)
        // Con datos móviles solo las iniciales: los autobuses esperan al wifi.
        assertEquals(5, ok.download.size)
    }

    @Test fun primeraVezSoloLasQueFaltan() {
        val feeds = catalog.map { if (it.id == "crtm-metro") it.copy(installed = true, windowEnd = today.plusDays(5)) else it }
        val plan = planAutoSync(input(feeds))
        assertFalse("crtm-metro" in plan.download)
        // Las 4 iniciales que faltan y, con wifi, Metro de Málaga y los autobuses.
        assertEquals(7, plan.download.size)
    }

    @Test fun borradaAManoNoSeVuelveABajar() {
        val plan = planAutoSync(input(deleted = setOf("renfe-ld")))
        assertFalse("renfe-ld" in plan.download)
        assertEquals(7, plan.download.size)
    }

    @Test fun todoLoQueNoPideClaveSeBajaSoloConWifi() {
        // También para quien ya tenía la app (descarga inicial hecha): metros y autobuses.
        val download = planAutoSync(input(initialDone = true)).download
        for (id in listOf("metro-malaga", "emt-madrid", "crtm-interurbanos")) assertTrue(id, id in download)
        assertFalse("metro-malaga" in planAutoSync(input(initialDone = true, deleted = setOf("metro-malaga"))).download)
        assertTrue(planAutoSync(input(initialDone = true, unmetered = false)).download.isEmpty())
    }

    @Test fun actualizaLasQueCaducanManana() {
        val feeds = listOf(
            feed("renfe-cercanias", installed = true, end = today.plusDays(1)),
            feed("crtm-metro", installed = true, end = today.plusDays(3)),
            feed("emt-madrid", installed = true, end = today.plusDays(1)),
            feed("fgv-metrovalencia"),
        )
        val plan = planAutoSync(input(feeds, initialDone = true))
        // Primero las que caducan; después las que faltan.
        assertEquals(listOf("renfe-cercanias", "emt-madrid", "fgv-metrovalencia"), plan.download)
        // Las que acaban pasado mañana esperan (se bajaron ayer).
        val later = feeds.map { if (it.id == "renfe-cercanias") it.copy(windowEnd = today.plusDays(2)) else it }
        assertFalse("renfe-cercanias" in planAutoSync(input(later, initialDone = true)).download)
        assertTrue(plan.expiringNotice.isEmpty())
        assertFalse(plan.markInitialDone)
    }

    @Test fun sinWifiSoloAvisa() {
        val feeds = listOf(
            feed("renfe-cercanias", installed = true, end = today.plusDays(2)),
            feed("crtm-metro", installed = true, end = today.plusDays(1)),
            feed("fgv-metrovalencia", installed = true, end = today),
        )
        val plan = planAutoSync(input(feeds, initialDone = true, unmetered = false))
        assertTrue(plan.download.isEmpty())
        assertEquals(listOf("crtm-metro", "fgv-metrovalencia"), plan.expiringNotice)
        assertFalse(plan.askMobileConfirmation)
    }

    @Test fun desactivadoNoHaceNada() {
        assertEquals(AutoSyncPlan(emptyList(), emptyList(), askMobileConfirmation = false, markInitialDone = false), planAutoSync(input(autoSync = false)))
        val feeds = listOf(feed("crtm-metro", installed = true, end = today))
        assertEquals(AutoSyncPlan(emptyList(), emptyList(), askMobileConfirmation = false, markInitialDone = false), planAutoSync(input(feeds, autoSync = false, initialDone = true, unmetered = false)))
    }

    @Test fun lasQuePidenClaveDelNapNuncaSeDescarganSolas() {
        val withKey = catalog.map { if (it.requiresKey) it.copy(keyAvailable = true) else it }
        for (initialDone in listOf(false, true)) {
            val plan = planAutoSync(input(withKey, initialDone = initialDone))
            assertFalse("ouigo" in plan.download)
            assertFalse("metro-granada" in plan.download)
        }
        // Ni se actualizan solas aunque caduquen y haya clave: se actualizan a mano.
        val installed = listOf(feed("ouigo", installed = true, end = today, requiresKey = true, key = true))
        assertTrue(planAutoSync(input(installed, initialDone = true)).download.isEmpty())
    }

    @Test fun fechaDelNucleo() {
        assertEquals(LocalDate.of(2026, 12, 14), windowEndDate(20261214))
        assertEquals(null, windowEndDate(20261340))
    }

    // Justo antes de cada red se vuelve a comprobar si hace falta (dentro del cerrojo).

    @Test fun borradaDuranteLaDescargaYaNoHaceFalta() {
        val now = input(deleted = setOf("crtm-metro"))
        assertFalse(stillWanted(now, "crtm-metro", explicit = false))
        assertFalse(stillWanted(now, "crtm-metro", explicit = true))
    }

    @Test fun yaDescargadaPorOtroTrabajoNoSeRepite() {
        val fresh = catalog.map { if (it.id == "renfe-cercanias") it.copy(installed = true, windowEnd = today.plusDays(10)) else it }
        assertFalse(stillWanted(input(feeds = fresh), "renfe-cercanias", explicit = false))
        assertFalse(stillWanted(input(feeds = fresh, initialDone = true), "renfe-cercanias", explicit = true))
        assertTrue(stillWanted(input(feeds = fresh), "crtm-metro", explicit = false))
    }

    @Test fun explicitaSiFaltaOCaducaYNoSiSeApagaElInterruptor() {
        val feeds = catalog.map {
            when (it.id) {
                "metro-granada" -> it.copy(keyAvailable = true)
                "fgv-metrovalencia" -> it.copy(installed = true, windowEnd = today.plusDays(1))
                else -> it
            }
        }
        assertTrue(stillWanted(input(feeds = feeds, initialDone = true, unmetered = false), "metro-granada", explicit = true))
        assertTrue(stillWanted(input(feeds = feeds, initialDone = true, unmetered = false), "fgv-metrovalencia", explicit = true))
        assertFalse(stillWanted(input(feeds = feeds, autoSync = false), "metro-granada", explicit = true))
        assertFalse(stillWanted(input(feeds = feeds), "redes-que-no-existen", explicit = true))
    }

    @Test fun laPreguntaDiceQueRedesFaltanConSuTamano() {
        val feeds = catalog.map {
            when (it.id) {
                "renfe-cercanias" -> it.copy(sizeMb = 16)
                else -> it.copy(sizeMb = 2)
            }
        }
        val plan = planAutoSync(input(feeds = feeds, unmetered = false))
        assertTrue(plan.askMobileConfirmation)
        assertEquals(setOf("renfe-cercanias", "renfe-ld", "crtm-metro", "crtm-metro-ligero", "fgv-metrovalencia"), plan.pendingInitial.toSet())
        assertEquals(16 + 4 * 2, sizeMb(feeds, plan.pendingInitial))
    }

    @Test fun laInicialEstaCompletaSoloSiNoFaltaNinguna() {
        assertFalse(initialComplete(input()))
        val all = catalog.map { if (it.id in INITIAL_FEEDS) it.copy(installed = true) else it }
        assertTrue(initialComplete(input(feeds = all)))
        val noMetro = catalog.map { if (it.id in INITIAL_FEEDS && it.id != "crtm-metro") it.copy(installed = true) else it }
        assertFalse(initialComplete(input(feeds = noMetro)))
        assertTrue(initialComplete(input(feeds = noMetro, deleted = setOf("crtm-metro"))))
    }

    @Test fun soloSeReintentaSiTodoFallaPorLaRedYPocasVeces() {
        assertTrue(shouldRetry(total = 3, failed = 3, failedByNetwork = 3, attempt = 0))
        assertTrue(shouldRetry(total = 3, failed = 3, failedByNetwork = 3, attempt = 4))
        assertFalse(shouldRetry(total = 3, failed = 3, failedByNetwork = 3, attempt = 5))
        assertFalse(shouldRetry(total = 3, failed = 3, failedByNetwork = 2, attempt = 0))
        assertFalse(shouldRetry(total = 3, failed = 2, failedByNetwork = 2, attempt = 0))
        assertFalse(shouldRetry(total = 0, failed = 0, failedByNetwork = 0, attempt = 0))
    }

    @Test fun unaRedRecienDescargadaNoSeVuelveABajarAlDiaSiguiente() {
        // Descargada ayer con 3 días: sus horarios llegan hasta pasado mañana.
        val feeds = catalog.map { it.copy(installed = true, windowEnd = today.plusDays(2)) }
        val plan = planAutoSync(input(feeds, initialDone = true))
        assertTrue(plan.download.toString(), plan.download.isEmpty())
        // Un día después ya toca.
        val later = catalog.map { it.copy(installed = true, windowEnd = today.plusDays(1)) }
        assertEquals(
            setOf("renfe-cercanias", "renfe-ld", "crtm-metro", "crtm-metro-ligero", "fgv-metrovalencia", "metro-malaga", "emt-madrid", "crtm-interurbanos"),
            planAutoSync(input(later, initialDone = true)).download.toSet(),
        )
    }

    @Test fun lasRedesDelNapQueCaducanSeAvisanAunqueHayaWifi() {
        val feeds = catalog.map {
            when (it.id) {
                "ouigo" -> it.copy(installed = true, windowEnd = today.plusDays(1), keyAvailable = true)
                "metro-granada" -> it.copy(installed = true, windowEnd = today.plusDays(5), keyAvailable = true)
                else -> it.copy(installed = true, windowEnd = today.plusDays(9))
            }
        }
        for (wifi in listOf(true, false)) {
            val plan = planAutoSync(input(feeds, initialDone = true, unmetered = wifi))
            assertEquals(listOf("ouigo"), plan.expiringNotice)
            assertTrue("ouigo" !in plan.download)
        }
        // Sin clave no se puede actualizar: no se avisa.
        val noKey = feeds.map { if (it.id == "ouigo") it.copy(keyAvailable = false) else it }
        assertTrue(planAutoSync(input(noKey, initialDone = true)).expiringNotice.isEmpty())
    }

    @Test fun soloSeDescargaSiCabeEnElMovil() {
        // El zip, el texto descomprimido y la base de datos: unas 4 veces su tamaño, y un margen de 100 MB.
        assertTrue(fitsInStorage(freeMb = 164, sizeMb = 16))
        assertFalse(fitsInStorage(freeMb = 163, sizeMb = 16))
        assertFalse(fitsInStorage(freeMb = 50, sizeMb = 0))
    }

    @Test fun unaDescargaLargaSeContinuaEnOtroTrabajoAntesDelLimiteDeAndroid() {
        // Android para un trabajo en segundo plano a los 10 minutos.
        assertFalse(shouldPause(elapsedMs = 6 * 60_000L, remaining = 3))
        assertTrue(shouldPause(elapsedMs = 7 * 60_000L, remaining = 3))
        assertFalse(shouldPause(elapsedMs = 9 * 60_000L, remaining = 0))
    }

    @Test fun unaRedRechazadaNoSeBajaSolaHastaQuePasaElEnfriamiento() {
        val feeds = catalog.map { if (it.id == "metro-malaga") it.copy(rejectedUntil = today.plusDays(3)) else it }
        assertFalse("metro-malaga" in planAutoSync(input(feeds, initialDone = true)).download)
        val later = catalog.map { if (it.id == "metro-malaga") it.copy(rejectedUntil = today) else it }
        assertTrue("metro-malaga" in planAutoSync(input(later, initialDone = true)).download)
        // Tampoco se actualiza sola una red instalada que caduca.
        val installed = catalog.map {
            if (it.id == "crtm-metro") it.copy(installed = true, windowEnd = today, rejectedUntil = today.plusDays(2)) else it
        }
        assertFalse("crtm-metro" in planAutoSync(input(installed, initialDone = true)).download)
    }

    @Test fun laDescargaManualSiempreSeHaceSalvoSinClave() {
        val upToDate = catalog.map { if (it.id == "crtm-metro") it.copy(installed = true, windowEnd = today.plusDays(9)) else it }
        val i = input(upToDate, autoSync = false, initialDone = true)
        assertTrue(stillWanted(i, "crtm-metro", explicit = true, manual = true))
        assertFalse(stillWanted(i, "crtm-metro", explicit = true, manual = false))
        assertFalse(stillWanted(i, "ouigo", explicit = true, manual = true))
        assertTrue(stillWanted(i.copy(feeds = i.feeds.map { if (it.id == "ouigo") it.copy(keyAvailable = true) else it }), "ouigo", explicit = true, manual = true))
        assertFalse(stillWanted(i, "no-existe", explicit = true, manual = true))
    }

    @Test fun unaRedBorradaDespuesDePulsarDescargarNoSeReinstala() {
        // «Descargar» quita la marca de borrada antes de encolar; si sigue, es que se borró después.
        val i = input(autoSync = false, initialDone = true, deleted = setOf("crtm-metro"))
        assertFalse(stillWanted(i, "crtm-metro", explicit = true, manual = true))
    }

    @Test fun laDescargaManualNoSeReintentaSola() {
        assertTrue(shouldRetry(1, 1, 1, 0))
        assertFalse(shouldRetry(1, 1, 1, 0, manual = true))
    }

    @Test fun unTrabajoSoloCambiaElAvisoDeEspacioDeSusRedes() {
        assertEquals(setOf("b", "c"), mergeNoSpace(previous = setOf("a", "b"), checked = listOf("a", "c"), noSpace = setOf("c")))
    }

    @Test fun enPrimerPlanoNoSeParaALosSieteMinutos() {
        assertTrue(shouldPause(SYNC_BUDGET_MS, remaining = 2, foreground = false))
        assertFalse(shouldPause(SYNC_BUDGET_MS * 3, remaining = 2, foreground = true))
    }
}
