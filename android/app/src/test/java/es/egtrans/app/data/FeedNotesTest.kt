package es.egtrans.app.data

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Test

class FeedNotesTest {
    @Test fun laCopiaDeReservaSeAvisa() {
        val note = feedNotes(0, null, today, autoRetry = true, fromMirror = true).single()
        assertEquals(true, "copia pública archivada" in note && "Mobility Database" in note)
    }

    private val today = LocalDate.of(2026, 12, 13)

    @Test fun sinNadaQueAvisar() {
        assertEquals(emptyList<String>(), feedNotes(skippedRows = 0, retryOn = null, today = today, autoRetry = true))
    }

    @Test fun filasOmitidasEnSingularYPlural() {
        assertEquals(listOf("Se omitió 1 fila no válida de la fuente."), feedNotes(1, null, today, true))
        assertEquals(listOf("Se omitieron 1.234 filas no válidas de la fuente."), feedNotes(1234, null, today, true))
    }

    @Test fun redRechazada() {
        assertEquals(
            listOf("La fuente publicó datos no válidos. Se volverá a intentar el 16 de diciembre; puedes intentarlo ya con «Actualizar»."),
            feedNotes(0, LocalDate.of(2026, 12, 16), today, autoRetry = true),
        )
    }

    @Test fun sinDescargaAutomaticaNoSePrometeOtroIntento() {
        assertEquals(
            listOf("La fuente publicó datos no válidos. Puedes volver a intentarlo con «Actualizar»."),
            feedNotes(0, LocalDate.of(2026, 12, 16), today, autoRetry = false),
        )
    }

    @Test fun unaFechaYaPasadaNoSeMuestra() {
        assertEquals(emptyList<String>(), feedNotes(0, today, today, autoRetry = true))
    }
}
