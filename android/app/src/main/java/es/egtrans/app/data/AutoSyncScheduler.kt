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
import androidx.work.WorkInfo
import androidx.work.WorkManager
import androidx.work.workDataOf
import java.time.LocalDate
import java.time.ZoneId
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first

/** Programa la descarga inicial y la actualización diaria de horarios con WorkManager. */
object AutoSyncScheduler {
    const val PERIODIC = "actualizar-horarios"
    const val NOW = "descarga-horarios"
    const val FEEDS = "descarga-red"
    const val CONTINUE = "continuar-horarios"

    private val startupChecked = java.util.concurrent.atomic.AtomicBoolean(false)

    /**
     * Verdadero solo la primera vez en cada proceso: la descarga del arranque se decide una
     * vez, para no relanzarla en bucle cuando una red falla con la app abierta.
     */
    fun claimStartupCheck(): Boolean = startupChecked.compareAndSet(false, true)

    /** Trabajo diario, solo con wifi y batería suficiente. [delayHours]: no antes de esas horas. */
    fun schedulePeriodic(context: Context, delayHours: Long = 0) {
        val request = PeriodicWorkRequestBuilder<SyncWorker>(1, TimeUnit.DAYS)
            .setInitialDelay(delayHours, TimeUnit.HOURS)
            .setConstraints(
                Constraints.Builder().setRequiredNetworkType(NetworkType.UNMETERED)
                    .setRequiresBatteryNotLow(true).setRequiresStorageNotLow(true).build(),
            )
            .build()
        WorkManager.getInstance(context).enqueueUniquePeriodicWork(PERIODIC, ExistingPeriodicWorkPolicy.KEEP, request)
    }

    /**
     * Al apagar la descarga automática: se quitan la diaria y las automáticas, pero no las
     * que el usuario ha pedido a mano ([FEEDS]).
     */
    fun cancelAll(context: Context) {
        WorkManager.getInstance(context).apply {
            cancelUniqueWork(PERIODIC)
            cancelUniqueWork(NOW)
            cancelUniqueWork(CONTINUE)
        }
    }

    /** Descarga ahora lo que diga el plan. [wifiOnly] espera a una red sin medir. */
    fun runNow(context: Context, wifiOnly: Boolean) {
        WorkManager.getInstance(context).enqueueUniqueWork(NOW, ExistingWorkPolicy.KEEP, planned(wifiOnly))
    }

    /** Sigue con las redes que un trabajo no pudo bajar a tiempo (detrás del que haya en curso). */
    fun continueLater(context: Context, wifiOnly: Boolean) {
        WorkManager.getInstance(context).enqueueUniqueWork(CONTINUE, ExistingWorkPolicy.APPEND_OR_REPLACE, planned(wifiOnly))
    }

    /** Trabajo que baja lo que diga el plan, sin batería ni espacio bajos. */
    private fun planned(wifiOnly: Boolean) = OneTimeWorkRequestBuilder<SyncWorker>()
        .setConstraints(
            Constraints.Builder().setRequiredNetworkType(network(wifiOnly))
                .setRequiresBatteryNotLow(true).setRequiresStorageNotLow(true).build(),
        )
        .build()

    /**
     * Descarga unas redes concretas: las que caducan al pulsar «Actualizar ahora» o, con
     * [manual], la que el usuario descarga o actualiza en su tarjeta (aunque esté al día o
     * la descarga automática esté apagada). [wifiOnly] espera a una red sin medir.
     */
    fun download(context: Context, feeds: List<String>, wifiOnly: Boolean, manual: Boolean = false) {
        val request = OneTimeWorkRequestBuilder<SyncWorker>()
            // La manual no espera a «almacenamiento bajo»: se queda sin explicación en la cola.
            // Cada red se comprueba antes con fitsInStorage y, si no cabe, se avisa.
            .setConstraints(
                Constraints.Builder().setRequiredNetworkType(network(wifiOnly)).apply { if (!manual) setRequiresStorageNotLow(true) }.build(),
            )
            .setInputData(workDataOf(SyncWorker.FEEDS to feeds.toTypedArray(), SyncWorker.MANUAL to manual))
            .build()
        WorkManager.getInstance(context).enqueueUniqueWork(FEEDS, ExistingWorkPolicy.APPEND_OR_REPLACE, request)
    }

    /**
     * Cancela las descargas en curso y las que esperan (manuales y automáticas). La diaria
     * sigue programada para mañana; los horarios que había se conservan.
     */
    suspend fun cancelDownloads(context: Context, autoSync: Boolean) {
        val wm = WorkManager.getInstance(context)
        wm.cancelUniqueWork(NOW)
        wm.cancelUniqueWork(FEEDS)
        wm.cancelUniqueWork(CONTINUE)
        // La diaria solo se toca si está descargando ahora: se para y se vuelve a programar
        // para dentro de un día, para que no empiece otra vez enseguida.
        val dailyRunning = wm.getWorkInfosForUniqueWorkFlow(PERIODIC).first().any { it.state == WorkInfo.State.RUNNING }
        if (dailyRunning) {
            wm.cancelUniqueWork(PERIODIC)
            if (autoSync) schedulePeriodic(context, delayHours = 24)
        }
    }

    /** La descarga automática que se está ejecutando ahora (inicial, de redes o diaria), o null. */
    fun activeDownload(context: Context): Flow<WorkInfo?> {
        val wm = WorkManager.getInstance(context)
        return combine(
            wm.getWorkInfosForUniqueWorkFlow(NOW),
            wm.getWorkInfosForUniqueWorkFlow(FEEDS),
            wm.getWorkInfosForUniqueWorkFlow(PERIODIC),
            wm.getWorkInfosForUniqueWorkFlow(CONTINUE),
        ) { a, b, c, d -> (a + b + c + d).firstOrNull { it.state == WorkInfo.State.RUNNING } }
    }

    private fun network(wifiOnly: Boolean) = if (wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED

    /** ¿Red sin medir (wifi)? */
    fun isUnmetered(context: Context): Boolean {
        val cm = context.getSystemService(ConnectivityManager::class.java) ?: return false
        val caps = cm.getNetworkCapabilities(cm.activeNetwork) ?: return false
        return caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
    }

    /** Estado actual para [planAutoSync]. */
    suspend fun input(repo: Repository, settings: SettingsStore, unmetered: Boolean): AutoSyncInput {
        val hasNap = settings.hasNapKey.first()
        val rejected = settings.rejected.first()
        val feeds = repo.feeds().map { f ->
            FeedState(
                id = f.id,
                installed = f.installed,
                windowEnd = if (f.installed) repo.feedWindowEnd(f.id)?.let(::windowEndDate) else null,
                requiresKey = f.requiresNapKey,
                keyAvailable = !f.requiresNapKey || hasNap,
                sizeMb = f.approxSizeMb.toInt(),
                rejectedUntil = rejected[f.id]?.let { LocalDate.ofEpochDay(it + REJECT_COOLDOWN_DAYS) },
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
