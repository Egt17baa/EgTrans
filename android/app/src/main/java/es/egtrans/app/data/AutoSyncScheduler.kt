package es.egtrans.app.data

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.workDataOf
import java.time.LocalDate
import java.time.ZoneId
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.flow.first

/** Programa la descarga inicial y la actualización diaria de horarios con WorkManager. */
object AutoSyncScheduler {
    const val PERIODIC = "actualizar-horarios"
    const val NOW = "descarga-horarios"
    const val FEEDS = "descarga-red"

    private val startupChecked = java.util.concurrent.atomic.AtomicBoolean(false)

    /**
     * Verdadero solo la primera vez en cada proceso: la descarga del arranque se decide una
     * vez, para no relanzarla en bucle cuando una red falla con la app abierta.
     */
    fun claimStartupCheck(): Boolean = startupChecked.compareAndSet(false, true)

    /** Trabajo diario, solo con wifi y batería suficiente. */
    fun schedulePeriodic(context: Context) {
        val request = PeriodicWorkRequestBuilder<SyncWorker>(1, TimeUnit.DAYS)
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.UNMETERED).setRequiresBatteryNotLow(true).build())
            .build()
        WorkManager.getInstance(context).enqueueUniquePeriodicWork(PERIODIC, ExistingPeriodicWorkPolicy.KEEP, request)
    }

    fun cancelAll(context: Context) {
        WorkManager.getInstance(context).apply {
            cancelUniqueWork(PERIODIC)
            cancelUniqueWork(NOW)
            cancelUniqueWork(FEEDS)
        }
    }

    /**
     * Descarga ahora lo que diga el plan. [wifiOnly] espera a una red sin medir; [manual]
     * (botón «Actualizar ahora») trata la red como wifi aunque sean datos móviles.
     */
    fun runNow(context: Context, wifiOnly: Boolean, manual: Boolean = false) {
        val request = OneTimeWorkRequestBuilder<SyncWorker>()
            .setConstraints(Constraints.Builder().setRequiredNetworkType(if (wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED).build())
            .setInputData(workDataOf(SyncWorker.MANUAL to manual))
            .build()
        WorkManager.getInstance(context).enqueueUniqueWork(NOW, ExistingWorkPolicy.KEEP, request)
    }

    /** Descarga unas redes concretas (p. ej. el Metro de Barcelona al comprobar las claves). */
    fun download(context: Context, feeds: List<String>) {
        val request = OneTimeWorkRequestBuilder<SyncWorker>()
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
            .setInputData(workDataOf(SyncWorker.FEEDS to feeds.toTypedArray()))
            .build()
        WorkManager.getInstance(context).enqueueUniqueWork(FEEDS, ExistingWorkPolicy.APPEND_OR_REPLACE, request)
    }

    /** ¿Red sin medir (wifi)? */
    fun isUnmetered(context: Context): Boolean {
        val cm = context.getSystemService(ConnectivityManager::class.java) ?: return false
        val caps = cm.getNetworkCapabilities(cm.activeNetwork) ?: return false
        return caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
    }

    /** Estado actual para [planAutoSync]. */
    suspend fun input(repo: Repository, settings: SettingsStore, unmetered: Boolean): AutoSyncInput {
        val hasNap = settings.hasNapKey.first()
        val hasTmb = settings.hasTmbCredentials.first()
        val feeds = repo.feeds().map { f ->
            FeedState(
                id = f.id,
                installed = f.installed,
                windowEnd = if (f.installed) repo.feedWindowEnd(f.id)?.let(::windowEndDate) else null,
                requiresKey = f.requiresNapKey || f.requiresTmbKey,
                keyAvailable = (!f.requiresNapKey || hasNap) && (!f.requiresTmbKey || hasTmb),
            )
        }
        return AutoSyncInput(
            today = LocalDate.now(ZoneId.of("Europe/Madrid")),
            autoSync = settings.autoSync.first(),
            initialDone = settings.autoInitialDone.first(),
            deletedByUser = settings.deletedByUser.first(),
            unmetered = unmetered,
            userConfirmedMobile = settings.mobileDownloadOk.first(),
            feeds = feeds,
        )
    }
}
