package es.egtrans.app.ui.stops

import es.egtrans.app.data.usesNapKey
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import uniffi.egtrans_core.RealtimeKind

class LiveSourceTest {
    private fun source(
        kind: RealtimeKind,
        crtmOn: Boolean = true,
        emtCreds: Boolean = false,
    ) = liveSourceFor(kind, crtmOn = crtmOn, emtCreds = emtCreds)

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

    @Test fun lasRedesSinTiempoRealNoConsultanNada() {
        assertNull(source(RealtimeKind.NONE))
        assertNull(source(RealtimeKind.RENFE_CERCANIAS))
    }

    @Test fun cadaFuenteTieneSuTituloYSuAtribucion() {
        assertEquals("En tiempo real (CRTM)", LiveSource.CRTM.title)
        assertEquals("Próximas salidas (Metrovalencia)", LiveSource.FGV.title)
        assertEquals("https://www.metrovalencia.es", LiveSource.FGV.url)
        assertEquals(
            "Sin conexión con Metrovalencia · datos de hace 2 min",
            staleNotice(okAt = 1000, now = 1150, operator = LiveSource.FGV.operator),
        )
    }

    @Test fun clavesRechazadasNoSeConfundenConFallosDeRed() {
        assertEquals(CrtmFailure.AUTH, crtmFailure(uniffi.egtrans_core.CoreException.Auth("la EMT ha rechazado tu cuenta")))
        assertEquals(CrtmFailure.NETWORK, crtmFailure(uniffi.egtrans_core.CoreException.Network("sin red")))
    }

    @Test fun laClaveDelNapSoloSeUsaEnSusRedes() {
        assertEquals(true, usesNapKey("ouigo"))
        assertEquals(true, usesNapKey("metro-granada"))
        for (f in listOf("crtm-metro", "fgv-metrovalencia", "metro-bilbao", "fgc", "tmb-metro")) {
            assertEquals(f, false, usesNapKey(f))
        }
    }
}
