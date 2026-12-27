package es.egtrans.app.data

/** Un trayecto buscado hace poco: nombres y estaciones `(red, parada)` de origen y destino. */
data class RecentTrip(
    val originName: String,
    val originStops: List<Pair<String, String>>,
    val destName: String,
    val destStops: List<Pair<String, String>>,
)

/** Lista de trayectos recientes y su forma de guardarse como texto (solo en el dispositivo). */
object RecentTrips {
    const val MAX = 5

    /** Añade al principio, sin repetir (mismo origen y destino) y como mucho [MAX]. */
    fun add(list: List<RecentTrip>, trip: RecentTrip): List<RecentTrip> =
        (listOf(trip) + list.filterNot { it.originStops == trip.originStops && it.destStops == trip.destStops }).take(MAX)

    /**
     * Sin las estaciones de unas redes. Un lugar puede juntar varias (Cercanías y metro):
     * el trayecto solo se quita si su origen o su destino se queda sin ninguna.
     */
    fun without(list: List<RecentTrip>, feeds: Set<String>): List<RecentTrip> = list.mapNotNull { t ->
        val origin = t.originStops.filter { it.first !in feeds }
        val dest = t.destStops.filter { it.first !in feeds }
        if (origin.isEmpty() || dest.isEmpty()) null else t.copy(originStops = origin, destStops = dest)
    }

    // Trayectos separados por saltos de línea, campos por «|», paradas por «;» y red y
    // parada por «,». Esos caracteres y «\» se escapan dentro de cada valor.
    private fun esc(s: String) = buildString {
        for (c in s) {
            when (c) {
                '\\' -> append("\\\\")
                '|' -> append("\\p")
                ';' -> append("\\s")
                ',' -> append("\\c")
                '\n' -> append("\\n")
                else -> append(c)
            }
        }
    }

    private fun unesc(s: String): String? {
        val out = StringBuilder()
        var i = 0
        while (i < s.length) {
            val c = s[i]
            if (c != '\\') {
                out.append(c)
                i++
                continue
            }
            out.append(
                when (s.getOrNull(i + 1)) {
                    '\\' -> '\\'
                    'p' -> '|'
                    's' -> ';'
                    'c' -> ','
                    'n' -> '\n'
                    else -> return null
                },
            )
            i += 2
        }
        return out.toString()
    }

    private fun encodeStops(stops: List<Pair<String, String>>) = stops.joinToString(";") { (f, s) -> esc(f) + "," + esc(s) }

    private fun decodeStops(s: String): List<Pair<String, String>>? = s.split(';').map { part ->
        val fs = part.split(',')
        if (fs.size != 2) return null
        (unesc(fs[0]) ?: return null) to (unesc(fs[1]) ?: return null)
    }

    fun encode(list: List<RecentTrip>): String = list.joinToString("\n") {
        listOf(esc(it.originName), encodeStops(it.originStops), esc(it.destName), encodeStops(it.destStops)).joinToString("|")
    }

    /** Lo que no se entienda se descarta. */
    fun decode(text: String): List<RecentTrip> = text.split('\n').mapNotNull { line ->
        val f = line.split('|')
        if (f.size != 4) return@mapNotNull null
        RecentTrip(
            unesc(f[0]) ?: return@mapNotNull null,
            decodeStops(f[1]) ?: return@mapNotNull null,
            unesc(f[2]) ?: return@mapNotNull null,
            decodeStops(f[3]) ?: return@mapNotNull null,
        )
    }.take(MAX)
}
