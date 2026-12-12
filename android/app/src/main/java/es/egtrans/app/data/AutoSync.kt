package es.egtrans.app.data

import java.time.LocalDate

/** Estado de una red para decidir si se descarga sola. */
data class FeedState(
    val id: String,
    val installed: Boolean,
    /** Último día con horarios descargados. */
    val windowEnd: LocalDate?,
    val requiresKey: Boolean,
    val keyAvailable: Boolean,
    /** Tamaño aproximado de la descarga, en MB. */
    val sizeMb: Int = 0,
)

data class AutoSyncInput(
    val today: LocalDate,
    val autoSync: Boolean,
    val initialDone: Boolean,
    val deletedByUser: Set<String>,
    /** Wifi u otra red sin medir. */
    val unmetered: Boolean,
    /** El usuario aceptó la descarga inicial por datos móviles. */
    val userConfirmedMobile: Boolean,
    val feeds: List<FeedState>,
)

data class AutoSyncPlan(
    /** Redes que hay que descargar, en orden. */
    val download: List<String>,
    /** Redes cuyos horarios caducan hoy o mañana y no se pueden actualizar sin wifi. */
    val expiringNotice: List<String>,
    val askMobileConfirmation: Boolean,
    /** Guardar que la descarga inicial ya se ha hecho (si todo va bien). */
    val markInitialDone: Boolean,
    /** Redes de la descarga inicial que faltan (para decir cuánto ocupa al preguntar). */
    val pendingInitial: List<String> = emptyList(),
)

/** Redes que se descargan solas la primera vez: trenes y metros (unos 25 MB). */
val INITIAL_FEEDS = setOf("renfe-cercanias", "renfe-ld", "crtm-metro", "crtm-metro-ligero", "fgv-metrovalencia")

/** Metros de otras ciudades: se bajan solos con wifi, también después de la descarga inicial. */
val AUTO_METROS = setOf("metro-bilbao", "metro-malaga", "metro-sevilla", "metro-granada", "fgc")


/** Se actualizan las redes cuyos horarios acaban en 2 días o menos. */
private const val REFRESH_DAYS = 2L

/** Sin wifi, se avisa de las que acaban hoy o mañana. */
private const val NOTICE_DAYS = 1L

/** Qué descargar ahora. Función pura: el trabajo en segundo plano y la interfaz la comparten. */
fun planAutoSync(input: AutoSyncInput): AutoSyncPlan {
    val none = AutoSyncPlan(emptyList(), emptyList(), askMobileConfirmation = false, markInitialDone = false)
    if (!input.autoSync) return none
    val usable = input.feeds.filter { !it.requiresKey || it.keyAvailable }
    fun endsBy(days: Long) = usable.filter { f ->
        f.installed && f.windowEnd != null && !f.windowEnd.isAfter(input.today.plusDays(days))
    }.map { it.id }

    if (!input.initialDone) {
        val missing = missingInitial(input)
        if (!input.unmetered && !input.userConfirmedMobile) {
            return if (missing.isEmpty()) none.copy(markInitialDone = true)
            else none.copy(askMobileConfirmation = true, expiringNotice = endsBy(NOTICE_DAYS), pendingInitial = missing)
        }
        val refresh = if (input.unmetered) endsBy(REFRESH_DAYS) + missingMetros(input) else emptyList()
        return none.copy(download = (missing + refresh).distinct(), markInitialDone = true)
    }
    return if (input.unmetered) {
        none.copy(download = (endsBy(REFRESH_DAYS) + missingMetros(input)).distinct())
    } else {
        none.copy(expiringNotice = endsBy(NOTICE_DAYS))
    }
}

/** Redes de la descarga inicial que aún no están (sin las borradas a mano ni las que piden una clave que no hay). */
private fun missingInitial(input: AutoSyncInput): List<String> = input.feeds.filter { f ->
    (!f.requiresKey || f.keyAvailable) && !f.installed && f.id !in input.deletedByUser && f.id in INITIAL_FEEDS
}.map { it.id }

/** Metros de otras ciudades que faltan (sin los borrados a mano ni los que piden una clave que no hay). */
private fun missingMetros(input: AutoSyncInput): List<String> = input.feeds.filter { f ->
    (!f.requiresKey || f.keyAvailable) && !f.installed && f.id !in input.deletedByUser && f.id in AUTO_METROS
}.map { it.id }

/** La descarga inicial está completa cuando no falta ninguna de sus redes. */
fun initialComplete(input: AutoSyncInput): Boolean = missingInitial(input).isEmpty()

/**
 * ¿Sigue haciendo falta descargar [id]? Se comprueba justo antes de descargar cada red,
 * dentro del cerrojo, por si otro trabajo ya la ha bajado o el usuario la ha borrado.
 * [explicit]: red pedida a propósito («Actualizar ahora»).
 */
fun stillWanted(input: AutoSyncInput, id: String, explicit: Boolean): Boolean {
    if (!input.autoSync || id in input.deletedByUser) return false
    if (!explicit) return id in planAutoSync(input).download
    val f = input.feeds.firstOrNull { it.id == id } ?: return false
    if (f.requiresKey && !f.keyAvailable) return false
    return !f.installed || f.windowEnd == null || !f.windowEnd.isAfter(input.today.plusDays(REFRESH_DAYS))
}

/** MB aproximados de unas redes. */
fun sizeMb(feeds: List<FeedState>, ids: Collection<String>): Int = feeds.filter { it.id in ids }.sumOf { it.sizeMb }

/** Fecha `AAAAMMDD` del núcleo, o null si no es válida. */
fun windowEndDate(yyyymmdd: Long): LocalDate? = runCatching {
    LocalDate.of((yyyymmdd / 10_000).toInt(), (yyyymmdd / 100 % 100).toInt(), (yyyymmdd % 100).toInt())
}.getOrNull()

/** Número de reintentos de una descarga automática que falló entera por la red. */
const val MAX_SYNC_RETRIES = 5

/** Se reintenta solo si fallaron todas las redes, todas por la red, y aún quedan intentos. */
fun shouldRetry(total: Int, failed: Int, failedByNetwork: Int, attempt: Int): Boolean =
    total > 0 && failed == total && failedByNetwork == failed && attempt < MAX_SYNC_RETRIES
