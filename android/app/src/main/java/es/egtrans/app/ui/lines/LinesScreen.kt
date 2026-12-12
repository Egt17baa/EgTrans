package es.egtrans.app.ui.lines

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import es.egtrans.app.data.Repository
import es.egtrans.app.data.userMessage
import es.egtrans.app.ui.common.EmptyState
import es.egtrans.app.ui.common.LineBadge
import es.egtrans.app.ui.common.modeIcon
import es.egtrans.app.ui.text.searchWords
import es.egtrans.app.ui.theme.glassRow
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import uniffi.egtrans_core.FeedInfo
import uniffi.egtrans_core.LineInfo
import uniffi.egtrans_core.LineStopMatch

/** Orden de las redes en el selector: primero metro y tren, luego autobuses. */
private val NETWORK_ORDER = listOf(
    "crtm-metro", "crtm-metro-ligero", "fgv-metrovalencia", "metro-bilbao", "metro-malaga",
    "metro-sevilla", "metro-granada", "fgc",
    "renfe-cercanias", "renfe-ld", "ouigo", "emt-madrid", "crtm-interurbanos", "crtm-urbanos",
)

fun networkLabel(feedId: String, fallback: String): String = when (feedId) {
    "crtm-metro" -> "Metro de Madrid"
    "crtm-metro-ligero" -> "Metro Ligero y tranvía"
    "fgv-metrovalencia" -> "Metro de Valencia"
    "metro-bilbao" -> "Metro Bilbao"
    "metro-malaga" -> "Metro de Málaga"
    "metro-sevilla" -> "Metro de Sevilla"
    "metro-granada" -> "Metro de Granada"
    "fgc" -> "FGC"
    "renfe-cercanias" -> "Cercanías"
    "renfe-ld" -> "AVE y Larga distancia"
    "ouigo" -> "OUIGO"
    "emt-madrid" -> "EMT Madrid"
    "crtm-interurbanos" -> "Interurbanos de Madrid"
    "crtm-urbanos" -> "Urbanos de la Comunidad de Madrid"
    "emt-valencia" -> "EMT València"
    "gva-autobuses" -> "Interurbanos de la Comunitat Valenciana"
    else -> fallback
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LinesScreen(repo: Repository, onOpenLine: (String, String) -> Unit, onGoToData: () -> Unit) {
    var feeds by remember { mutableStateOf<List<FeedInfo>>(emptyList()) }
    var selected by rememberSaveable { mutableStateOf<String?>(null) }
    var lines by remember { mutableStateOf<List<LineInfo>>(emptyList()) }
    var loading by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var filter by rememberSaveable { mutableStateOf("") }

    LaunchedEffect(Unit) {
        runCatching { repo.feeds() }
            .onSuccess { all ->
                feeds = all.sortedBy { f -> NETWORK_ORDER.indexOf(f.id).let { if (it < 0) Int.MAX_VALUE else it } }
                if (selected == null) selected = (feeds.firstOrNull { it.installed } ?: feeds.firstOrNull())?.id
            }
            .onFailure { error = it.userMessage() }
    }
    val feed = feeds.firstOrNull { it.id == selected }
    LaunchedEffect(feed?.id, feed?.installed) {
        lines = emptyList()
        error = null
        if (feed == null || !feed.installed) return@LaunchedEffect
        loading = true
        runCatching { repo.lines(feed.id) }
            .onSuccess { lines = it }
            .onFailure { error = it.userMessage() }
        loading = false
    }

    // Líneas que pasan por una estación con ese nombre («puente alc» → C5).
    // Se guarda con qué texto se obtuvo: mientras se escribe se sigue usando el anterior
    // (filterLines descarta lo que ya no coincide), sin vaciar la lista en cada letra.
    var through by remember { mutableStateOf<Pair<String, List<LineStopMatch>>>("" to emptyList()) }
    LaunchedEffect(feed?.id, feed?.installed) { through = "" to emptyList() }
    LaunchedEffect(feed?.id, feed?.installed, filter) {
        if (feed == null || !feed.installed || searchWords(filter).isEmpty()) return@LaunchedEffect
        delay(250) // espera a que se deje de escribir
        val found = try {
            repo.linesThroughStops(feed.id, filter)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            emptyList() // la búsqueda por estación es un extra: si falla, queda la búsqueda por nombre
        }
        through = filter to found
    }
    val searching = searchWords(filter).isNotEmpty() && through.first != filter
    val shown = remember(lines, filter, through) { filterLines(lines, filter, through.second) }

    Column(Modifier.fillMaxSize()) {
        TopAppBar(title = { Text("Líneas") })
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            feeds.forEach { f ->
                FilterChip(
                    selected = f.id == selected,
                    onClick = { selected = f.id; filter = "" },
                    label = { Text(networkLabel(f.id, f.name)) },
                    leadingIcon = { Icon(modeIcon(f.mode), null) },
                    colors = FilterChipDefaults.filterChipColors(
                        containerColor = MaterialTheme.colorScheme.surfaceVariant,
                        selectedContainerColor = MaterialTheme.colorScheme.primary.copy(alpha = 0.45f),
                        selectedLabelColor = MaterialTheme.colorScheme.onSurface,
                        selectedLeadingIconColor = MaterialTheme.colorScheme.onSurface,
                    ),
                )
            }
        }
        if (loading) LinearProgressIndicator(Modifier.fillMaxWidth().padding(top = 4.dp))
        error?.let { Text(it, color = MaterialTheme.colorScheme.error, modifier = Modifier.padding(16.dp)) }

        when {
            feed == null -> Unit
            !feed.installed -> EmptyState(
                "Sin horarios de ${networkLabel(feed.id, feed.name)}",
                "Descarga sus horarios en «Datos» para ver sus líneas, paradas y transbordos.",
                action = "Ir a Datos",
                onAction = onGoToData,
            )
            else -> {
                if (lines.size > 12) {
                    OutlinedTextField(
                        value = filter,
                        onValueChange = { filter = it },
                        leadingIcon = { Icon(Icons.Filled.Search, null) },
                        placeholder = { Text("Buscar línea, ciudad o estación") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp),
                    )
                }
                if (!loading && !searching && shown.isEmpty() && error == null) {
                    EmptyState("Sin líneas", if (filter.isBlank()) "Esta red no tiene líneas en los datos descargados." else "Ninguna línea coincide con la búsqueda.")
                }
                LazyColumn(Modifier.fillMaxSize()) {
                    var lastSection: String? = null
                    shown.forEach { (l, via) ->
                        if (l.section.isNotEmpty() && l.section != lastSection) {
                            val section = l.section
                            item(key = "section:$section") {
                                Text(
                                    section,
                                    style = MaterialTheme.typography.titleSmall,
                                    color = MaterialTheme.colorScheme.secondary,
                                    modifier = Modifier.padding(start = 20.dp, top = 14.dp, bottom = 4.dp),
                                )
                            }
                        }
                        lastSection = l.section
                        item(key = "line:${l.lineId}") { LineRow(l, via) { onOpenLine(l.feedId, l.lineId) } }
                    }
                }
            }
        }
    }
}

@Composable
private fun LineRow(l: LineInfo, via: String?, onClick: () -> Unit) {
    ListItem(
        modifier = Modifier.glassRow().clickable(onClick = onClick),
        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
        leadingContent = { LineBadge(l.shortName, l.color, l.textColor) },
        headlineContent = { Text(l.longName ?: l.shortName, maxLines = 2, overflow = TextOverflow.Ellipsis) },
        supportingContent = lineListNote(l.hasSchedule, l.hasItinerary).let { note ->
            if (note == null && via == null) null else {
                {
                    Column {
                        via?.let { Text("Pasa por $it", style = MaterialTheme.typography.labelMedium) }
                        note?.let { Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.tertiary) }
                    }
                }
            }
        },
    )
}
