package es.egtrans.app.ui.lines

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class NoTimetableMessageTest {
    @Test fun namesTheOperatorAndSaysItIsADataGap() {
        val m = noTimetableMessage("Consorcio Regional de Transportes de Madrid", outdated = false)
        assertTrue(m, m.contains("Consorcio Regional de Transportes de Madrid"))
        assertTrue(m, m.contains("no incluyen ningún viaje"))
        assertTrue(m, m.contains("actualizar los datos"))
        assertFalse(m, m.contains("obras"))
    }

    @Test fun warnsWhenTheOfficialDataIsOutdated() {
        val m = noTimetableMessage("CRTM", outdated = true)
        assertTrue(m, m.contains("caducados"))
    }

    @Test fun worksWithoutAnOperator() {
        val m = noTimetableMessage(null, outdated = false)
        assertTrue(m, m.startsWith("Los datos oficiales"))
    }

    @Test fun listNoteDependsOnWhatTheSourcePublishes() {
        assertNull(lineListNote(hasSchedule = true, hasItinerary = false))
        assertEquals("Sin horarios oficiales · tiempo real en cada estación", lineListNote(hasSchedule = false, hasItinerary = true))
        assertEquals("Sin viajes en los datos oficiales", lineListNote(hasSchedule = false, hasItinerary = false))
    }

    @Test fun itineraryNoticeExplainsWhereTheRouteComesFrom() {
        val m = itineraryNotice("Metro de Madrid / CRTM")
        assertTrue(m, m.contains("no publica horarios"))
        assertTrue(m, m.contains("itinerarios"))
        assertTrue(m, m.contains("tiempo real"))
        assertTrue(m, m.contains("algún sentido"))
    }
}
