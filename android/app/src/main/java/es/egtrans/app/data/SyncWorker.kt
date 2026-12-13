package es.egtrans.app.data

import android.content.Context
import android.os.StatFs
import android.os.SystemClock
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import es.egtrans.app.EgTransApp
import java.time.LocalDate
import java.time.ZoneId
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.currentCoroutineContext
import uniffi.egtrans_core.CoreException

/**
 * Descarga las redes que diga [planAutoSync] (o las pedidas), una a una. Si Android lo
 * deja, pasa a primer plano con una notificación de progreso que permite cancelar: así
 * sigue aunque el usuario salga de la app y no la para el límite de 10 minutos.
 */
class SyncWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val app = applicationContext as EgTransApp
        val explicit = inputData.getStringArray(FEEDS)?.toList()
        val manual = inputData.getBoolean(MANUAL, false)
        suspend fun now() = AutoSyncScheduler.input(app.repository, app.settings, AutoSyncScheduler.isUnmetered(applicationContext))
        val input = now()
        // La descarga manual se hace aunque la automática esté apagada.
        if (!manual && !input.autoSync) return Result.success()
        val feeds = explicit ?: planAutoSync(input).download
        if (feeds.isEmpty()) return Result.success()
        feeds.forEach { if (SyncStatus.feeds.value[it] !is FeedSync.Running) SyncStatus.set(it, FeedSync.Queued, id) }
        val names = runCatching { app.repository.feeds().associate { it.id to it.name } }.getOrDefault(emptyMap())
        // Solo las descargas que pide el usuario pasan a primer plano, con su notificación. Si
        // arranca con la app en segundo plano, Android no lo deja (12+): sigue como antes, con
        // el presupuesto de 7 minutos.
        val foreground = explicit != null && try {
            setForeground(SyncNotification.info(applicationContext, null, 0, feeds.size, null, null))
            true
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            false
        }
        val notifier = Notifier(names, feeds.size, foreground)

        var failed = 0
        var failedByNetwork = 0
        val noSpace = mutableSetOf<String>()
        val checked = mutableListOf<String>()
        val start = SystemClock.elapsedRealtime()
        try {
            for ((i, id) in feeds.withIndex()) {
                if (isStopped) break
                // Android para el trabajo a los 10 minutos: lo que falta sigue en otro trabajo.
                if (shouldPause(SystemClock.elapsedRealtime() - start, feeds.size - i, foreground)) {
                    val wifi = AutoSyncScheduler.isUnmetered(applicationContext)
                    if (explicit != null) AutoSyncScheduler.download(applicationContext, feeds.drop(i), wifiOnly = wifi, manual = manual)
                    else AutoSyncScheduler.continueLater(applicationContext, wifiOnly = wifi)
                    break
                }
                setProgress(workDataOf(DONE to i, TOTAL to feeds.size))
                checked += id
                val size = input.feeds.firstOrNull { it.id == id }?.sizeMb ?: 0
                if (!fitsInStorage(StatFs(applicationContext.filesDir.path).availableBytes / (1L shl 20), size)) {
                    noSpace += id
                    SyncStatus.set(id, FeedSync.Failed("No hay espacio suficiente en el móvil para esta red."), this.id)
                    continue
                }
                try {
                    // Se vuelve a mirar dentro del cerrojo: otro trabajo puede haberla bajado ya, el
                    // usuario puede haberla borrado o haberse quedado sin wifi.
                    val stats = app.repository.syncFeedIf(id, onProgress = { stage, fraction ->
                        // Tras cancelar, el núcleo aún avisa hasta que se para: ya no se muestra nada.
                        if (!isStopped) notifier.show(id, i, stage, fraction)
                    }) { stillWanted(now(), id, explicit = explicit != null, manual = manual) }
                    if (stats == null && manual && !isStopped) {
                        // Pedida a mano pero no se ha bajado: no se queda en silencio.
                        SyncStatus.set(id, FeedSync.Failed("No se ha descargado: falta la clave del NAP o la red se ha borrado."), this.id)
                    } else {
                        SyncStatus.clear(id)
                    }
                    if (stats != null) app.settings.setRejected(id, null)
                } catch (e: CancellationException) {
                    throw e
                } catch (e: CoreException.Cancelled) {
                    // El usuario ha cancelado: se conservan los horarios y lo descargado.
                    break
                } catch (e: Exception) {
                    // Un error justo al cancelar no se muestra como fallo.
                    currentCoroutineContext().ensureActive()
                    if (isStopped) break
                    // Se reintenta en la siguiente ejecución; lo que había no se borra.
                    failed++
                    SyncStatus.set(id, FeedSync.Failed(e.userMessage()), this.id)
                    if (e is CoreException.Network) failedByNetwork++
                    // La fuente publicó datos no válidos: no se vuelve a bajar sola en unos días.
                    if (e is CoreException.Data) app.settings.setRejected(id, today().toEpochDay())
                }
            }
        } finally {
            SyncStatus.clearPending(id)
            // WorkManager quita la notificación al cancelar; por si el núcleo la volvió a poner.
            if (isStopped && foreground) runCatching { SyncNotification.cancel(applicationContext) }
        }
        setProgress(workDataOf(DONE to feeds.size, TOTAL to feeds.size))
        app.settings.setNoSpace(mergeNoSpace(app.settings.noSpace.first(), checked, noSpace))
        // La descarga inicial se da por hecha cuando ya no falta ninguna de sus redes.
        if (explicit == null && !input.initialDone && failed == 0 && initialComplete(now())) app.settings.setAutoInitialDone()
        return if (shouldRetry(feeds.size, failed, failedByNetwork, runAttemptCount, manual)) Result.retry() else Result.success()
    }

    /**
     * Muestra el progreso en la pantalla Datos y, en primer plano, en la notificación. Sin
     * saturar: solo al cambiar de fase o de porcentaje, y como mucho dos veces por segundo.
     */
    private inner class Notifier(private val names: Map<String, String>, private val total: Int, private val foreground: Boolean) {
        @Volatile private var last = 0L
        @Volatile private var lastKey = ""

        fun show(feed: String, index: Int, stage: String, fraction: Float?) {
            val key = "$feed|$stage|${fraction?.let { (it * 100).toInt() }}"
            val t = SystemClock.elapsedRealtime()
            val newStage = !lastKey.startsWith("$feed|$stage|")
            if (key == lastKey || (!newStage && t - last < 500)) return
            last = t
            lastKey = key
            if (isStopped) return
            SyncStatus.set(feed, FeedSync.Running(stage, fraction), id)
            if (foreground) runCatching { SyncNotification.update(applicationContext, names[feed] ?: feed, index, total, stage, fraction) }
        }
    }

    companion object {
        const val FEEDS = "redes"
        const val MANUAL = "manual"
        const val DONE = "hechas"
        const val TOTAL = "total"

        private fun today(): LocalDate = LocalDate.now(ZoneId.of("Europe/Madrid"))
    }
}
