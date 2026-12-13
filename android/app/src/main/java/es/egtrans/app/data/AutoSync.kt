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
    /** La fuente publicó datos no válidos: no se vuelve a bajar sola antes de este día. */
    val rejectedUntil: LocalDate? = null,
)

/** Días que se espera para volver a bajar sola una red cuya fuente publicó datos no válidos. */
const val REJECT_COOLDOWN_DAYS = 3L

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

/** Redes que se descargan primero, también con datos móviles si el usuario lo acepta: trenes y metros. */
val INITIAL_FEEDS = setOf("renfe-cercanias", "renfe-ld", "crtm-metro", "crtm-metro-ligero", "fgv-metrovalencia")


/**
 * Se actualizan las redes cuyos horarios acaban mañana o antes. Con los 3 días por
 * defecto, cada red se baja cada 2 días y no todos los días.
 */
private const val REFRESH_DAYS = 1L

/** Sin wifi, se avisa de las que acaban hoy o mañana. */
private const val NOTICE_DAYS = 1L

/** Qué descargar ahora. Función pura: el trabajo en segundo plano y la interfaz la comparten. */
fun planAutoSync(input: AutoSyncInput): AutoSyncPlan {
    val none = AutoSyncPlan(emptyList(), emptyList(), askMobileConfirmation = false, markInitialDone = false)
    if (!input.autoSync) return none
    // Las que piden la clave del NAP solo se descargan y actualizan a mano, y las
    // rechazadas esperan unos días.
    val usable = input.feeds.filter { !it.requiresKey && !coolingDown(input, it) }
    fun ends(f: FeedState, days: Long) =
        f.installed && f.windowEnd != null && !f.windowEnd.isAfter(input.today.plusDays(days))
    fun endsBy(days: Long) = usable.filter { ends(it, days) }.map { it.id }
    // Las del NAP no se actualizan solas: se avisa siempre de las que caducan (si hay clave).
    val napExpiring = input.feeds.filter { it.requiresKey && it.keyAvailable && ends(it, NOTICE_DAYS) }.map { it.id }

    if (!input.initialDone) {
        val missing = missingInitial(input)
        if (!input.unmetered && !input.userConfirmedMobile) {
            return if (missing.isEmpty()) none.copy(markInitialDone = true)
            else none.copy(askMobileConfirmation = true, expiringNotice = endsBy(NOTICE_DAYS) + napExpiring, pendingInitial = missing)
        }
        val refresh = if (input.unmetered) endsBy(REFRESH_DAYS) + missingAuto(input) else emptyList()
        return none.copy(download = (missing + refresh).distinct(), markInitialDone = true, expiringNotice = napExpiring)
    }
    return if (input.unmetered) {
        none.copy(download = (endsBy(REFRESH_DAYS) + missingAuto(input)).distinct(), expiringNotice = napExpiring)
    } else {
        none.copy(expiringNotice = endsBy(NOTICE_DAYS) + napExpiring)
    }
}

/** ¿La red se rechazó hace poco y aún no toca volver a bajarla sola? */
private fun coolingDown(input: AutoSyncInput, f: FeedState): Boolean =
    f.rejectedUntil != null && input.today.isBefore(f.rejectedUntil)

/** Redes de la descarga inicial que aún no están (sin las borradas a mano ni las que piden una clave que no hay). */
private fun missingInitial(input: AutoSyncInput): List<String> = input.feeds.filter { f ->
    (!f.requiresKey || f.keyAvailable) && !f.installed && f.id !in input.deletedByUser && f.id in INITIAL_FEEDS &&
        !coolingDown(input, f)
}.map { it.id }

/** Redes sin clave del NAP que faltan (sin las borradas a mano): se bajan solas con wifi. */
private fun missingAuto(input: AutoSyncInput): List<String> = input.feeds.filter { f ->
    !f.requiresKey && !f.installed && f.id !in input.deletedByUser && !coolingDown(input, f)
}.map { it.id }

/** La descarga inicial está completa cuando no falta ninguna de sus redes. */
fun initialComplete(input: AutoSyncInput): Boolean = missingInitial(input).isEmpty()

/**
 * ¿Sigue haciendo falta descargar [id]? Se comprueba justo antes de descargar cada red,
 * dentro del cerrojo, por si otro trabajo ya la ha bajado o el usuario la ha borrado.
 * [explicit]: red pedida a propósito («Actualizar ahora»). [manual]: el usuario ha pulsado
 * «Descargar» o «Actualizar» en la tarjeta de la red: se baja siempre que exista y, si es
 * del NAP, haya clave.
 */
fun stillWanted(input: AutoSyncInput, id: String, explicit: Boolean, manual: Boolean = false): Boolean {
    if (manual) {
        // Al pulsar «Descargar» se quita la marca de borrada: si sigue, se borró después.
        if (id in input.deletedByUser) return false
        val f = input.feeds.firstOrNull { it.id == id } ?: return false
        return !f.requiresKey || f.keyAvailable
    }
    if (!input.autoSync || id in input.deletedByUser) return false
    if (!explicit) return id in planAutoSync(input).download
    val f = input.feeds.firstOrNull { it.id == id } ?: return false
    if (f.requiresKey && !f.keyAvailable) return false
    return !f.installed || f.windowEnd == null || !f.windowEnd.isAfter(input.today.plusDays(REFRESH_DAYS))
}

/** Margen libre que se deja siempre en el móvil, en MB. */
private const val STORAGE_MARGIN_MB = 100L

/**
 * ¿Cabe una red de [sizeMb] con [freeMb] libres? Mientras se importa conviven el zip,
 * lo descomprimido y la base de datos: unas 4 veces el tamaño, más un margen.
 */
fun fitsInStorage(freeMb: Long, sizeMb: Int): Boolean = freeMb >= 4L * sizeMb + STORAGE_MARGIN_MB

/** Tiempo tras el cual un trabajo deja las redes que faltan a otro (Android lo para a los 10 min). */
const val SYNC_BUDGET_MS = 7 * 60_000L

/**
 * ¿Hay que dejar las [remaining] redes que faltan para otro trabajo? En primer plano
 * (con notificación) Android no para el trabajo a los 10 minutos.
 */
fun shouldPause(elapsedMs: Long, remaining: Int, foreground: Boolean = false): Boolean =
    !foreground && remaining > 0 && elapsedMs >= SYNC_BUDGET_MS

/** MB aproximados de unas redes. */
fun sizeMb(feeds: List<FeedState>, ids: Collection<String>): Int = feeds.filter { it.id in ids }.sumOf { it.sizeMb }

/** Fecha `AAAAMMDD` del núcleo, o null si no es válida. */
fun windowEndDate(yyyymmdd: Long): LocalDate? = runCatching {
    LocalDate.of((yyyymmdd / 10_000).toInt(), (yyyymmdd / 100 % 100).toInt(), (yyyymmdd % 100).toInt())
}.getOrNull()

/** Número de reintentos de una descarga automática que falló entera por la red. */
const val MAX_SYNC_RETRIES = 5

/**
 * Se reintenta solo si fallaron todas las redes, todas por la red, y aún quedan intentos.
 * Una descarga [manual] no: el usuario ve el error y decide si vuelve a intentarlo.
 */
fun shouldRetry(total: Int, failed: Int, failedByNetwork: Int, attempt: Int, manual: Boolean = false): Boolean =
    !manual && total > 0 && failed == total && failedByNetwork == failed && attempt < MAX_SYNC_RETRIES

/**
 * Redes sin espacio tras un trabajo que ha comprobado [checked]: las suyas se sustituyen por
 * lo que ha visto ([noSpace]); las demás se quedan como estaban.
 */
fun mergeNoSpace(previous: Set<String>, checked: Collection<String>, noSpace: Set<String>): Set<String> =
    previous - checked.toSet() + noSpace
