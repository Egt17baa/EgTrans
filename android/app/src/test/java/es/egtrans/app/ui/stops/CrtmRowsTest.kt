package es.egtrans.app.ui.stops

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CrtmRowsTest {
    private val lines = listOf(
        LineColors("4__3___", "3", "FFD000", "000000"),
        LineColors("001", "1", "0178BC", "FFFFFF"),
    )

    @Test fun colourComesFromTheSameRouteFirst() {
        assertEquals(LineColors("4__3___", "3", "FFD000", "000000"), colorsFor("4__3___", "3", lines))
    }

    @Test fun emtLinesAreMatchedByTheirNumber() {
        // El CRTM llama a la línea 1 de la EMT «6__1___»; el GTFS de la EMT, «001».
        assertEquals("0178BC", colorsFor("6__1___", "1", lines)?.color)
    }

    @Test fun linesOfOtherNetworksHaveNoColour() {
        assertNull(colorsFor("4__1___", "9", lines))
    }

    @Test fun upcomingDropsWhatAlreadyLeftAndKeepsTheFirstEight() {
        val now = 1_000L
        val times = listOf(900L, 980L, 1_000L) + (1..10).map { 1_000L + it * 60 }
        val kept = upcoming(times, now) { it }
        assertEquals(listOf(980L, 1_000L, 1_060L, 1_120L, 1_180L, 1_240L, 1_300L, 1_360L), kept)
    }
}
