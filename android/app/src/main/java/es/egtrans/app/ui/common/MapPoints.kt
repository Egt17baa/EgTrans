package es.egtrans.app.ui.common

import uniffi.egtrans_core.Journey
import uniffi.egtrans_core.Leg
import uniffi.egtrans_core.StopInfo

/** Lo que se dibuja en el mapa de un trayecto. */
data class JourneyMap(
    val points: List<MapPoint>,
    val path: List<Pair<Double, Double>>,
    val color: String?,
)

private fun finite(lat: Double?, lon: Double?): Boolean =
    lat != null && lon != null && lat.isFinite() && lon.isFinite()

private fun stopId(feedId: String, stopId: String) = "stop:$feedId:$stopId"

/** Paradas de cada tramo en tren (subida y bajada destacadas) y el recorrido completo, en orden. */
fun journeyMap(j: Journey): JourneyMap {
    val points = mutableListOf<MapPoint>()
    val path = mutableListOf<Pair<Double, Double>>()
    fun addPath(lat: Double, lon: Double) {
        if (finite(lat, lon) && path.lastOrNull() != (lat to lon)) path += lat to lon
    }
    for (leg in j.legs) when (leg) {
        is Leg.Ride -> leg.stops.forEachIndexed { i, st ->
            val s = st.stop
            addPath(s.lat, s.lon)
            if (finite(s.lat, s.lon)) {
                val ends = i == 0 || i == leg.stops.lastIndex
                points += MapPoint(stopId(s.feedId, s.stopId), s.lat, s.lon, leg.color, if (ends) s.name else "", emphasized = ends)
            }
        }
        is Leg.Walk -> {
            addPath(leg.from.lat, leg.from.lon)
            addPath(leg.to.lat, leg.to.lon)
        }
    }
    val color = j.legs.firstNotNullOfOrNull { (it as? Leg.Ride)?.color }
    return JourneyMap(points, path, color)
}

/** Puntos de una lista de paradas; las que no tienen coordenadas no se dibujan. */
fun stopsMap(stops: List<StopInfo>): List<MapPoint> = stops.mapNotNull { s ->
    if (!finite(s.lat, s.lon)) null else MapPoint(stopId(s.feedId, s.stopId), s.lat!!, s.lon!!, null, s.name, emphasized = true)
}

/** Red y parada de un punto «stop:<red>:<parada>»; null si el punto no es una parada. */
fun stopOfPoint(id: String): Pair<String, String>? {
    if (!id.startsWith("stop:")) return null
    val rest = id.removePrefix("stop:")
    val i = rest.indexOf(':')
    if (i <= 0 || i == rest.lastIndex) return null
    return rest.substring(0, i) to rest.substring(i + 1)
}

/** Todos los puntos en el mismo sitio: un recuadro de tamaño cero acercaría la cámara al máximo. */
fun singleSpot(fitTo: List<Pair<Double, Double>>): Boolean = fitTo.distinct().size == 1

/** Con letra grande, las cinco etiquetas no caben: la barra enseña solo iconos (con descripción para TalkBack). */
fun showTabLabels(fontScale: Float): Boolean = fontScale <= 1.15f
