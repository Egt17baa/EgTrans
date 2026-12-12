package es.egtrans.app.ui.stops

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.StarBorder
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import es.egtrans.app.data.FavoriteStop
import es.egtrans.app.data.Repository
import es.egtrans.app.data.SettingsStore
import es.egtrans.app.data.userMessage
import es.egtrans.app.ui.common.DelayText
import es.egtrans.app.ui.common.EmptyState
import es.egtrans.app.ui.common.LineBadge
import es.egtrans.app.ui.common.MapPoint
import es.egtrans.app.ui.common.RailMap
import es.egtrans.app.ui.common.hhmm
import es.egtrans.app.ui.common.minutesUntil
import es.egtrans.app.ui.common.nowEpoch
import es.egtrans.app.ui.theme.GlassCard
import es.egtrans.app.ui.theme.glassRow
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import uniffi.egtrans_core.BusArrival
import uniffi.egtrans_core.CrtmArrival
import uniffi.egtrans_core.Departure
import uniffi.egtrans_core.RealtimeKind
import uniffi.egtrans_core.StopInfo

private const val REFRESH_MS = 30_000L

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun StopScreen(
    repo: Repository,
    settings: SettingsStore,
    feedId: String,
    stopId: String,
    onBack: () -> Unit,
    onOpenTrip: (String, String, Long) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var stop by remember { mutableStateOf<StopInfo?>(null) }
    var departures by remember { mutableStateOf<List<Departure>>(emptyList()) }
    var emt by remember { mutableStateOf<List<BusArrival>?>(null) }
    var emtError by remember { mutableStateOf<String?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var loading by remember { mutableStateOf(false) }
    var now by remember { mutableStateOf(nowEpoch()) }
    val favorites by settings.favorites.collectAsState(initial = emptyList())
    val isEmt = feedId == "emt-madrid"
    // null hasta leerlos: así no se consulta nada que el usuario haya desactivado.
    val emtCredsOrNull: Boolean? by settings.hasEmtCredentials.collectAsState(initial = null)
    val crtmOnOrNull: Boolean? by settings.crtmRealtime.collectAsState(initial = null)
    var kind by remember { mutableStateOf<RealtimeKind?>(null) }
    LaunchedEffect(feedId) {
        kind = runCatching { repo.realtimeKind(feedId) }.getOrDefault(RealtimeKind.NONE)
    }
    var importedAt by remember { mutableStateOf<java.time.LocalDate?>(null) }
    LaunchedEffect(feedId) {
        importedAt = runCatching { repo.feeds().firstOrNull { it.id == feedId }?.importedAt }.getOrNull()
            ?.let { java.time.Instant.ofEpochSecond(it).atZone(es.egtrans.app.ui.common.MADRID).toLocalDate() }
    }
    val ready = emtCredsOrNull != null && crtmOnOrNull != null && kind != null
    val hasEmtCreds = emtCredsOrNull == true
    // La EMT usa la cuenta de MobilityLabs si la hay; si no, el CRTM. Valencia, su operador.
    val live: LiveSource? = kind?.takeIf { ready }?.let {
        liveSourceFor(it, crtmOn = crtmOnOrNull == true, emtCreds = hasEmtCreds)
    }
    val useCrtm = live != null
    var crtm by remember { mutableStateOf<List<CrtmArrival>?>(null) }
    var crtmOkAt by remember { mutableStateOf<Long?>(null) }
    var crtmError by remember { mutableStateOf<String?>(null) }
    var crtmUnsupported by remember { mutableStateOf(false) }
    val loadLock = remember { Mutex() }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    var lineColors by remember { mutableStateOf<List<LineColors>>(emptyList()) }

    // Una sola carga a la vez: deslizar para actualizar durante otra carga no lanza más peticiones.
    suspend fun load(force: Boolean = false) {
        if (!loadLock.tryLock()) return
        try {
            loading = true
            if (stop == null) stop = runCatching { repo.stop(feedId, stopId) }.getOrNull()
            coroutineScope {
                // El tiempo real va aparte: si tarda, el horario no lo espera.
                if (useCrtm && !crtmUnsupported) launch {
                    if (lineColors.isEmpty()) {
                        lineColors = runCatching { repo.lines(feedId) }.getOrDefault(emptyList())
                            .map { LineColors(it.lineId, it.shortName, it.color, it.textColor) }
                    }
                    runCatching { repo.liveArrivals(feedId, stop?.code?.takeIf { isEmt } ?: stopId, force) }
                        .onSuccess { crtm = it; crtmOkAt = nowEpoch(); crtmError = null }
                        .onFailure {
                            if (it is CancellationException) throw it
                            when (crtmFailure(it)) {
                                CrtmFailure.UNSUPPORTED -> crtmUnsupported = true
                                CrtmFailure.NETWORK -> crtmError = live?.failure ?: it.userMessage()
                                // Claves rechazadas: el mensaje del núcleo dice qué hacer.
                                CrtmFailure.AUTH -> crtmError = it.userMessage()
                            }
                        }
                }
                if (isEmt && hasEmtCreds) launch {
                    runCatching { repo.emtArrivals(stop?.code ?: stopId) }
                        .onSuccess { emt = it; emtError = null }
                        .onFailure { if (it is CancellationException) throw it; emtError = it.userMessage() }
                }
                runCatching { repo.departures(feedId, stopId) }
                    .onSuccess { departures = it; error = null }
                    .onFailure { if (it is CancellationException) throw it; error = it.userMessage() }
            }
            now = nowEpoch()
        } finally {
            loading = false
            loadLock.unlock()
        }
    }

    // Solo mientras la pantalla está visible: en segundo plano no se consulta nada.
    LaunchedEffect(feedId, stopId, hasEmtCreds, useCrtm, ready) {
        if (!ready) return@LaunchedEffect
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                load()
                delay(REFRESH_MS)
            }
        }
    }

    val isFav = favorites.any { it.feedId == feedId && it.stopId == stopId }
    Column(Modifier.fillMaxSize()) {
        TopAppBar(
            title = { Text(stop?.name ?: "Parada", maxLines = 1, overflow = TextOverflow.Ellipsis) },
            navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Volver") } },
            actions = {
                IconButton(onClick = {
                    scope.launch { settings.toggleFavorite(FavoriteStop(feedId, stopId, stop?.name ?: stopId)) }
                }) {
                    if (isFav) Icon(Icons.Filled.Star, "Quitar de favoritas") else Icon(Icons.Filled.StarBorder, "Añadir a favoritas")
                }
            },
        )
        if (loading) LinearProgressIndicator(Modifier.fillMaxWidth())
        PullToRefreshBox(isRefreshing = false, onRefresh = { scope.launch { load(force = true) } }) {
            LazyColumn(Modifier.fillMaxSize()) {
                when {
                    isEmt && hasEmtCreds -> item { EmtSection(emt, emtError, hasEmtCreds, now) }
                    useCrtm && !crtmUnsupported && live != null -> item { CrtmSection(live, crtm, crtmOkAt, crtmError, lineColors, now) }
                    isEmt -> item { EmtSection(emt, emtError, hasEmtCreds, now) }
                }
                error?.let { item { Text(it, color = MaterialTheme.colorScheme.error, modifier = Modifier.padding(16.dp)) } }
                item {
                    Text(
                        if (isEmt) "Horario programado" else "Próximas salidas",
                        style = MaterialTheme.typography.titleSmall,
                        color = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.padding(16.dp, 12.dp, 16.dp, 4.dp),
                    )
                }
                if (departures.isEmpty() && !loading) {
                    item { EmptyState("Sin salidas", "No hay salidas programadas en las próximas 3 horas.") }
                }
                items(departures, key = { "${it.tripId}:${it.scheduled}:${it.serviceDate}" }) { d ->
                    DepartureRow(d, now) { if (d.headwaySecs == null) onOpenTrip(d.feedId, d.tripId, d.serviceDate) }
                }
                stop?.let { st ->
                    val lat = st.lat
                    val lon = st.lon
                    if (lat != null && lon != null && lat.isFinite() && lon.isFinite()) item(key = "mapa") {
                        RailMap(
                            points = listOf(MapPoint("stop:${st.feedId}:${st.stopId}", lat, lon, null, st.name)),
                            modifier = Modifier.fillMaxWidth().height(180.dp).padding(horizontal = 12.dp, vertical = 4.dp),
                            fitTo = listOf(lat to lon),
                        )
                    }
                }
                item { Attribution(feedId, importedAt) }
            }
        }
    }
}

@Composable
private fun EmtSection(arrivals: List<BusArrival>?, error: String?, hasCreds: Boolean, now: Long) {
    GlassCard(Modifier.padding(12.dp)) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text("Llegadas en tiempo real (EMT)", style = MaterialTheme.typography.titleSmall)
            Text("Powered by EMT de Madrid", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            when {
                !hasCreds -> Text(
                    "Añade tu cuenta gratuita de EMT MobilityLabs en «Datos» para ver cuándo llega cada autobús.",
                    style = MaterialTheme.typography.bodySmall,
                )
                error != null -> Text(error, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
                arrivals == null -> Text("Cargando…", style = MaterialTheme.typography.bodySmall)
                arrivals.isEmpty() -> Text("No hay autobuses en camino ahora mismo.", style = MaterialTheme.typography.bodySmall)
                else -> arrivals.forEach { a ->
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        LineBadge(a.line, "0178BC", "FFFFFF")
                        Text(a.destination, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Column(horizontalAlignment = Alignment.End) {
                            Text(
                                if (a.seconds >= 999_999) ">20 min" else minutesUntil(now + a.seconds, now),
                                fontWeight = FontWeight.Bold,
                            )
                            a.distanceM?.let { Text("${it} m", style = MaterialTheme.typography.labelSmall) }
                        }
                    }
                }
            }
        }
    }
}

/** Llegadas en tiempo real (CRTM o Metrovalencia), con su atribución obligatoria. */
@Composable
private fun CrtmSection(source: LiveSource, arrivals: List<CrtmArrival>?, okAt: Long?, error: String?, lines: List<LineColors>, now: Long) {
    val uriHandler = LocalUriHandler.current
    GlassCard(Modifier.padding(12.dp)) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(source.title, style = MaterialTheme.typography.titleSmall)
            Text(
                source.credit,
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.primary,
                textDecoration = TextDecoration.Underline,
                modifier = Modifier
                    .clickable(onClickLabel = "Abrir " + source.url.removePrefix("https://"), role = Role.Button) {
                        // Sin navegador instalado openUri lanza una excepción: no debe cerrar la app.
                        runCatching { uriHandler.openUri(source.url) }
                    }
                    .minimumInteractiveComponentSize()
                    .padding(vertical = 4.dp),
            )
            // Si la última consulta falló, la previsión anterior solo se enseña si es reciente y con aviso.
            val notice = if (error != null) okAt?.let { staleNotice(it, now, source.operator) } else null
            val list = arrivals?.takeIf { error == null || notice != null }?.let { upcoming(it, now) { a -> a.time } }
            if (notice != null) Text(notice, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
            when {
                error != null && list.isNullOrEmpty() -> Text(error, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
                list == null -> Text("Cargando…", style = MaterialTheme.typography.bodySmall)
                list.isEmpty() -> Text("Sin previsión para esta parada ahora mismo.", style = MaterialTheme.typography.bodySmall)
                else -> list.forEach { a ->
                    val c = colorsFor(a.routeId, a.line, lines)
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        LineBadge(a.line, c?.color, c?.textColor)
                        Text(a.destination, modifier = Modifier.weight(1f), maxLines = 2, overflow = TextOverflow.Ellipsis)
                        Column(horizontalAlignment = Alignment.End) {
                            Text(minutesUntil(a.time, now), fontWeight = FontWeight.Bold)
                            Text(hhmm(a.time), style = MaterialTheme.typography.labelSmall)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun DepartureRow(d: Departure, now: Long, onClick: () -> Unit) {
    val best = d.estimated ?: d.scheduled
    ListItem(
        modifier = Modifier.glassRow().clickable(onClick = onClick),
        leadingContent = { LineBadge(d.line, d.color, d.textColor) },
        headlineContent = { Text(d.headsign.ifBlank { d.lineName ?: "" }, maxLines = 1, overflow = TextOverflow.Ellipsis) },
        supportingContent = {
            Text(
                listOfNotNull(
                    d.trainNumber?.let { "Tren $it" },
                    d.platform?.let { "Vía $it" },
                    d.headwaySecs?.let { "Cada ${it / 60} min (aprox.)" },
                    if (d.realtime) "En directo" else null,
                ).joinToString(" · "),
                style = MaterialTheme.typography.labelMedium,
            )
        },
        trailingContent = {
            Column(horizontalAlignment = Alignment.End) {
                Text(minutesUntil(best, now), fontWeight = FontWeight.Bold, style = MaterialTheme.typography.titleMedium)
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    if (d.estimated != null && d.estimated != d.scheduled) {
                        Text(hhmm(d.scheduled), textDecoration = TextDecoration.LineThrough, style = MaterialTheme.typography.labelSmall)
                    }
                    Text(hhmm(best), style = MaterialTheme.typography.labelMedium)
                }
                DelayText(d.delaySecs, cancelled = d.cancelled)
            }
        },
    )
}

/** Enlace obligatorio de la atribución: el NAP exige enlazar al Ministerio; CC BY, a la licencia. */
fun attributionLink(feedId: String): String? = when {
    feedId in setOf("fgc", "emt-valencia", "gva-autobuses") -> "https://creativecommons.org/licenses/by/4.0/deed.es"
    feedId.startsWith("renfe") || feedId.startsWith("crtm") || feedId == "emt-madrid" -> null
    feedId in setOf("fgv-metrovalencia", "metro-bilbao", "metro-malaga", "metro-sevilla") -> null
    else -> "https://www.transportes.gob.es"
}

/** Atribución exigida por cada fuente de datos (ver DATA_SOURCES.md). */
fun attributionFor(feedId: String): String = when {
    feedId.startsWith("renfe") -> "Origen de los datos: Renfe Operadora. Horarios procesados por EgTrans; puede haber diferencias con la información oficial."
    feedId == "emt-madrid" -> "Powered by EMT de Madrid y CRTM · datos explotados por EgTrans."
    feedId.startsWith("crtm") -> "Powered by CRTM (www.crtm.es) · datos explotados por EgTrans."
    feedId == "fgv-metrovalencia" -> "Origen de los datos: FGV. Próximas salidas: Ajuntament de València (CC BY 4.0). Datos procesados por EgTrans."
    feedId == "metro-bilbao" -> "Origen de los datos: Metro Bilbao (datos abiertos). Datos procesados por EgTrans."
    feedId == "metro-malaga" -> "Origen de los datos: Metro de Málaga. Datos procesados por EgTrans."
    feedId == "metro-sevilla" -> "Origen de los datos: Metro de Sevilla. Datos procesados por EgTrans."
    feedId == "metro-granada" -> "Powered by MITRAMS (www.transportes.gob.es) · Metro de Granada (Junta de Andalucía) · datos explotados por EgTrans."
    feedId == "emt-valencia" -> "Fuente de los datos: Ajuntament de València – Dades Obertes. Licencia CC BY 4.0. Horarios modificados por EgTrans."
    feedId == "gva-autobuses" -> "Fuente de los datos: Generalitat Valenciana – Dades Obertes (dadesobertes.gva.es). Licencia CC BY 4.0. Horarios modificados por EgTrans."
    feedId == "fgc" -> "Datos: Ferrocarrils de la Generalitat de Catalunya (FGC), licencia CC BY 4.0. Modificados por EgTrans."
    else -> "Powered by MITRAMS (www.transportes.gob.es) · datos explotados por EgTrans."
}

private val DATA_DATE: java.time.format.DateTimeFormatter = java.time.format.DateTimeFormatter.ofPattern("dd/MM/yyyy")

/** Añade la fecha en que se obtuvieron los datos (la piden las licencias de València y la GVA). */
fun withDate(text: String, date: java.time.LocalDate?): String =
    if (date == null) text else "$text · Datos obtenidos el ${DATA_DATE.format(date)}"

/** Atribución de la fuente; si la licencia exige enlace, se puede pulsar. */
@Composable
private fun Attribution(feedId: String, importedAt: java.time.LocalDate?) {
    val link = attributionLink(feedId)
    val uriHandler = LocalUriHandler.current
    Text(
        withDate(attributionFor(feedId), importedAt),
        style = MaterialTheme.typography.labelSmall,
        color = if (link != null) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
        textDecoration = if (link != null) TextDecoration.Underline else null,
        modifier = (
            if (link != null) {
                Modifier
                    .clickable(onClickLabel = "Abrir " + link.removePrefix("https://"), role = Role.Button) {
                        // Sin navegador instalado openUri lanza una excepción: no debe cerrar la app.
                        runCatching { uriHandler.openUri(link) }
                    }
                    .minimumInteractiveComponentSize()
            } else {
                Modifier
            }
            ).padding(16.dp),
    )
}
