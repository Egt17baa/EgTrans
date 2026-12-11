package es.egtrans.app.ui.stops

/** Colores de una línea del horario, para pintar las llegadas del CRTM. */
data class LineColors(val routeId: String, val shortName: String, val color: String?, val textColor: String?)

/**
 * Colores de la línea de una llegada del CRTM: primero por identificador (Metro, Metro
 * Ligero e interurbanos usan el mismo que su GTFS) y si no por número (la EMT numera
 * distinto: «6__1___» en el CRTM, «001» en su GTFS). `null` si es de otra red.
 */
fun colorsFor(routeId: String, line: String, lines: List<LineColors>): LineColors? =
    lines.firstOrNull { it.routeId == routeId } ?: lines.firstOrNull { it.shortName.equals(line, ignoreCase = true) }

/** Las próximas llegadas: sin las que salieron hace más de 30 s y como mucho [max]. */
fun <T> upcoming(items: List<T>, now: Long, max: Int = 8, time: (T) -> Long): List<T> =
    items.filter { time(it) >= now - 30 }.sortedBy(time).take(max)

/** Más allá de esto una previsión vieja ya no se enseña. */
const val CRTM_STALE_MAX_SECS = 180L

/**
 * Aviso que acompaña a la última previsión buena cuando la consulta siguiente falla.
 * Devuelve null si esa previsión es demasiado vieja para enseñarla.
 */
fun staleNotice(okAt: Long, now: Long): String? {
    val age = now - okAt
    if (age !in 0..CRTM_STALE_MAX_SECS) return null
    val ago = if (age < 60) "menos de 1 min" else "${age / 60} min"
    return "Sin conexión con el CRTM · datos de hace $ago"
}

enum class CrtmFailure { UNSUPPORTED, NETWORK }

/** Una parada sin código del CRTM no es un fallo de red: simplemente no tiene esa previsión. */
fun crtmFailure(e: Throwable): CrtmFailure =
    if (e is uniffi.egtrans_core.CoreException.Data) CrtmFailure.UNSUPPORTED else CrtmFailure.NETWORK
