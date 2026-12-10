package es.egtrans.app.ui.text

import java.text.Normalizer

/** Minúsculas y sin acentos, para filtrar listas en la interfaz. */
fun normalizeForSearch(s: String): String =
    Normalizer.normalize(s.lowercase(), Normalizer.Form.NFD).replace(Regex("\\p{Mn}+"), "").trim()
