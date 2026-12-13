package es.egtrans.app.data

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/** Estado de la descarga de una red, para la pantalla Datos. */
sealed interface FeedSync {
    /** En cola: el trabajo aún no ha llegado a esta red. */
    data object Queued : FeedSync

    data class Running(val stage: String, val fraction: Float?) : FeedSync

    data class Failed(val message: String) : FeedSync
}

/**
 * Estado de las descargas en este proceso. Lo actualiza [SyncWorker] y lo leen las
 * pantallas; si Android cierra la app, se pierde y no importa.
 */
object SyncStatus {
    private val state = MutableStateFlow<Map<String, FeedSync>>(emptyMap())
    val feeds: StateFlow<Map<String, FeedSync>> = state.asStateFlow()

    fun set(feedId: String, status: FeedSync) = state.update { it + (feedId to status) }

    fun clear(feedId: String) = state.update { it - feedId }

    /** Quita las que estaban en cola o descargando (al cancelar). */
    fun clearPending() = state.update { m -> m.filterValues { it is FeedSync.Failed } }
}
