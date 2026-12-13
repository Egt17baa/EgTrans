package es.egtrans.app.data

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Test

class FeedNotesTest {
    @Test fun sinNadaQueAvisar() {
        assertEquals(emptyList<String>(), feedNotes(skippedRows = 0, retryOn = null))
    }

    @Test fun filasOmitidasEnSingularYPlural() {
        assertEquals(listOf("Se omitió 1 fila no válida de la fuente."), feedNotes(1, null))
        assertEquals(listOf("Se omitieron 1.234 filas no válidas de la fuente."), feedNotes(1234, null))
    }

    @Test fun redRechazada() {
        assertEquals(
            listOf("La fuente publicó datos no válidos. Se volverá a intentar el 16 de diciembre; puedes intentarlo ya con «Actualizar»."),
            feedNotes(0, LocalDate.of(2026, 12, 16)),
        )
    }
}
