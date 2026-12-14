package es.egtrans.app.ui.live

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.filled.Map
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import es.egtrans.app.data.Repository
import es.egtrans.app.data.userMessage
import es.egtrans.app.ui.common.DelayText
import es.egtrans.app.ui.common.EmptyState
import es.egtrans.app.ui.common.LineBadge
import es.egtrans.app.ui.common.hhmm
import es.egtrans.app.ui.text.normalizeForSearch
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.egtrans_core.LiveTrain
import uniffi.egtrans_core.RailNetwork
import uniffi.egtrans_core.ServiceAlert
import es.egtrans.app.ui.theme.glassRow

private const val REFRESH_MS = 20_000L

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LiveScreen(repo: Repository, onOpenTrip: (String, String) -> Unit, onGoToData: () -> Unit) {
    var tab by rememberSaveable { mutableStateOf(0) }
    var showMap by rememberSaveable { mutableStateOf(false) }
    var filter by rememberSaveable { mutableStateOf("") }
    var trains by remember { mutableStateOf<List<LiveTrain>>(emptyList()) }
    var alerts by remember { mutableStateOf<List<ServiceAlert>>(emptyList()) }
    var error by remember { mutableStateOf<String?>(null) }
    var loading by remember { mutableStateOf(false) }
    var updated by remember { mutableStateOf<Long?>(null) }
    val scope = rememberCoroutineScope()
    val network = if (tab == 1) RailNetwork.LARGA_DISTANCIA else RailNetwork.CERCANIAS

    suspend fun load(force: Boolean) {
        loading = true
        runCatching { repo.liveTrains(network, force) }
            .onSuccess { trains = it; error = null; updated = System.currentTimeMillis() / 1000 }
            .onFailure { error = it.userMessage() }
        if (network == RailNetwork.CERCANIAS) alerts = runCatching { repo.alerts(network) }.getOrDefault(emptyList())
        loading = false
    }

    LaunchedEffect(network) {
        trains = emptyList()
        alerts = emptyList()
        while (true) {
            load(force = false)
            delay(REFRESH_MS)
        }
    }

    val shown = remember(trains, filter) {
        val q = normalizeForSearch(filter)
        if (q.isEmpty()) trains else trains.filter {
            normalizeForSearch(listOfNotNull(it.line, it.trainNumber, it.origin, it.destination, it.stopName).joinToString(" ")).contains(q)
        }
    }

    Column(Modifier.fillMaxSize()) {
        TopAppBar(
            title = { Text("Trenes en directo") },
            actions = {
                IconButton(onClick = { showMap = !showMap }) {
                    if (showMap) Icon(Icons.AutoMirrored.Filled.List, "Ver lista") else Icon(Icons.Filled.Map, "Ver mapa")
                }
            },
        )
        PrimaryTabRow(selectedTabIndex = tab) {
            Tab(selected = tab == 0, onClick = { tab = 0 }, text = { Text("Cercanías") })
            Tab(selected = tab == 1, onClick = { tab = 1 }, text = { Text("AVE / Larga dist.") })
            Tab(selected = tab == 2, onClick = { tab = 2 }, text = { Text("Avisos (${alerts.size})") })
        }
        if (loading) LinearProgressIndicator(Modifier.fillMaxWidth()) else HorizontalDivider()
        error?.let { Text(it, color = MaterialTheme.colorScheme.error, modifier = Modifier.padding(12.dp)) }

        when {
            tab == 2 -> AlertList(alerts)
            showMap -> TrainMap(shown, onTrainClick = { t -> if (t.hasSchedule) onOpenTrip(feedFor(t.network), t.tripId) })
            else -> {
                OutlinedTextField(
                    value = filter,
                    onValueChange = { filter = it },
                    leadingIcon = { Icon(Icons.Filled.Search, null) },
                    placeholder = { Text("Filtrar por línea, nº de tren o estación") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
                )
                Text(
                    "${shown.size} trenes circulando" + (updated?.let { " · actualizado ${hhmm(it)}" } ?: "") +
                        " · Origen de los datos: Renfe Operadora",
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(horizontal = 16.dp),
                )
                if (trains.isNotEmpty() && trains.none { it.hasSchedule }) {
                    Text(
                        "Descarga los horarios en «Datos» para ver origen, destino y recorrido.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.tertiary,
                        modifier = Modifier.glassRow().clickable(onClick = onGoToData).padding(16.dp, 4.dp),
                    )
                }
                PullToRefreshBox(isRefreshing = loading, onRefresh = { scope.launch { load(force = true) } }) {
                    if (shown.isEmpty() && !loading) {
                        val (title, text) = noTrainsMessage(
                            error = error != null,
                            anyTrain = trains.isNotEmpty(),
                            hour = java.time.LocalTime.now(java.time.ZoneId.of("Europe/Madrid")).hour,
                        )
                        EmptyState(title, text)
                    } else {
                        LazyColumn(Modifier.fillMaxSize()) {
                            items(shown, key = { it.tripId }) { t ->
                                TrainRow(t) { if (t.hasSchedule) onOpenTrip(feedFor(t.network), t.tripId) }
                            }
                        }
                    }
                }
            }
        }
    }
}

fun feedFor(n: RailNetwork) = if (n == RailNetwork.CERCANIAS) "renfe-cercanias" else "renfe-ld"

private fun statusText(t: LiveTrain): String {
    val stop = t.stopName ?: t.stopId ?: return "En circulación"
    return when (t.status) {
        "STOPPED_AT" -> "En $stop"
        "INCOMING_AT" -> "Llegando a $stop"
        else -> "Hacia $stop"
    } + (t.platform?.let { " · vía $it" } ?: "")
}

@Composable
private fun TrainRow(t: LiveTrain, onClick: () -> Unit) {
    ListItem(
        modifier = Modifier.glassRow().clickable(onClick = onClick),
        leadingContent = { LineBadge(t.line, t.color, t.textColor) },
        headlineContent = {
            Text(
                listOfNotNull(t.origin, t.destination).joinToString(" → ").ifEmpty { "Tren ${t.trainNumber ?: ""}" },
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        },
        supportingContent = {
            Column {
                Text(statusText(t), maxLines = 1, overflow = TextOverflow.Ellipsis)
                t.trainNumber?.let { Text("Tren $it", style = MaterialTheme.typography.labelSmall) }
            }
        },
        trailingContent = { DelayText(t.delaySecs) },
    )
}

@Composable
private fun AlertList(alerts: List<ServiceAlert>) {
    if (alerts.isEmpty()) {
        EmptyState("Sin avisos", "No hay incidencias publicadas ahora mismo.")
        return
    }
    LazyColumn(Modifier.fillMaxSize()) {
        items(alerts, key = { it.id }) { a ->
            ListItem(
                modifier = Modifier.glassRow(),
                leadingContent = { Icon(Icons.Filled.Warning, null, tint = MaterialTheme.colorScheme.error) },
                headlineContent = { Text(a.header ?: a.description ?: "Aviso") },
                supportingContent = {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        if (a.header != null && a.description != null) Text(a.description!!)
                        a.start?.let { Text("desde ${hhmm(it)}", style = MaterialTheme.typography.labelSmall) }
                    }
                },
            )
        }
    }
}
