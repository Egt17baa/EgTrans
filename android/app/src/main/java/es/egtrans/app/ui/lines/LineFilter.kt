package es.egtrans.app.ui.lines

import es.egtrans.app.ui.text.matchesWords
import es.egtrans.app.ui.text.searchWords
import uniffi.egtrans_core.LineInfo
import uniffi.egtrans_core.LineStopMatch

/** Línea a mostrar; `via` es la estación por la que coincide, si no coincide por su nombre. */
data class ShownLine(val line: LineInfo, val via: String?)

/** Líneas que coinciden con la búsqueda por su nombre o por alguna estación por la que pasan. */
fun filterLines(lines: List<LineInfo>, query: String, through: List<LineStopMatch>): List<ShownLine> {
    val words = searchWords(query)
    if (words.isEmpty()) return lines.map { ShownLine(it, null) }
    // `through` puede ser de una búsqueda anterior mientras se escribe: solo vale si su
    // estación sigue coincidiendo con lo que hay escrito ahora.
    val byStation = through.filter { matchesWords(it.stopName, words) }.associate { it.lineId to it.stopName }
    val compact = words.joinToString("")
    return lines.mapNotNull { l ->
        val text = listOfNotNull(l.shortName, l.longName, l.section).joinToString(" ")
        when {
            // Un número suelto encuentra la línea que lo lleva («5» → C5, «502» → N502).
            matchesWords(text, words) || searchWords(l.shortName).joinToString("").contains(compact) -> ShownLine(l, null)
            l.lineId in byStation -> ShownLine(l, byStation.getValue(l.lineId))
            else -> null
        }
    }
}
