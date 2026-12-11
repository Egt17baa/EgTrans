package es.egtrans.app.ui.text

import java.text.Normalizer

/** Minúsculas y sin acentos, para filtrar listas en la interfaz. */
fun normalizeForSearch(s: String): String =
    Normalizer.normalize(s.lowercase(), Normalizer.Form.NFD).replace(Regex("\\p{Mn}+"), "").trim()

/** Palabras que no cuentan al buscar («Puente de Alcocer» encuentra «Puente Alcocer»). */
private val FILLER = setOf("de", "del", "la", "las", "los", "el", "y", "a", "en")

/** Palabras de una búsqueda, normalizadas y sin las de relleno (salvo que solo haya esas). */
fun searchWords(query: String): List<String> {
    val all = normalizeForSearch(query).split(Regex("[^\\p{L}\\p{N}]+")).filter { it.isNotEmpty() }
    return all.filterNot { it in FILLER }.ifEmpty { all }.take(8)
}

/** Si cada palabra buscada es el principio de alguna palabra del texto. */
fun matchesWords(text: String, words: List<String>): Boolean {
    if (words.isEmpty()) return false
    val parts = normalizeForSearch(text).split(Regex("[^\\p{L}\\p{N}]+"))
    return words.all { w -> parts.any { it.startsWith(w) } }
}
