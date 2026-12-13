package es.egtrans.app.data

import java.util.UUID
import org.junit.Assert.assertEquals
import org.junit.Test

class SyncStatusTest {
    @Test fun alTerminarUnTrabajoSoloSeQuitaLoSuyo() {
        val a = UUID.randomUUID()
        val b = UUID.randomUUID()
        SyncStatus.set("prueba-x", FeedSync.Queued, a)
        SyncStatus.set("prueba-y", FeedSync.Queued, b)
        SyncStatus.set("prueba-z", FeedSync.Failed("error"), a)
        SyncStatus.clearPending(a)
        val left = SyncStatus.feeds.value.keys.filter { it.startsWith("prueba-") }.toSet()
        assertEquals(setOf("prueba-y", "prueba-z"), left)
        SyncStatus.clearPending(b)
    }
}
