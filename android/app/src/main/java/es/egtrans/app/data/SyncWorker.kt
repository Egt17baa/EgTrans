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
        feeds.forEach { if (SyncStatus.feeds.value[it] !is FeedSync.Running) SyncStatus.set(it, FeedSync.Queued) }
        val names = runCatching { app.repository.feeds().associate { it.id to it.name } }.getOrDefault(emptyMap())
        // Un trabajo que arranca con la app en segundo plano no puede pasar a primer plano
        // (Android 12+): sigue como antes, con el presupuesto de 7 minutos.
        val foreground = runCatching {
            setForeground(SyncNotification.info(applicationContext, id, null, 0, feeds.size, null, null))
        }.isSuccess
        val notifier = Notifier(names, feeds.size, foreground)

        var failed = 0
        var failedByNetwork = 0
        val noSpace = mutableSetOf<String>()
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
                val size = input.feeds.firstOrNull { it.id == id }?.sizeMb ?: 0
                if (!fitsInStorage(StatFs(applicationContext.filesDir.path).availableBytes / (1L shl 20), size)) {
                    noSpace += id
                    SyncStatus.set(id, FeedSync.Failed("No hay espacio suficiente en el móvil para esta red."))
                    continue
                }
                SyncStatus.set(id, FeedSync.Running("conectando", null))
                notifier.show(id, i, "conectando", null, force = true)
                try {
                    // Se vuelve a mirar dentro del cerrojo: otro trabajo puede haberla bajado ya, el
                    // usuario puede haberla borrado o haberse quedado sin wifi.
                    val stats = app.repository.syncFeedIf(id, onProgress = { stage, fraction ->
                        SyncStatus.set(id, FeedSync.Running(stage, fraction))
                        notifier.show(id, i, stage, fraction)
                    }) { stillWanted(now(), id, explicit = explicit != null, manual = manual) }
                    SyncStatus.clear(id)
                    if (stats != null) app.settings.setRejected(id, null)
                } catch (e: CancellationException) {
                    throw e
                } catch (e: CoreException.Cancelled) {
                    // El usuario ha cancelado: se conservan los horarios y lo descargado.
                    break
                } catch (e: Exception) {
                    // Se reintenta en la siguiente ejecución; lo que había no se borra.
                    failed++
                    SyncStatus.set(id, FeedSync.Failed(e.userMessage()))
                    if (e is CoreException.Network) failedByNetwork++
                    // La fuente publicó datos no válidos: no se vuelve a bajar sola en unos días.
                    if (e is CoreException.Data) app.settings.setRejected(id, today().toEpochDay())
                }
            }
        } finally {
            SyncStatus.clearPending()
        }
        setProgress(workDataOf(DONE to feeds.size, TOTAL to feeds.size))
        app.settings.setNoSpace(noSpace)
        // La descarga inicial se da por hecha cuando ya no falta ninguna de sus redes.
        if (explicit == null && !input.initialDone && failed == 0 && initialComplete(now())) app.settings.setAutoInitialDone()
        return if (shouldRetry(feeds.size, failed, failedByNetwork, runAttemptCount)) Result.retry() else Result.success()
    }

    /** Actualiza la notificación sin saturar al sistema: como mucho dos veces por segundo. */
    private inner class Notifier(private val names: Map<String, String>, private val total: Int, private val foreground: Boolean) {
        @Volatile private var last = 0L

        fun show(feed: String, index: Int, stage: String, fraction: Float?, force: Boolean = false) {
            if (!foreground) return
            val t = SystemClock.elapsedRealtime()
            if (!force && t - last < 500) return
            last = t
            runCatching { SyncNotification.update(applicationContext, id, names[feed] ?: feed, index, total, stage, fraction) }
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
