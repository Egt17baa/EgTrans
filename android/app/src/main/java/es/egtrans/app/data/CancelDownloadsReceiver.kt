package es.egtrans.app.data

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import es.egtrans.app.EgTransApp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/** «Cancelar» de la notificación de descargas: lo mismo que el botón de la app. */
class CancelDownloadsReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val app = context.applicationContext as? EgTransApp ?: return
        val pending = goAsync()
        CoroutineScope(Dispatchers.Default).launch {
            try {
                AutoSyncScheduler.cancelDownloads(app, autoSync = app.settings.autoSync.first())
                SyncStatus.clearAllPending()
                SyncNotification.cancel(app)
            } finally {
                pending.finish()
            }
        }
    }
}
