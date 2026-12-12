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
        feed("metro-bilbao"),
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
        assertEquals(setOf("renfe-cercanias", "renfe-ld", "crtm-metro", "crtm-metro-ligero", "fgv-metrovalencia", "metro-bilbao"), plan.download.toSet())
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
        assertEquals(5, ok.download.size)
    }

    @Test fun primeraVezSoloLasQueFaltan() {
        val feeds = catalog.map { if (it.id == "crtm-metro") it.copy(installed = true, windowEnd = today.plusDays(5)) else it }
        val plan = planAutoSync(input(feeds))
        assertFalse("crtm-metro" in plan.download)
        assertEquals(5, plan.download.size)
    }

    @Test fun borradaAManoNoSeVuelveABajar() {
        val plan = planAutoSync(input(deleted = setOf("renfe-ld")))
        assertFalse("renfe-ld" in plan.download)
        assertEquals(5, plan.download.size)
    }

    @Test fun losMetrosDeOtrasCiudadesSeBajanSolosConWifi() {
        // También para quien ya tenía la app (descarga inicial hecha).
        val sinClave = planAutoSync(input(initialDone = true)).download
        assertTrue("metro-bilbao" in sinClave)
        assertFalse("metro-granada" in sinClave)
        val withKey = catalog.map { if (it.requiresKey) it.copy(keyAvailable = true) else it }
        val download = planAutoSync(input(withKey, initialDone = true)).download
        assertTrue("metro-granada" in download)
        for (id in listOf("ouigo", "emt-madrid", "crtm-interurbanos")) assertFalse(id, id in download)
        assertFalse("metro-bilbao" in planAutoSync(input(initialDone = true, deleted = setOf("metro-bilbao"))).download)
        assertFalse("metro-bilbao" in planAutoSync(input(initialDone = true, unmetered = false)).download)
        assertTrue(AUTO_METROS.containsAll(listOf("metro-bilbao", "metro-malaga", "metro-sevilla", "metro-granada", "fgc")))
    }

    @Test fun actualizaLasQueCaducanEnDosDias() {
        val feeds = listOf(
            feed("renfe-cercanias", installed = true, end = today.plusDays(2)),
            feed("crtm-metro", installed = true, end = today.plusDays(3)),
            feed("emt-madrid", installed = true, end = today.plusDays(1)),
            feed("fgv-metrovalencia"),
        )
        val plan = planAutoSync(input(feeds, initialDone = true))
        // También las de autobús bajadas a mano; las que no están instaladas no.
        assertEquals(listOf("renfe-cercanias", "emt-madrid"), plan.download)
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

    @Test fun ouigoYAutobusesNuncaSeDescarganSolos() {
        val withNap = catalog.map { if (it.id == "ouigo") it.copy(keyAvailable = true) else it }
        val plan = planAutoSync(input(withNap))
        assertFalse("ouigo" in plan.download)
        assertFalse("emt-madrid" in plan.download)
        assertFalse("crtm-interurbanos" in plan.download)
        // Una red con clave instalada que se ha quedado sin ella no se actualiza.
        val noKey = listOf(feed("ouigo", installed = true, end = today, requiresKey = true, key = false))
        assertTrue(planAutoSync(input(noKey, initialDone = true)).download.isEmpty())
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
}
