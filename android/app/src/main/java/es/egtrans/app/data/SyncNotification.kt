package es.egtrans.app.data

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.content.Context
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import androidx.core.content.ContextCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.NotificationCompat
import androidx.work.ForegroundInfo
import androidx.work.WorkManager
import java.util.UUID

/** Notificación de las descargas de horarios, con la que el trabajo pasa a primer plano. */
object SyncNotification {
    private const val CHANNEL = "descargas"
    private const val ID = 1001

    private fun channel(context: Context) {
        val nm = context.getSystemService(NotificationManager::class.java) ?: return
        if (nm.getNotificationChannel(CHANNEL) != null) return
        nm.createNotificationChannel(
            NotificationChannel(CHANNEL, "Descargas de horarios", NotificationManager.IMPORTANCE_LOW).apply {
                description = "Progreso de las descargas de horarios, con un botón para cancelarlas."
                setShowBadge(false)
            },
        )
    }

    /**
     * [feed]: nombre de la red que se está bajando; [index] y [total]: posición en la cola;
     * [stage] y [fraction]: fase y progreso dentro de la red.
     */
    fun info(context: Context, workId: UUID, feed: String?, index: Int, total: Int, stage: String?, fraction: Float?): ForegroundInfo =
        ForegroundInfo(ID, build(context, workId, feed, index, total, stage, fraction), ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)

    /** Actualiza la notificación ya mostrada (si el usuario permite las notificaciones). */
    fun update(context: Context, workId: UUID, feed: String?, index: Int, total: Int, stage: String?, fraction: Float?) {
        if (ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return
        NotificationManagerCompat.from(context).notify(ID, build(context, workId, feed, index, total, stage, fraction))
    }

    private fun build(context: Context, workId: UUID, feed: String?, index: Int, total: Int, stage: String?, fraction: Float?): Notification {
        channel(context)
        val title = when {
            feed == null -> "Descargando horarios"
            total > 1 -> "Descargando $feed (${index + 1} de $total)"
            else -> "Descargando $feed"
        }
        val n: Notification = NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setContentTitle(title)
            .setContentText(stage?.replaceFirstChar { it.uppercase() })
            .setProgress(100, ((fraction ?: 0f) * 100).toInt(), fraction == null)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setSilent(true)
            .setCategory(NotificationCompat.CATEGORY_PROGRESS)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .addAction(0, "Cancelar", WorkManager.getInstance(context).createCancelPendingIntent(workId))
            .build()
        return n
    }
}
