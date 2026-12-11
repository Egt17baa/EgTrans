package es.egtrans.app.ui.stops

import es.egtrans.app.data.usesTmbKeys
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import uniffi.egtrans_core.RealtimeKind

class LiveSourceTest {
    private fun source(
        kind: RealtimeKind,
        crtmOn: Boolean = true,
        emtCreds: Boolean = false,
        tmbCreds: Boolean = false,
    ) = liveSourceFor(kind, crtmOn = crtmOn, emtCreds = emtCreds, tmbCreds = tmbCreds)

    @Test fun madridUsaElCrtmSiEstaActivado() {
        assertEquals(LiveSource.CRTM, source(RealtimeKind.CRTM))
        assertNull(source(RealtimeKind.CRTM, crtmOn = false))
    }

    @Test fun laEmtSoloUsaElCrtmSinCuentaDeMobilityLabs() {
        assertEquals(LiveSource.CRTM, source(RealtimeKind.EMT_MADRID))
        assertNull(source(RealtimeKind.EMT_MADRID, emtCreds = true))
        assertNull(source(RealtimeKind.EMT_MADRID, crtmOn = false))
    }

    @Test fun valenciaNoDependeDelInterruptorDelCrtm() {
        assertEquals(LiveSource.FGV, source(RealtimeKind.METROVALENCIA, crtmOn = false))
    }

    @Test fun barcelonaNecesitaLasClavesDeTmb() {
        assertEquals(LiveSource.TMB, source(RealtimeKind.TMB, tmbCreds = true))
        assertEquals(LiveSource.TMB_NEEDS_KEYS, source(RealtimeKind.TMB))
    }

    @Test fun lasRedesSinTiempoRealNoConsultanNada() {
        assertNull(source(RealtimeKind.NONE))
        assertNull(source(RealtimeKind.RENFE_CERCANIAS))
    }

    @Test fun cadaFuenteTieneSuTituloYSuAtribucion() {
        assertEquals("En tiempo real (CRTM)", LiveSource.CRTM.title)
        assertEquals("Próximas salidas (Metrovalencia)", LiveSource.FGV.title)
        assertEquals("En tiempo real (TMB)", LiveSource.TMB.title)
        assertEquals("https://www.metrovalencia.es", LiveSource.FGV.url)
        assertEquals(
            "Sin conexión con TMB · datos de hace 2 min",
            staleNotice(okAt = 1000, now = 1150, operator = LiveSource.TMB.operator),
        )
    }

    @Test fun clavesRechazadasNoSeConfundenConFallosDeRed() {
        assertEquals(CrtmFailure.AUTH, crtmFailure(uniffi.egtrans_core.CoreException.Auth("TMB ha rechazado tu app_id")))
        assertEquals(CrtmFailure.NETWORK, crtmFailure(uniffi.egtrans_core.CoreException.Network("sin red")))
    }

    @Test fun lasClavesDeTmbSoloSeUsanEnSuRed() {
        assertEquals(true, usesTmbKeys("tmb-metro"))
        for (f in listOf("crtm-metro", "fgv-metrovalencia", "emt-madrid", "renfe-cercanias")) {
            assertEquals(f, false, usesTmbKeys(f))
        }
    }
}
