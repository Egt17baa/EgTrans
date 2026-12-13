package es.egtrans.app.ui.common

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import es.egtrans.app.EgTransApp
import es.egtrans.app.data.AutoSyncScheduler
import es.egtrans.app.data.SyncStatus
import es.egtrans.app.data.SyncWorker
import es.egtrans.app.data.planAutoSync
import es.egtrans.app.data.sizeMb
import es.egtrans.app.ui.lines.networkLabel
import es.egtrans.app.ui.theme.GlassCard
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/**
 * Descarga automática de horarios: al abrir la app decide si hay que hacer la descarga
 * inicial (preguntando antes si se va a usar datos móviles), y muestra su progreso y el
 * aviso de horarios que caducan sin haber tenido wifi.
 */
@Composable
fun AutoSyncBanner(app: EgTransApp, visible: Boolean) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    // Sobrevive al giro de pantalla: la pregunta solo se hace una vez por proceso.
    var askMobile by rememberSaveable { mutableStateOf(false) }
    var askMb by rememberSaveable { mutableIntStateOf(0) }
    var expiring by remember { mutableStateOf<List<String>>(emptyList()) }
    var expiringMb by remember { mutableIntStateOf(0) }
    val running by remember { AutoSyncScheduler.activeDownload(context) }.collectAsStateWithLifecycle(initialValue = null)
    val noSpace by app.settings.noSpace.collectAsStateWithLifecycle(initialValue = emptySet())

    // Al abrir la app: descarga inicial o de las redes que faltan, una vez por proceso.
    LaunchedEffect(Unit) {
        if (!AutoSyncScheduler.claimStartupCheck()) return@LaunchedEffect
        val input = runCatching { AutoSyncScheduler.input(app.repository, app.settings, AutoSyncScheduler.isUnmetered(context)) }.getOrNull() ?: return@LaunchedEffect
        if (input.initialDone || !input.autoSync) return@LaunchedEffect
        val plan = planAutoSync(input)
        when {
            plan.askMobileConfirmation && app.settings.wifiOnlyInitial.first() -> AutoSyncScheduler.runNow(context, wifiOnly = true)
            plan.askMobileConfirmation -> {
                askMb = sizeMb(input.feeds, plan.pendingInitial)
                askMobile = true
            }
            plan.download.isNotEmpty() -> AutoSyncScheduler.runNow(context, wifiOnly = false)
            plan.markInitialDone -> app.settings.setAutoInitialDone()
        }
    }
    // Aviso de horarios que caducan: se recalcula al terminar cada descarga.
    LaunchedEffect(running == null) {
        if (running != null) return@LaunchedEffect
        val input = runCatching { AutoSyncScheduler.input(app.repository, app.settings, AutoSyncScheduler.isUnmetered(context)) }.getOrNull() ?: return@LaunchedEffect
        expiring = if (input.autoSync) planAutoSync(input).expiringNotice else emptyList()
        expiringMb = sizeMb(input.feeds, expiring)
    }

    if (askMobile) {
        AlertDialog(
            onDismissRequest = {},
            title = { Text("Descargar horarios") },
            text = { Text("Se van a descargar unos ${askMb.coerceAtLeast(1)} MB de horarios con datos móviles. También puedes esperar a tener wifi.") },
            confirmButton = {
                TextButton(onClick = {
                    askMobile = false
                    scope.launch {
                        app.settings.setInitialDownloadChoice(mobileOk = true)
                        AutoSyncScheduler.runNow(context, wifiOnly = false)
                    }
                }) { Text("Ahora") }
            },
            dismissButton = {
                TextButton(onClick = {
                    askMobile = false
                    scope.launch {
                        app.settings.setInitialDownloadChoice(mobileOk = false)
                        AutoSyncScheduler.runNow(context, wifiOnly = true)
                    }
                }) { Text("Solo con wifi") }
            },
        )
    }

    if (!visible) return
    val work = running
    if (work != null) {
        val total = work.progress.getInt(SyncWorker.TOTAL, 0)
        val done = work.progress.getInt(SyncWorker.DONE, 0)
        GlassCard(Modifier.padding(horizontal = 12.dp, vertical = 4.dp)) {
            Row(Modifier.padding(start = 12.dp, end = 4.dp, top = 8.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text(
                        if (total > 0) "Descargando horarios… ${(done + 1).coerceAtMost(total)} de $total" else "Descargando horarios…",
                        style = MaterialTheme.typography.bodyMedium,
                        modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                    )
                    if (total > 0) LinearProgressIndicator(progress = { done.toFloat() / total }, modifier = Modifier.fillMaxWidth())
                    else LinearProgressIndicator(Modifier.fillMaxWidth())
                }
                TextButton(onClick = {
                    scope.launch {
                        AutoSyncScheduler.cancelDownloads(context, autoSync = app.settings.autoSync.first())
                        SyncStatus.clearAllPending()
                    }
                }) { Text("Cancelar") }
            }
        }
    } else if (noSpace.isNotEmpty()) {
        GlassCard(Modifier.padding(horizontal = 12.dp, vertical = 4.dp)) {
            Text(
                "Falta espacio en el móvil para descargar los horarios de " +
                    "${noSpace.joinToString(", ") { networkLabel(it, it) }}. Libera espacio y se descargarán solos.",
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.padding(12.dp),
            )
        }
    } else if (expiring.isNotEmpty()) {
        GlassCard(Modifier.padding(horizontal = 12.dp, vertical = 4.dp)) {
            Row(Modifier.padding(start = 12.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    "Los horarios de ${expiring.joinToString(", ") { networkLabel(it, it) }} caducan pronto",
                    style = MaterialTheme.typography.bodyMedium,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = {
                    // Solo las redes avisadas, aunque sea con datos móviles: lo ha pedido el usuario.
                    val ids = expiring
                    expiring = emptyList()
                    AutoSyncScheduler.download(context, ids, wifiOnly = false)
                }) { Text(if (expiringMb > 0) "Actualizar ahora (≈$expiringMb MB)" else "Actualizar ahora") }
            }
        }
    }
}
