package es.egtrans.app.data

import java.security.KeyStore
import java.security.cert.X509Certificate
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.egtrans_core.RealtimeKind
import uniffi.egtrans_core.CrtmArrival
import uniffi.egtrans_core.BusArrival
import uniffi.egtrans_core.CancelToken
import uniffi.egtrans_core.CoreException
import uniffi.egtrans_core.Departure
import uniffi.egtrans_core.EgTrans
import uniffi.egtrans_core.FeedInfo
import uniffi.egtrans_core.ImportStats
import uniffi.egtrans_core.Journey
import uniffi.egtrans_core.PlaceHit
import uniffi.egtrans_core.PlaceRef
import uniffi.egtrans_core.PlanNetwork
import uniffi.egtrans_core.LineDetails
import uniffi.egtrans_core.LineInfo
import uniffi.egtrans_core.LineStopMatch
import uniffi.egtrans_core.LiveTrain
import uniffi.egtrans_core.RailNetwork
import uniffi.egtrans_core.ServiceAlert
import uniffi.egtrans_core.StopInfo
import uniffi.egtrans_core.SyncListener
import uniffi.egtrans_core.TripDetails

/** Puente entre la interfaz y el núcleo Rust: todo se ejecuta fuera del hilo principal. */
class Repository(dataDir: String, private val settings: SettingsStore) {
    private val io: CoroutineDispatcher = Dispatchers.IO
    // Se crea en el primer uso, siempre desde un hilo de E/S.
    private val core: EgTrans by lazy { EgTrans.withSystemRoots(dataDir, systemCaCertificates()) }

    /** Últimas paradas cercanas: se conservan 10 minutos al cambiar de pestaña o abrir una parada. */
    val recentNearby = RecentValue<List<StopInfo>>(ttlMillis = 10 * 60_000L)

    /** Una descarga cada vez: la manual y la automática no se pisan. */
    private val syncLock = Mutex()

    suspend fun feeds(): List<FeedInfo> = withContext(io) { core.feeds() }

    /** Último día con horarios descargados de una red (AAAAMMDD), o null. */
    suspend fun feedWindowEnd(feedId: String): Long? = withContext(io) { core.feedWindowEnd(feedId) }

    /**
     * Descarga [feedId] solo si [wanted] lo sigue pidiendo una vez dentro del cerrojo: así
     * dos trabajos no bajan lo mismo y no se reinstala una red que se acaba de borrar.
     * Devuelve null si ya no hacía falta. Si se cancela la corrutina, se avisa al núcleo,
     * que para la descarga, conserva lo descargado y deja los horarios anteriores.
     */
    suspend fun syncFeedIf(
        feedId: String,
        onProgress: (String, Float?) -> Unit,
        wanted: suspend () -> Boolean,
    ): ImportStats? = syncLock.withLock {
        if (!wanted()) return@withLock null
        // Hasta tener el cerrojo, la red sigue «en cola» (otro trabajo puede estar descargando).
        onProgress("conectando", null)
        syncFeedLocked(feedId, onProgress)
    }

    private suspend fun syncFeedLocked(feedId: String, onProgress: (String, Float?) -> Unit): ImportStats = coroutineScope {
        recentNearby.clear() // los ids de parada pueden cambiar con los datos nuevos
        val days = settings.daysAhead.first().toUInt()
        // La clave del NAP solo se descifra para la red que la usa.
        val napKey = if (usesNapKey(feedId)) settings.napKey() else null
        CancelToken().use { token ->
            // El núcleo está bloqueado en la descarga: este vigilante le avisa si se cancela.
            // UNDISPATCHED: entra ya en el try, así su finally se ejecuta aunque se cancele enseguida.
            val watcher = launch(start = CoroutineStart.UNDISPATCHED) { try { awaitCancellation() } finally { token.cancel() } }
            try {
                withContext(io) {
                    core.syncFeed(
                        feedId,
                        napKey,
                        days,
                        object : SyncListener {
                            override fun onProgress(stage: String, done: ULong, total: ULong) {
                                onProgress(stage, if (total > 0u) (done.toDouble() / total.toDouble()).toFloat() else null)
                            }
                        },
                        token,
                    )
                }
            } finally {
                // Se espera al vigilante antes de soltar el token: después ya no existe.
                withContext(NonCancellable) { watcher.cancelAndJoin() }
                recentNearby.clear() // por si se buscaron cercanas durante la descarga
            }
        }
    }

    suspend fun deleteFeed(feedId: String) = syncLock.withLock { deleteFeedLocked(feedId) }

    private suspend fun deleteFeedLocked(feedId: String) = withContext(io) {
        recentNearby.clear()
        core.deleteFeed(feedId)
    }

    suspend fun search(query: String): List<StopInfo> = withContext(io) { core.searchStops(query, 60u) }

    suspend fun nearby(lat: Double, lon: Double): List<StopInfo> = withContext(io) { core.nearbyStops(lat, lon, 800.0, 40u) }

    /** Estaciones del planificador a menos de 1,5 km, de la más cercana a la más lejana. */
    suspend fun nearbyStations(lat: Double, lon: Double, feeds: Set<String>): List<StopInfo> = withContext(io) {
        // Se piden muchas paradas porque cerca puede haber decenas de autobús antes de la primera estación.
        core.nearbyStops(lat, lon, 1500.0, 2000u).filter { it.feedId in feeds }
    }

    suspend fun stop(feedId: String, stopId: String): StopInfo = withContext(io) { core.stop(feedId, stopId) }

    suspend fun departures(feedId: String, stopId: String): List<Departure> =
        withContext(io) { core.departures(feedId, stopId, 40u, 180u) }

    suspend fun lines(feedId: String): List<LineInfo> = withContext(io) { core.lines(feedId) }

    suspend fun linesThroughStops(feedId: String, query: String): List<LineStopMatch> =
        withContext(io) { core.linesThroughStops(feedId, query) }

    suspend fun lineDetails(feedId: String, lineId: String): LineDetails = withContext(io) { core.lineDetails(feedId, lineId) }

    suspend fun searchPlaces(query: String, network: PlanNetwork): List<PlaceHit> = withContext(io) { core.searchPlaces(query, 20u, network) }

    suspend fun planJourneys(origin: PlaceRef, destination: PlaceRef, timeEpoch: Long, arriveBy: Boolean, network: PlanNetwork): List<Journey> =
        withContext(io) { core.planJourneys(origin, destination, timeEpoch, arriveBy, 5u, network) }

    suspend fun trip(feedId: String, tripId: String, serviceDate: Long?): TripDetails =
        withContext(io) { core.tripDetails(feedId, tripId, serviceDate) }

    suspend fun liveTrains(network: RailNetwork, force: Boolean): List<LiveTrain> =
        withContext(io) { core.liveTrains(network, force) }

    suspend fun alerts(network: RailNetwork): List<ServiceAlert> = withContext(io) { core.alerts(network) }

    suspend fun emtArrivals(stopCode: String): List<BusArrival> =
        withContext(io) { core.emtArrivals(settings.emtCredentials(), stopCode) }

    /** Tiempo real de una parada según su red: CRTM o Metrovalencia. */
    suspend fun liveArrivals(feedId: String, stopId: String, force: Boolean): List<CrtmArrival> =
        withContext(io) { core.liveArrivals(feedId, stopId, force) }

    suspend fun realtimeKind(feedId: String): RealtimeKind = withContext(io) { core.realtimeKind(feedId) }

    suspend fun checkEmt() = withContext(io) { core.emtCheckCredentials(settings.emtCredentials()) }

    /** Olvida la sesión de la EMT (al borrar o cambiar las credenciales). */
    suspend fun emtLogout() = withContext(io) { core.emtLogout() }
}

/**
 * Autoridades de certificación del sistema (no las instaladas por el usuario,
 * igual que la configuración de red por defecto de Android 7+). Así el núcleo
 * sigue las CA que Android añade o retira en sus actualizaciones. Si no se
 * pueden leer, el núcleo usa las raíces de Mozilla que lleva dentro.
 */
private fun systemCaCertificates(): List<ByteArray> = runCatching {
    val ks = KeyStore.getInstance("AndroidCAStore").apply { load(null) }
    ks.aliases().toList()
        .filter { it.startsWith("system:") }
        .mapNotNull { (ks.getCertificate(it) as? X509Certificate)?.encoded }
}.getOrDefault(emptyList())

/** Redes que se descargan del NAP con la clave del usuario. */
val NAP_FEEDS = setOf("ouigo", "metro-granada")

fun usesNapKey(feedId: String): Boolean = feedId in NAP_FEEDS

/** Mensaje legible para el usuario. Los textos del núcleo son siempre propios, en español. */
fun Throwable.userMessage(): String = when (this) {
    is CoreException.Network -> sentence(msg) + " Vuelve a intentarlo en un momento."
    is CoreException.Auth -> sentence(msg)
    is CoreException.NotFound -> sentence(msg)
    is CoreException.Data -> "Datos no válidos: " + sentence(msg).replaceFirstChar { it.lowercase() }
    is CoreException.Storage -> sentence(msg)
    is CoreException.Cancelled -> "Descarga cancelada."
    is SecretStorageException -> "No se ha podido cifrar el dato con el almacén seguro del móvil, así que no se ha guardado. Inténtalo de nuevo."
    // Nunca un texto técnico (de un fallo interno o de otra biblioteca).
    else -> "Ha fallado la operación. Vuelve a intentarlo."
}

/** Con mayúscula inicial y punto final. */
private fun sentence(s: String): String {
    val t = s.trim().replaceFirstChar { it.uppercase() }
    return if (t.endsWith(".") || t.endsWith("?") || t.endsWith("!")) t else "$t."
}
