package es.egtrans.app.ui.planner

import es.egtrans.app.ui.common.MADRID
import es.egtrans.app.ui.common.hhmm
import es.egtrans.app.ui.lines.networkLabel
import java.text.Normalizer
import uniffi.egtrans_core.PlaceHit
import uniffi.egtrans_core.PlaceRef
import uniffi.egtrans_core.PlanNetwork
import java.time.Instant
import java.time.LocalTime
import java.time.ZoneOffset
import kotlin.math.cos

/** Textos del planificador (funciones puras, sin Android). */
object PlannerFormat {
    /** Redes de un lugar: «Metro de Madrid · Cercanías». */
    fun networksText(place: PlaceRef): String =
        place.stops.map { it.feedId }.distinct().joinToString(" · ") { networkLabel(it, it) }

    private fun fold(s: String): String =
        Normalizer.normalize(s, Normalizer.Form.NFD).replace(Regex("\\p{Mn}+"), "").lowercase()

    /** Lo que falta para completar `name` a partir de lo escrito, o null si no empieza igual. */
    fun completion(text: String, name: String): String? {
        if (text.isEmpty() || name.length <= text.length) return null
        return if (fold(name.take(text.length)) == fold(text)) name.substring(text.length) else null
    }

    /** Predicción para el campo: la primera sugerencia cuyo nombre empieza por lo escrito. */
    fun prediction(text: String, hits: List<PlaceHit>): PlaceHit? = hits.firstOrNull { completion(text, it.name) != null }

    /** Redes de una sugerencia: «Metro de Madrid · Cercanías». */
    fun networksText(hit: PlaceHit): String =
        hit.place.stops.map { it.feedId }.distinct().joinToString(" · ") { networkLabel(it, it) }

    private fun norm(s: String): String =
        Normalizer.normalize(s, Normalizer.Form.NFD).replace(Regex("\\p{Mn}+"), "")
            .lowercase().replace(Regex("[^a-z0-9]+"), " ").trim()

    /**
     * La sugerencia que corresponde a un texto escrito sin elegir: la de nombre igual,
     * la primera que empieza por lo escrito o la única que hay. Con una errata
     * («Atocha xyz») no elige ninguna, para no planificar desde otra estación.
     */
    fun bestHit(text: String, hits: List<PlaceHit>): PlaceHit? {
        val t = norm(text)
        return hits.firstOrNull { norm(it.name) == t }
            ?: hits.firstOrNull { norm(it.name).startsWith(t) }
            ?: hits.singleOrNull()
    }

    /** Paradas de un lugar con tiempo real del CRTM (metro y metro ligero de Madrid). */
    fun realtimeStops(place: PlaceRef): List<Pair<String, String>> =
        place.stops.filter { it.feedId == "crtm-metro" || it.feedId == "crtm-metro-ligero" }.map { it.feedId to it.stopId }

    /** Texto del selector de redes. */
    fun networkLabel(n: PlanNetwork): String = when (n) {
        PlanNetwork.ALL -> "Todo"
        PlanNetwork.CERCANIAS -> "Cercanías"
        PlanNetwork.METRO -> "Metro"
        PlanNetwork.BUS -> "Autobuses"
    }

    /** Red al abrir el planificador: «Autobuses» si solo hay autobuses descargados. */
    fun defaultNetwork(installed: Set<String>, trainFeeds: Set<String>, busFeeds: Set<String>): PlanNetwork =
        if (installed.none { it in trainFeeds } && installed.any { it in busFeeds }) PlanNetwork.BUS else PlanNetwork.ALL

    /** Explicación corta bajo el selector. */
    fun networkHint(n: PlanNetwork): String = when (n) {
        PlanNetwork.ALL -> "Cercanías y metros, combinados."
        PlanNetwork.CERCANIAS -> "Cualquier núcleo de Cercanías."
        PlanNetwork.METRO -> "Cualquier metro: Madrid, Valencia, Bilbao, Málaga, Sevilla, Granada y FGC."
        PlanNetwork.BUS -> "Autobuses de Madrid y de la Comunitat Valenciana."
    }

    /** Aviso cuando no hay ninguna parada de la red elegida cerca. */
    fun nothingNearby(n: PlanNetwork): String = when (n) {
        PlanNetwork.CERCANIAS -> "No hay estaciones de Cercanías cerca."
        PlanNetwork.METRO -> "No hay estaciones de metro cerca."
        PlanNetwork.ALL -> "No hay estaciones de tren o metro cerca."
        PlanNetwork.BUS -> "No hay paradas de autobús cerca."
    }

    private fun minutes(seconds: Long): Long = (seconds.coerceAtLeast(0) + 59) / 60

    /** «14 min», «1 h 05 min», «2 h». */
    fun durationText(seconds: Long): String {
        val m = minutes(seconds)
        val (h, mm) = m / 60 to m % 60
        return when {
            h == 0L -> "$m min"
            mm == 0L -> "$h h"
            else -> "$h h ${"%02d".format(mm)} min"
        }
    }

    /** «Directo», «1 transbordo», «2 transbordos». */
    fun transfersText(n: Int): String = when (n) {
        0 -> "Directo"
        1 -> "1 transbordo"
        else -> "$n transbordos"
    }

    /** «Andando 4 min · 250 m». */
    fun walkText(seconds: Long, meters: Long): String = "Andando ${minutes(seconds)} min · $meters m"

    /** Un tramo a pie entre dos andenes con el mismo nombre es un transbordo en la estación. */
    fun walkStepText(fromName: String, toName: String, seconds: Long, meters: Long): String =
        if (fromName.trim().equals(toName.trim(), ignoreCase = true)) {
            "Transbordo en ${fromName.trim()} · ${minutes(seconds)} min"
        } else {
            walkText(seconds, meters)
        }

    /** «14 minutos», «1 hora y 5 minutos», «2 horas». */
    fun spokenDuration(seconds: Long): String {
        val m = minutes(seconds)
        val (h, mm) = m / 60 to m % 60
        val hours = if (h == 1L) "1 hora" else "$h horas"
        val mins = if (mm == 1L) "1 minuto" else "$mm minutos"
        return when {
            h == 0L -> mins
            mm == 0L -> hours
            else -> "$hours y $mins"
        }
    }

    /** Lo que lee TalkBack de una tarjeta de trayecto. */
    fun journeyDescription(departure: Long, arrival: Long, transfers: Int, lines: List<String>, approximate: Boolean): String {
        val lineText = when (lines.size) {
            0 -> null
            1 -> "línea ${lines[0]}"
            else -> "líneas ${lines.dropLast(1).joinToString(", ")} y ${lines.last()}"
        }
        return listOfNotNull(
            "Sale ${hhmm(departure)}",
            "llega ${hhmm(arrival)}",
            spokenDuration(arrival - departure),
            transfersText(transfers).replaceFirstChar { it.lowercase() },
            lineText,
            "hora aproximada".takeIf { approximate },
        ).joinToString(", ")
    }

    /** Ordena por cercanía a un punto (el orden se mantiene entre iguales). */
    fun <T> sortedByDistance(items: List<T>, lat: Double, lon: Double, position: (T) -> Pair<Double, Double>): List<T> {
        val k = cos(Math.toRadians(lat))
        return items.sortedBy {
            val (la, lo) = position(it)
            val dx = (lo - lon) * k
            val dy = la - lat
            dx * dx + dy * dy
        }
    }

    /** Fecha del selector (medianoche UTC) y hora local de Madrid → epoch. */
    fun epochOf(dateUtcMillis: Long, hour: Int, minute: Int): Long {
        val date = Instant.ofEpochMilli(dateUtcMillis).atOffset(ZoneOffset.UTC).toLocalDate()
        return date.atTime(LocalTime.of(hour, minute)).atZone(MADRID).toEpochSecond()
    }
}
