package es.egtrans.app.data

import android.content.Context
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
        val manual = inputData.getBoolean(MANUAL, false)
        val explicit = inputData.getStringArray(FEEDS)?.toList()
        val input = AutoSyncScheduler.input(app.repository, app.settings, manual || AutoSyncScheduler.isUnmetered(applicationContext))
        if (!input.autoSync) return Result.success()
        val plan = planAutoSync(input)
        val feeds = explicit?.filter { id -> input.feeds.any { it.id == id && (!it.requiresKey || it.keyAvailable) } } ?: plan.download
        val initial = explicit == null && plan.markInitialDone

        var failed = 0
        var failedByNetwork = 0
        feeds.forEachIndexed { i, id ->
            setProgress(workDataOf(DONE to i, TOTAL to feeds.size))
            try {
                app.repository.syncFeed(id) { _, _ -> }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                // Se reintenta en la siguiente ejecución; lo que había no se borra.
                failed++
                if (e is CoreException.Network) failedByNetwork++
            }
        }
        setProgress(workDataOf(DONE to feeds.size, TOTAL to feeds.size))
        // La descarga inicial se da por hecha cuando ha ido bien entera.
        if (initial && failed == 0) app.settings.setAutoInitialDone()
        return if (feeds.isNotEmpty() && failed == feeds.size && failedByNetwork == failed) Result.retry() else Result.success()
    }

    companion object {
        const val MANUAL = "manual"
        const val FEEDS = "redes"
        const val DONE = "hechas"
        const val TOTAL = "total"
    }
}
