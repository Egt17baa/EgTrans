package es.egtrans.app.ui.trip

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import es.egtrans.app.ui.theme.Punctuality
import es.egtrans.app.data.Repository
import es.egtrans.app.data.userMessage
import es.egtrans.app.ui.common.DelayText
import es.egtrans.app.ui.common.LineBadge
import es.egtrans.app.ui.common.MapPoint
import es.egtrans.app.ui.common.RailMap
import es.egtrans.app.ui.common.hhmm
import es.egtrans.app.ui.common.parseColor
import kotlinx.coroutines.delay
import uniffi.egtrans_core.StopStatus
import uniffi.egtrans_core.TripDetails
import uniffi.egtrans_core.TripStop

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TripScreen(
    repo: Repository,
    feedId: String,
    tripId: String,
    serviceDate: Long?,
    onBack: () -> Unit,
    onOpenStop: (String, String) -> Unit,
) {
    var trip by remember { mutableStateOf<TripDetails?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    val listState = rememberLazyListState()
    var scrolled by remember { mutableStateOf(false) }

    LaunchedEffect(feedId, tripId) {
        while (true) {
            runCatching { repo.trip(feedId, tripId, serviceDate) }
                .onSuccess { trip = it; error = null }
                .onFailure { error = it.userMessage() }
            delay(20_000)
        }
    }
    LaunchedEffect(trip) {
        val t = trip ?: return@LaunchedEffect
        if (!scrolled) {
            val idx = t.stops.indexOfFirst { it.status != StopStatus.PASSED }.coerceAtLeast(0)
            listState.scrollToItem((idx - 1).coerceAtLeast(0))
            scrolled = true
        }
    }

    Column(Modifier.fillMaxSize()) {
        TopAppBar(
            title = {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    trip?.let { LineBadge(it.line, it.color, it.textColor) }
                    Text(trip?.headsign ?: "Recorrido", maxLines = 1)
                }
            },
            navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Volver") } },
        )
        val t = trip
        if (t == null) {
            if (error != null) Text(error!!, color = MaterialTheme.colorScheme.error, modifier = Modifier.padding(16.dp))
            else LinearProgressIndicator(Modifier.fillMaxWidth())
            return@Column
        }
        Row(Modifier.padding(16.dp, 4.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(listOfNotNull(t.trainNumber?.let { "Tren $it" }, t.lineName).joinToString(" · "), style = MaterialTheme.typography.labelLarge, modifier = Modifier.weight(1f))
            DelayText(t.delaySecs, cancelled = t.cancelled)
            if (!t.realtime) Text("Horario programado", style = MaterialTheme.typography.labelSmall)
        }

        val pts = t.stops.mapNotNull { s -> if (s.lat != null && s.lon != null) s.lat!! to s.lon!! else null }
        val markers = buildList {
            t.stops.forEach { s -> if (s.lat != null && s.lon != null) add(MapPoint("stop:${s.stopId}", s.lat!!, s.lon!!, t.color, "", emphasized = false)) }
            t.vehicle?.let { v -> add(MapPoint("vehicle", v.lat, v.lon, "D32F2F", t.trainNumber ?: t.line)) }
        }
        RailMap(
            points = markers,
            path = pts,
            pathColor = t.color,
            fitTo = pts,
            modifier = Modifier.fillMaxWidth().height(220.dp),
            onPointClick = { id -> if (id.startsWith("stop:")) onOpenStop(feedId, id.removePrefix("stop:")) },
        )

        val lineColor = parseColor(t.color, MaterialTheme.colorScheme.primary)
        LazyColumn(state = listState, modifier = Modifier.fillMaxSize()) {
            itemsIndexed(t.stops, key = { _, s -> "${s.seq}:${s.stopId}" }) { i, s ->
                StopTimelineRow(s, lineColor, first = i == 0, last = i == t.stops.lastIndex) { onOpenStop(feedId, s.stopId) }
            }
        }
    }
}

@Composable
private fun StopTimelineRow(s: TripStop, color: Color, first: Boolean, last: Boolean, onClick: () -> Unit) {
    val passed = s.status == StopStatus.PASSED
    val alpha = if (passed) 0.45f else 1f
    Row(Modifier.fillMaxWidth().clickable(onClick = onClick).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.width(24.dp).height(56.dp), contentAlignment = Alignment.Center) {
            Column(Modifier.fillMaxSize(), horizontalAlignment = Alignment.CenterHorizontally) {
                Box(Modifier.width(4.dp).weight(1f).background(if (first) Color.Transparent else color.copy(alpha = alpha)))
                Box(Modifier.width(4.dp).weight(1f).background(if (last) Color.Transparent else color.copy(alpha = alpha)))
            }
            val dot = when (s.status) {
                StopStatus.AT_STOP, StopStatus.NEXT -> 16.dp
                else -> 10.dp
            }
            Box(Modifier.size(dot).background(if (s.status == StopStatus.AT_STOP || s.status == StopStatus.NEXT) Punctuality.late else color, CircleShape))
        }
        Column(Modifier.weight(1f).padding(start = 12.dp)) {
            Text(
                s.name,
                fontWeight = if (s.status == StopStatus.NEXT || s.status == StopStatus.AT_STOP) FontWeight.Bold else FontWeight.Normal,
                color = MaterialTheme.colorScheme.onSurface.copy(alpha = alpha),
            )
            when (s.status) {
                StopStatus.AT_STOP -> Text("El tren está aquí", style = MaterialTheme.typography.labelSmall, color = Punctuality.late)
                StopStatus.NEXT -> Text("Próxima parada", style = MaterialTheme.typography.labelSmall, color = Punctuality.late)
                else -> Unit
            }
        }
        val est = s.estimatedArrival
        Column(horizontalAlignment = Alignment.End) {
            if (!s.timeKnown && est == null) {
                // La fuente no da la hora de paso por esta parada.
                Text("—", color = MaterialTheme.colorScheme.onSurface.copy(alpha = alpha))
            } else if (est != null && est != s.scheduledArrival && !passed) {
                Text(hhmm(s.scheduledArrival), textDecoration = TextDecoration.LineThrough, style = MaterialTheme.typography.labelSmall)
                Text(hhmm(est), fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.error)
            } else {
                Text(hhmm(s.scheduledArrival), color = MaterialTheme.colorScheme.onSurface.copy(alpha = alpha))
            }
        }
    }
}
