package es.egtrans.app.ui.planner

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.DirectionsWalk
import androidx.compose.material.icons.filled.ExpandLess
import androidx.compose.material.icons.filled.ExpandMore
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import es.egtrans.app.ui.common.LineBadge
import es.egtrans.app.ui.common.RailMap
import es.egtrans.app.ui.common.hhmm
import es.egtrans.app.ui.common.journeyMap
import es.egtrans.app.ui.common.stopOfPoint
import es.egtrans.app.ui.common.parseColor
import es.egtrans.app.ui.theme.GlassCard
import uniffi.egtrans_core.Journey
import uniffi.egtrans_core.Leg
import uniffi.egtrans_core.StopRef

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun JourneyDetail(j: Journey, onBack: () -> Unit, onOpenStop: (String, String) -> Unit) {
    Column(Modifier.fillMaxSize()) {
        TopAppBar(
            title = { Text("${hhmm(j.departure)} → ${hhmm(j.arrival)}") },
            navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Volver a los resultados") } },
        )
        val map = remember(j) { journeyMap(j) }
        LazyColumn(Modifier.fillMaxSize()) {
            if (map.path.size >= 2) item {
                GlassCard(Modifier.padding(horizontal = 12.dp, vertical = 6.dp)) {
                    RailMap(
                        points = map.points,
                        modifier = Modifier.fillMaxWidth().height(220.dp),
                        path = map.path,
                        pathColor = map.color,
                        fitTo = map.path,
                        onPointClick = { id -> stopOfPoint(id)?.let { (feed, stop) -> onOpenStop(feed, stop) } },
                    )
                }
            }
            item {
                Text(
                    listOfNotNull(
                        PlannerFormat.durationText(j.arrival - j.departure),
                        PlannerFormat.transfersText(j.transfers.toInt()),
                        "hora aproximada".takeIf { j.approximate },
                    ).joinToString(" · "),
                    style = MaterialTheme.typography.titleMedium,
                    modifier = Modifier.padding(16.dp, 4.dp),
                )
            }
            items(j.notices) { n -> Text(n, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.padding(16.dp, 4.dp)) }
            items(j.legs) { leg ->
                when (leg) {
                    is Leg.Ride -> RideStep(leg, onOpenStop)
                    is Leg.Walk -> WalkStep(leg)
                }
            }
            item { Spacer(Modifier.height(96.dp)) }
        }
    }
}

@Composable
private fun RideStep(r: Leg.Ride, onOpenStop: (String, String) -> Unit) {
    var expanded by rememberSaveable(r.from.stopId, r.departure) { mutableStateOf(false) }
    val color = parseColor(r.color, MaterialTheme.colorScheme.primary)
    val middle = r.stops.drop(1).dropLast(1)
    GlassCard(Modifier.padding(horizontal = 12.dp, vertical = 6.dp)) {
        Row(Modifier.height(IntrinsicSize.Min).padding(12.dp)) {
            // Línea de tiempo con el color de la línea.
            Box(Modifier.width(6.dp).fillMaxHeight().background(color, RoundedCornerShape(3.dp)))
            Spacer(Modifier.width(12.dp))
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    LineBadge(r.line, r.color, r.textColor)
                    Spacer(Modifier.width(8.dp))
                    Text("→ ${r.headsign}", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                }
                StopLine(r.from, r.departure, bold = true, onOpenStop)
                if (middle.isNotEmpty()) {
                    TextButton(onClick = { expanded = !expanded }) {
                        Icon(if (expanded) Icons.Filled.ExpandLess else Icons.Filled.ExpandMore, null)
                        Text(
                            if (middle.size == 1) "1 parada intermedia" else "${middle.size} paradas intermedias",
                            style = MaterialTheme.typography.labelLarge,
                        )
                    }
                    if (expanded) middle.forEach { StopLine(it.stop, it.time, bold = false, onOpenStop) }
                }
                StopLine(r.to, r.arrival, bold = true, onOpenStop)
                if (r.approximate) {
                    Text("Hora aproximada: la red publica frecuencias, no horas exactas.", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}

@Composable
private fun StopLine(stop: StopRef, time: Long, bold: Boolean, onOpenStop: (String, String) -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(role = Role.Button, onClickLabel = "Ver salidas de ${stop.name}") { onOpenStop(stop.feedId, stop.stopId) },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(hhmm(time), style = MaterialTheme.typography.bodyMedium, fontWeight = if (bold) FontWeight.Bold else FontWeight.Normal, modifier = Modifier.width(52.dp))
        Text(stop.name, style = if (bold) MaterialTheme.typography.bodyLarge else MaterialTheme.typography.bodyMedium, fontWeight = if (bold) FontWeight.SemiBold else FontWeight.Normal)
    }
}

@Composable
private fun WalkStep(w: Leg.Walk) {
    Row(Modifier.padding(horizontal = 28.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(Icons.AutoMirrored.Filled.DirectionsWalk, null)
        Spacer(Modifier.width(8.dp))
        Column {
            Text(
                PlannerFormat.walkStepText(w.from.name, w.to.name, w.seconds.toLong(), w.meters.toLong()),
                style = MaterialTheme.typography.bodyMedium,
            )
            if (!w.from.name.trim().equals(w.to.name.trim(), ignoreCase = true)) {
                Text("hasta ${w.to.name}", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}
