package es.egtrans.app.ui.lines

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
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
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import es.egtrans.app.data.Repository
import es.egtrans.app.data.userMessage
import es.egtrans.app.ui.common.EmptyState
import es.egtrans.app.ui.common.LineBadge
import es.egtrans.app.ui.common.MapPoint
import es.egtrans.app.ui.common.RailMap
import es.egtrans.app.ui.common.parseColor
import es.egtrans.app.ui.theme.GlassCard
import uniffi.egtrans_core.LineDetails
import uniffi.egtrans_core.LinePattern
import uniffi.egtrans_core.FeedInfo
import uniffi.egtrans_core.LineStop
import uniffi.egtrans_core.TransportMode

/** Texto del selector de sentido: «Hacia X», o «Circular por X» en líneas circulares. */
private fun directionLabel(p: LinePattern, all: List<LinePattern>): String {
    p.via?.let { return "Circular por $it" }
    val sameDestination = all.count { it.destination == p.destination } > 1
    return if (sameDestination) "${p.origin} → ${p.destination}" else "Hacia ${p.destination}"
}

/**
 * Aviso para una línea que existe en los datos oficiales pero sin ningún viaje (p. ej. la
 * línea 3 de Metro en el GTFS del CRTM de mayo de 2025, publicado durante sus obras).
 */
internal fun noTimetableMessage(operator: String?, outdated: Boolean): String = buildString {
    append("Los datos oficiales")
    operator?.let { append(" que publica el $it") }
    append(" incluyen esta línea pero no incluyen ningún viaje suyo, así que no se pueden mostrar sus paradas ni sus horarios. ")
    if (outdated) append("Además, esos datos están caducados. ")
    append("Si la línea está en servicio, es un fallo de esos datos: aparecerá aquí en cuanto el operador los corrija y vuelvas a actualizar los datos en «Datos».")
}

/** Nota bajo una línea en la lista: nada si tiene horarios. */
internal fun lineListNote(hasSchedule: Boolean, hasItinerary: Boolean): String? = when {
    hasSchedule -> null
    hasItinerary -> "Sin horarios oficiales · tiempo real en cada estación"
    else -> "Sin viajes en los datos oficiales"
}

/**
 * Aviso para una línea sin viajes en el horario oficial cuyo recorrido sale de los
 * itinerarios del CRTM (p. ej. la línea 3 de Metro desde su ampliación a El Casar).
 */
internal fun itineraryNotice(operator: String?): String = buildString {
    append("El horario oficial")
    operator?.let { append(" de $it") }
    append(" no publica horarios de esta línea. Su recorrido viene de los itinerarios que el CRTM publica en datos abiertos. ")
    append("Toca una estación para ver el tiempo real del CRTM; puede faltar algún sentido.")
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LineScreen(
    repo: Repository,
    feedId: String,
    lineId: String,
    onBack: () -> Unit,
    onOpenStop: (String, String) -> Unit,
) {
    var details by remember { mutableStateOf<LineDetails?>(null) }
    var feed by remember { mutableStateOf<FeedInfo?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var selected by rememberSaveable { mutableStateOf(0) }

    LaunchedEffect(feedId, lineId) {
        runCatching { repo.lineDetails(feedId, lineId) }
            .onSuccess { details = it }
            .onFailure { error = it.userMessage() }
        feed = runCatching { repo.feeds().firstOrNull { it.id == feedId } }.getOrNull()
    }

    Column(Modifier.fillMaxSize()) {
        val line = details?.line
        TopAppBar(
            title = {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    line?.let { LineBadge(it.shortName, it.color, it.textColor) }
                    Text(line?.longName ?: line?.shortName ?: "Línea", maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            },
            navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Volver") } },
        )
        val d = details
        if (d == null) {
            if (error != null) Text(error!!, color = MaterialTheme.colorScheme.error, modifier = Modifier.padding(16.dp))
            else LinearProgressIndicator(Modifier.fillMaxWidth())
            return@Column
        }
        if (d.patterns.isEmpty()) {
            EmptyState(
                "Sin viajes en los datos oficiales",
                noTimetableMessage(feed?.operator, outdated = feed?.approximateCalendar == true),
            )
            return@Column
        }
        val index = selected.coerceIn(0, d.patterns.lastIndex)
        val pattern = d.patterns[index]
        val lineColor = parseColor(d.line.color, MaterialTheme.colorScheme.primary)

        if (d.patterns.size > 1) {
            Row(
                Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                d.patterns.forEachIndexed { i, p ->
                    FilterChip(
                        selected = i == index,
                        onClick = { selected = i },
                        label = { Text(directionLabel(p, d.patterns), maxLines = 1) },
                        colors = FilterChipDefaults.filterChipColors(
                            containerColor = MaterialTheme.colorScheme.surfaceVariant,
                            selectedContainerColor = lineColor.copy(alpha = 0.55f),
                            selectedLabelColor = MaterialTheme.colorScheme.onSurface,
                        ),
                    )
                }
            }
        }

        val pts = pattern.stops.mapNotNull { s -> s.lat?.let { la -> s.lon?.let { lo -> la to lo } } }
        if (pts.size >= 2) {
            GlassCard(Modifier.padding(horizontal = 12.dp, vertical = 8.dp)) {
                RailMap(
                    points = pattern.stops.mapNotNull { s ->
                        val la = s.lat ?: return@mapNotNull null
                        val lo = s.lon ?: return@mapNotNull null
                        MapPoint("stop:${s.stopId}", la, lo, d.line.color, "", emphasized = s.transfers.isNotEmpty())
                    },
                    path = pts,
                    pathColor = d.line.color,
                    fitTo = pts,
                    modifier = Modifier.fillMaxWidth().height(190.dp),
                    onPointClick = { id -> if (id.startsWith("stop:")) onOpenStop(feedId, id.removePrefix("stop:")) },
                )
            }
        }
        if (!d.line.hasSchedule) {
            Text(
                itineraryNotice(feed?.operator),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.tertiary,
                modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp),
            )
        }
        Text(
            "${pattern.stops.size} paradas · ${pattern.stops.count { it.transfers.isNotEmpty() }} con transbordo · toca una parada para ver sus próximos trenes",
            style = MaterialTheme.typography.labelMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp),
        )
        LazyColumn(Modifier.fillMaxSize()) {
            itemsIndexed(pattern.stops, key = { i, s -> "$index:$i:${s.stopId}" }) { i, s ->
                LineStopRow(s, d.line.mode, lineColor, first = i == 0, last = i == pattern.stops.lastIndex) {
                    onOpenStop(s.feedId, s.stopId)
                }
            }
        }
    }
}

private fun transferPrefix(mode: TransportMode): String = when (mode) {
    TransportMode.METRO -> "Metro"
    TransportMode.METRO_LIGERO -> "Metro Ligero"
    TransportMode.CERCANIAS -> "Cercanías"
    TransportMode.LARGA_DISTANCIA -> "Larga distancia"
    TransportMode.BUS_URBANO, TransportMode.BUS_INTERURBANO -> "Bus"
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun LineStopRow(s: LineStop, lineMode: TransportMode, color: Color, first: Boolean, last: Boolean, onClick: () -> Unit) {
    val hub = s.transfers.isNotEmpty()
    Row(
        Modifier.fillMaxWidth().height(IntrinsicSize.Min).heightIn(min = 56.dp).clickable(onClick = onClick).padding(horizontal = 20.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        // Línea vertical con el color de la línea; las estaciones con transbordo, con anillo blanco.
        Box(Modifier.width(24.dp).fillMaxHeight(), contentAlignment = Alignment.Center) {
            Column(Modifier.fillMaxSize(), horizontalAlignment = Alignment.CenterHorizontally) {
                Box(Modifier.width(5.dp).weight(1f).background(if (first) Color.Transparent else color))
                Box(Modifier.width(5.dp).weight(1f).background(if (last) Color.Transparent else color))
            }
            if (hub) {
                Box(Modifier.size(18.dp).background(Color.White, CircleShape).border(4.dp, color, CircleShape))
            } else {
                Box(Modifier.size(11.dp).background(color, CircleShape))
            }
        }
        Column(Modifier.weight(1f).padding(start = 14.dp, top = 8.dp, bottom = 8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(s.name, fontWeight = if (hub || first || last) FontWeight.Bold else FontWeight.Normal)
            if (hub) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    s.transfers.forEach { t ->
                        LineBadge(t.shortName, t.color, t.textColor, small = true)
                    }
                }
                val others = s.transfers.map { it.mode }.distinct().filter { it != lineMode }
                if (others.isNotEmpty()) {
                    Text(
                        "Transbordo con " + others.joinToString(", ") { transferPrefix(it) },
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }
}
