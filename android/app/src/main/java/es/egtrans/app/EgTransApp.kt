package es.egtrans.app

import android.app.Application
import es.egtrans.app.data.AutoSyncScheduler
import es.egtrans.app.data.Repository
import es.egtrans.app.data.SettingsStore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import org.maplibre.android.MapLibre

class EgTransApp : Application() {
    lateinit var settings: SettingsStore
        private set
    lateinit var repository: Repository
        private set

    override fun onCreate() {
        super.onCreate()
        MapLibre.getInstance(this)
        settings = SettingsStore(this)
        repository = Repository(filesDir.absolutePath, settings)
        // Actualización diaria con wifi, si el usuario no la ha desactivado.
        CoroutineScope(SupervisorJob() + Dispatchers.Default).launch {
            if (runCatching { settings.autoSync.first() }.getOrDefault(true)) AutoSyncScheduler.schedulePeriodic(this@EgTransApp)
        }
    }
}
