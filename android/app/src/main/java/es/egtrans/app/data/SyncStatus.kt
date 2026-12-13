package es.egtrans.app.data

import java.util.UUID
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
 * pantallas; si Android cierra la app, se pierde y no importa. Cada entrada recuerda qué
 * trabajo la puso, para que al acabar uno no borre lo que muestra otro.
 */
object SyncStatus {
    private val state = MutableStateFlow<Map<String, FeedSync>>(emptyMap())
    val feeds: StateFlow<Map<String, FeedSync>> = state.asStateFlow()

    /** Trabajo que puso cada entrada; se cambia junto con [state], dentro de `synchronized`. */
    private val owners = mutableMapOf<String, UUID?>()

    fun set(feedId: String, status: FeedSync, owner: UUID? = null) = synchronized(this) {
        owners[feedId] = owner
        state.update { it + (feedId to status) }
    }

    fun clear(feedId: String) = synchronized(this) {
        owners.remove(feedId)
        state.update { it - feedId }
    }

    /** Quita las redes en cola o descargando que puso el trabajo [owner] (al terminar). */
    fun clearPending(owner: UUID) = synchronized(this) {
        state.update { m -> m.filter { (id, s) -> s is FeedSync.Failed || owners[id] != owner } }
        owners.keys.retainAll(state.value.keys)
    }

    /** Quita todas las redes en cola o descargando (al cancelar las descargas). */
    fun clearAllPending() = synchronized(this) {
        state.update { m -> m.filterValues { it is FeedSync.Failed } }
        owners.keys.retainAll(state.value.keys)
    }
}
