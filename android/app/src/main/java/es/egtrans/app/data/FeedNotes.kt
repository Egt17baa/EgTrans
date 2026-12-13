package es.egtrans.app.data

import java.text.NumberFormat
import java.time.LocalDate
import java.time.format.DateTimeFormatter
import java.util.Locale

private val SPANISH = Locale.forLanguageTag("es-ES")
private val DAY = DateTimeFormatter.ofPattern("d 'de' MMMM", SPANISH)

/**
 * Avisos de la tarjeta de una red: filas que la fuente publicó mal y que no se
 * importaron, y cuándo se vuelve a intentar una red rechazada ([retryOn], solo si aún no
 * ha llegado). Sin [autoRetry] (descarga automática apagada o red del NAP) no se promete
 * ningún intento.
 */
fun feedNotes(skippedRows: Long, retryOn: LocalDate?, today: LocalDate, autoRetry: Boolean): List<String> = buildList {
    if (skippedRows == 1L) {
        add("Se omitió 1 fila no válida de la fuente.")
    } else if (skippedRows > 1L) {
        add("Se omitieron ${NumberFormat.getIntegerInstance(SPANISH).format(skippedRows)} filas no válidas de la fuente.")
    }
    if (retryOn != null && today.isBefore(retryOn)) {
        if (autoRetry) {
            add("La fuente publicó datos no válidos. Se volverá a intentar el ${DAY.format(retryOn)}; puedes intentarlo ya con «Actualizar».")
        } else {
            add("La fuente publicó datos no válidos. Puedes volver a intentarlo con «Actualizar».")
        }
    }
}
