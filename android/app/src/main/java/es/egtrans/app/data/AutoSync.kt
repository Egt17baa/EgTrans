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
)

/** Redes que se descargan solas la primera vez: trenes y metros (unos 25 MB). */
val INITIAL_FEEDS = setOf("renfe-cercanias", "renfe-ld", "crtm-metro", "crtm-metro-ligero", "fgv-metrovalencia")

/** Metro de Barcelona: también la primera vez, pero solo con las claves de TMB del usuario. */
const val TMB_FEED = "tmb-metro"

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
        val missing = usable.filter { f ->
            !f.installed && f.id !in input.deletedByUser && (f.id in INITIAL_FEEDS || f.id == TMB_FEED)
        }.map { it.id }
        if (!input.unmetered && !input.userConfirmedMobile) {
            return if (missing.isEmpty()) none.copy(markInitialDone = true)
            else none.copy(askMobileConfirmation = true, expiringNotice = endsBy(NOTICE_DAYS))
        }
        val refresh = if (input.unmetered) endsBy(REFRESH_DAYS) else emptyList()
        return none.copy(download = (missing + refresh).distinct(), markInitialDone = true)
    }
    return if (input.unmetered) none.copy(download = endsBy(REFRESH_DAYS)) else none.copy(expiringNotice = endsBy(NOTICE_DAYS))
}

/** Fecha `AAAAMMDD` del núcleo, o null si no es válida. */
fun windowEndDate(yyyymmdd: Long): LocalDate? = runCatching {
    LocalDate.of((yyyymmdd / 10_000).toInt(), (yyyymmdd / 100 % 100).toInt(), (yyyymmdd % 100).toInt())
}.getOrNull()
