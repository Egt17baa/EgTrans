package es.egtrans.app.data

import android.content.Context
import android.os.StatFs
import android.os.SystemClock
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import es.egtrans.app.EgTransApp
import kotlinx.coroutines.CancellationException
import uniffi.egtrans_core.CoreException

/** Descarga en segundo plano las redes que diga [planAutoSync], una a una. */
class SyncWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val app = applicationContext as EgTransApp
        val explicit = inputData.getStringArray(FEEDS)?.toList()
        suspend fun now() = AutoSyncScheduler.input(app.repository, app.settings, AutoSyncScheduler.isUnmetered(applicationContext))
        val input = now()
        if (!input.autoSync) return Result.success()
        val feeds = explicit ?: planAutoSync(input).download
        val initial = explicit == null && !input.initialDone

        var failed = 0
        var failedByNetwork = 0
        val noSpace = mutableSetOf<String>()
        val start = SystemClock.elapsedRealtime()
        for ((i, id) in feeds.withIndex()) {
            if (isStopped) break
            // Android para el trabajo a los 10 minutos: lo que falta sigue en otro trabajo.
            if (shouldPause(SystemClock.elapsedRealtime() - start, feeds.size - i)) {
                val wifi = AutoSyncScheduler.isUnmetered(applicationContext)
                if (explicit != null) AutoSyncScheduler.download(applicationContext, feeds.drop(i), wifiOnly = wifi)
                else AutoSyncScheduler.continueLater(applicationContext, wifiOnly = wifi)
                break
            }
            setProgress(workDataOf(DONE to i, TOTAL to feeds.size))
            val size = input.feeds.firstOrNull { it.id == id }?.sizeMb ?: 0
            if (!fitsInStorage(StatFs(applicationContext.filesDir.path).availableBytes / (1L shl 20), size)) {
                noSpace += id
                continue
            }
            try {
                // Se vuelve a mirar dentro del cerrojo: otro trabajo puede haberla bajado ya, el
                // usuario puede haberla borrado o haberse quedado sin wifi.
                app.repository.syncFeedIf(id) { stillWanted(now(), id, explicit = explicit != null) }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                // Se reintenta en la siguiente ejecución; lo que había no se borra.
                failed++
                if (e is CoreException.Network) failedByNetwork++
            }
        }
        setProgress(workDataOf(DONE to feeds.size, TOTAL to feeds.size))
        app.settings.setNoSpace(noSpace)
        // La descarga inicial se da por hecha cuando ya no falta ninguna de sus redes.
        if (initial && failed == 0 && initialComplete(now())) app.settings.setAutoInitialDone()
        return if (shouldRetry(feeds.size, failed, failedByNetwork, runAttemptCount)) Result.retry() else Result.success()
    }

    companion object {
        const val FEEDS = "redes"
        const val DONE = "hechas"
        const val TOTAL = "total"
    }
}
