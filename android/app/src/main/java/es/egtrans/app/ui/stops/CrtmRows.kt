package es.egtrans.app.ui.stops

import uniffi.egtrans_core.RealtimeKind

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
fun staleNotice(okAt: Long, now: Long, operator: String = "el CRTM"): String? {
    val age = now - okAt
    if (age !in 0..CRTM_STALE_MAX_SECS) return null
    val ago = if (age < 60) "menos de 1 min" else "${age / 60} min"
    return "Sin conexión con $operator · datos de hace $ago"
}

/** De dónde sale el tiempo real de una parada, con su título y su atribución obligatoria. */
enum class LiveSource(val title: String, val credit: String, val url: String, val operator: String, val failure: String) {
    CRTM(
        "En tiempo real (CRTM)", "Previsión del CRTM · Powered by CRTM", "https://www.crtm.es", "el CRTM",
        "No se ha podido consultar el tiempo real del CRTM.",
    ),
    FGV(
        "Próximas salidas (Metrovalencia)",
        "Datos abiertos del Ajuntament de València (CC BY 4.0) · FGV",
        "https://www.metrovalencia.es",
        "Metrovalencia",
        "No se han podido consultar las próximas salidas de Metrovalencia.",
    ),
    TMB(
        "En tiempo real (TMB)", "Previsión de TMB · Transports Metropolitans de Barcelona", "https://www.tmb.cat", "TMB",
        "No se ha podido consultar el tiempo real de TMB.",
    ),

    /** Metro de Barcelona sin claves: se explica cómo conseguirlas, sin consultar nada. */
    TMB_NEEDS_KEYS("En tiempo real (TMB)", "", "https://developer.tmb.cat", "TMB", ""),
}

/**
 * Fuente de tiempo real de una parada. El interruptor del CRTM solo afecta al CRTM; la
 * EMT lo usa cuando no hay cuenta de MobilityLabs. null: la red no tiene tiempo real.
 */
fun liveSourceFor(kind: RealtimeKind, crtmOn: Boolean, emtCreds: Boolean, tmbCreds: Boolean): LiveSource? = when (kind) {
    RealtimeKind.CRTM -> LiveSource.CRTM.takeIf { crtmOn }
    RealtimeKind.EMT_MADRID -> LiveSource.CRTM.takeIf { crtmOn && !emtCreds }
    RealtimeKind.METROVALENCIA -> LiveSource.FGV
    RealtimeKind.TMB -> if (tmbCreds) LiveSource.TMB else LiveSource.TMB_NEEDS_KEYS
    RealtimeKind.NONE, RealtimeKind.RENFE_CERCANIAS, RealtimeKind.RENFE_LARGA_DISTANCIA -> null
}

enum class CrtmFailure { UNSUPPORTED, NETWORK, AUTH }

/**
 * Una parada sin código de tiempo real no es un fallo de red: simplemente no tiene esa
 * previsión. Unas claves rechazadas (TMB) tampoco: el usuario tiene que revisarlas.
 */
fun crtmFailure(e: Throwable): CrtmFailure = when (e) {
    is uniffi.egtrans_core.CoreException.Data -> CrtmFailure.UNSUPPORTED
    is uniffi.egtrans_core.CoreException.Auth -> CrtmFailure.AUTH
    else -> CrtmFailure.NETWORK
}
