package es.egtrans.app

import android.app.Application
import es.egtrans.app.data.Repository
import es.egtrans.app.data.SettingsStore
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
    }
}
