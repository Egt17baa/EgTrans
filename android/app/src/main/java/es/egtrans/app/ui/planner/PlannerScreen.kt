package es.egtrans.app.ui.planner

import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.input.OffsetMapping
import androidx.compose.ui.text.input.TransformedText
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.layout.height
import es.egtrans.app.ui.common.stopOfPoint
import es.egtrans.app.ui.common.journeyMap
import es.egtrans.app.ui.common.RailMap
import androidx.compose.material3.minimumInteractiveComponentSize
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.Role
import androidx.compose.foundation.selection.selectableGroup
import android.Manifest
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Clear
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.MyLocation
import androidx.compose.material.icons.filled.Schedule
import androidx.compose.material.icons.filled.SwapVert
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import es.egtrans.app.data.RecentTrip
import es.egtrans.app.ui.common.EmptyState
import es.egtrans.app.ui.common.LineBadge
import es.egtrans.app.ui.common.MADRID
import es.egtrans.app.data.AutoSyncScheduler
import es.egtrans.app.ui.common.currentLocation
import es.egtrans.app.ui.common.hasLocationPermission
import es.egtrans.app.ui.common.hhmm
import es.egtrans.app.ui.common.nowEpoch
import es.egtrans.app.ui.theme.GlassCard
import uniffi.egtrans_core.PlanNetwork
import es.egtrans.app.ui.theme.glassRow
import java.time.Instant
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.coroutines.launch
import uniffi.egtrans_core.Journey
import uniffi.egtrans_core.Leg
import uniffi.egtrans_core.PlaceHit

private val DAY = DateTimeFormatter.ofPattern("EEE d MMM", Locale.forLanguageTag("es-ES"))

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PlannerScreen(vm: PlannerViewModel, onOpenStop: (String, String) -> Unit, onGoToData: () -> Unit) {
    val s by vm.state.collectAsStateWithLifecycle()
    val recent by vm.recentTrips.collectAsStateWithLifecycle()

    // Al entrar y cada vez que termina una descarga de horarios (p. ej. la inicial).
    val context = LocalContext.current
    val downloading by remember { AutoSyncScheduler.activeDownload(context) }.collectAsStateWithLifecycle(initialValue = null)
    LaunchedEffect(downloading == null) { if (downloading == null) vm.refreshNetworks() }

    val selected = s.selected?.let { s.journeys.getOrNull(it) }
    if (selected != null) {
        BackHandler { vm.closeDetail() }
        JourneyDetail(selected, onBack = vm::closeDetail, onOpenStop = onOpenStop)
        return
    }
    if (s.editing != null) BackHandler { vm.stopEditing() }

    Column(Modifier.fillMaxSize()) {
        TopAppBar(title = { Text("Planificador") })
        if (!s.hasNetworks) {
            EmptyState(
                "Sin horarios de trenes ni metro",
                "Descarga horarios de trenes o metro para planificar.",
                "Ir a Datos",
                onGoToData,
            )
            return@Column
        }
        LazyColumn(Modifier.fillMaxSize()) {
            item { SearchCard(s, vm) }
            if (s.searching || s.loading) item { LinearProgressIndicator(Modifier.fillMaxWidth().padding(horizontal = 12.dp)) }
            s.error?.let { e -> item { Text(e, color = MaterialTheme.colorScheme.error, modifier = Modifier.padding(16.dp, 8.dp)) } }
            if (s.live.isNotEmpty()) item { LiveCard(s) }
            items(s.notices) { n -> Notice(n) }
            // Mapa del primer trayecto, sin tener que abrirlo; los demás, al abrir cada uno.
            s.journeys.firstOrNull()?.let { j -> item(key = "mapa") { ResultMap(j, onOpenStop) } }
            itemsIndexed(s.journeys) { i, j -> JourneyCard(j) { vm.open(i) } }
            if (s.journeys.isEmpty() && !s.loading && recent.isNotEmpty()) {
                item { SectionTitle("Recientes") }
                items(recent, key = { it.hashCode() }) { t -> RecentRow(t) { vm.useRecent(t) } }
            }
            item { Spacer(Modifier.padding(bottom = 96.dp)) }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SearchCard(s: PlannerUiState, vm: PlannerViewModel) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var pickDate by remember { mutableStateOf(false) }
    var pickTime by remember { mutableStateOf<Long?>(null) }
    var noLocation by remember { mutableStateOf(false) }

    fun nearby() = scope.launch {
        val loc = currentLocation(context)
        if (loc == null) noLocation = true else vm.useNearby(Field.ORIGIN, loc.latitude, loc.longitude)
    }
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { granted ->
        if (granted.values.any { it }) nearby() else noLocation = true
    }

    GlassCard(Modifier.padding(horizontal = 12.dp, vertical = 8.dp)) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            FlowRow(
                Modifier.selectableGroup(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                PlanNetwork.entries.forEach { n ->
                    FilterChip(
                        selected = s.network == n,
                        onClick = { vm.setNetwork(n) },
                        modifier = Modifier.semantics {
                            role = Role.RadioButton
                            selected = s.network == n
                        },
                        label = { Text(PlannerFormat.networkLabel(n)) },
                    )
                }
            }
            Text(
                PlannerFormat.networkHint(s.network),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    PlaceField("Origen", s.originText, s.predictionFor(Field.ORIGIN), s.origin, { vm.choose(Field.ORIGIN, it) }) { vm.onQuery(Field.ORIGIN, it) }
                    if (s.editing == Field.ORIGIN) Suggestions(s, s.originText) { vm.choose(Field.ORIGIN, it) }
                    PlaceField("Destino", s.destText, s.predictionFor(Field.DESTINATION), s.destination, { vm.choose(Field.DESTINATION, it) }) { vm.onQuery(Field.DESTINATION, it) }
                    if (s.editing == Field.DESTINATION) Suggestions(s, s.destText) { vm.choose(Field.DESTINATION, it) }
                }
                IconButton(onClick = vm::swap) { Icon(Icons.Filled.SwapVert, "Intercambiar origen y destino") }
            }
            TextButton(onClick = {
                if (hasLocationPermission(context)) {
                    nearby()
                } else {
                    permission.launch(arrayOf(Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION))
                }
            }) {
                Icon(Icons.Filled.MyLocation, null)
                Text("  Estación cercana como origen")
            }
            if (noLocation) Text("No se ha podido obtener tu ubicación.", color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                FilterChip(selected = !s.arriveBy, onClick = { vm.setArriveBy(false) }, label = { Text("Salir a las") })
                FilterChip(selected = s.arriveBy, onClick = { vm.setArriveBy(true) }, label = { Text("Llegar a las") })
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Filled.Schedule, null)
                TextButton(onClick = { pickDate = true }) { Text(timeLabel(s.timeEpoch)) }
                if (s.timeEpoch != null) TextButton(onClick = { vm.setTime(null) }) { Text("Ahora") }
                Spacer(Modifier.weight(1f))
                Button(onClick = vm::calculate, enabled = s.canCalculate) { Text("Calcular") }
            }
        }
    }

    if (pickDate) {
        val initial = (s.timeEpoch ?: nowEpoch()).let { Instant.ofEpochSecond(it).atZone(MADRID).toLocalDate() }
        val state = rememberDatePickerState(initialSelectedDateMillis = initial.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli())
        DatePickerDialog(
            onDismissRequest = { pickDate = false },
            confirmButton = {
                TextButton(onClick = {
                    pickDate = false
                    pickTime = state.selectedDateMillis
                }) { Text("Siguiente") }
            },
            dismissButton = { TextButton(onClick = { pickDate = false }) { Text("Cancelar") } },
        ) { DatePicker(state) }
    }
    pickTime?.let { day ->
        val now = Instant.ofEpochSecond(s.timeEpoch ?: nowEpoch()).atZone(MADRID)
        val state = rememberTimePickerState(initialHour = now.hour, initialMinute = now.minute, is24Hour = true)
        AlertDialog(
            onDismissRequest = { pickTime = null },
            title = { Text(if (s.arriveBy) "Llegar a las" else "Salir a las") },
            text = { TimePicker(state) },
            confirmButton = {
                TextButton(onClick = {
                    vm.setTime(PlannerFormat.epochOf(day, state.hour, state.minute))
                    pickTime = null
                }) { Text("Aceptar") }
            },
            dismissButton = { TextButton(onClick = { pickTime = null }) { Text("Cancelar") } },
        )
    }
}

private fun timeLabel(epoch: Long?): String {
    if (epoch == null) return "Ahora"
    val d = Instant.ofEpochSecond(epoch).atZone(MADRID)
    val today = Instant.ofEpochSecond(nowEpoch()).atZone(MADRID).toLocalDate()
    val day = if (d.toLocalDate() == today) "Hoy" else DAY.format(d)
    return "$day, ${hhmm(epoch)}"
}

/**
 * Campo de estación: mientras se escribe, completa el nombre en gris y dice de qué red es
 * («Metro de Madrid · Cercanías»); «Listo» en el teclado acepta la predicción.
 */
@Composable
private fun PlaceField(
    label: String,
    value: String,
    prediction: PlaceHit?,
    chosen: PlaceChoice?,
    onAccept: (PlaceHit) -> Unit,
    onChange: (String) -> Unit,
) {
    val rest = prediction?.let { PlannerFormat.completion(value, it.name) }
    val ghost = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.6f)
    val networks = prediction?.let { PlannerFormat.networksText(it.place) } ?: chosen?.let { PlannerFormat.networksText(it.place) }
    OutlinedTextField(
        value = value,
        onValueChange = onChange,
        label = { Text(label) },
        singleLine = true,
        visualTransformation = if (rest == null) VisualTransformation.None else GhostCompletion(rest, ghost),
        supportingText = networks?.let { n -> { Text(if (prediction != null && rest != null) "$n · pulsa Listo para elegir" else n) } },
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { prediction?.let(onAccept) }),
        trailingIcon = { if (value.isNotEmpty()) IconButton(onClick = { onChange("") }) { Icon(Icons.Filled.Clear, "Borrar $label") } },
        modifier = Modifier.fillMaxWidth().semantics { if (rest != null) stateDescription = "Sugerencia: ${prediction.name}" },
    )
}

/** Añade en gris lo que falta del nombre, sin moverse el cursor del texto escrito. */
private class GhostCompletion(private val rest: String, private val color: Color) : VisualTransformation {
    override fun filter(text: AnnotatedString): TransformedText {
        val out = buildAnnotatedString {
            append(text)
            withStyle(SpanStyle(color = color)) { append(rest) }
        }
        val mapping = object : OffsetMapping {
            override fun originalToTransformed(offset: Int) = offset
            override fun transformedToOriginal(offset: Int) = offset.coerceAtMost(text.length)
        }
        return TransformedText(out, mapping)
    }
}

@Composable
private fun ResultMap(j: Journey, onOpenStop: (String, String) -> Unit) {
    val map = remember(j) { journeyMap(j) }
    if (map.path.size < 2) return
    GlassCard(Modifier.padding(horizontal = 12.dp, vertical = 6.dp)) {
        RailMap(
            points = map.points,
            modifier = Modifier.fillMaxWidth().height(220.dp),
            path = map.path,
            pathColor = map.color,
            fitTo = map.path,
            onPointClick = { id -> stopOfPoint(id)?.let { (feed, stop) -> onOpenStop(feed, stop) } },
            fixed = true,
            description = "Mapa del trayecto más rápido",
        )
    }
}

/** Sugerencias justo debajo del campo que se escribe, para que el teclado no las tape. */
@Composable
private fun Suggestions(s: PlannerUiState, text: String, onPick: (PlaceHit) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        s.hits.take(6).forEach { h -> PlaceRow(h) { onPick(h) } }
        if (s.hits.isEmpty() && !s.searching && text.trim().length >= 3) {
            Text(
                "Sin estaciones con ese nombre en las redes elegidas.",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(4.dp),
            )
        }
    }
}

@Composable
private fun PlaceRow(h: PlaceHit, onClick: () -> Unit) {
    ListItem(
        modifier = Modifier.glassRow().clickable(onClickLabel = "Elegir ${h.name}", onClick = onClick),
        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
        headlineContent = { Text(h.name, fontWeight = FontWeight.SemiBold) },
        supportingContent = {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(PlannerFormat.networksText(h), style = MaterialTheme.typography.labelMedium)
                if (h.lines.isNotEmpty()) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        h.lines.forEach { LineBadge(it.shortName, it.color, it.textColor, small = true) }
                    }
                }
            }
        },
    )
}

/** Próximos trenes en tiempo real en el origen, para las líneas que el CRTM publica sin horarios. */
@Composable
private fun LiveCard(s: PlannerUiState) {
    val uriHandler = LocalUriHandler.current
    // Los minutos que faltan se recalculan cada 30 s.
    var now by remember { mutableLongStateOf(nowEpoch()) }
    LaunchedEffect(Unit) {
        while (true) {
            kotlinx.coroutines.delay(30_000)
            now = nowEpoch()
        }
    }
    GlassCard(Modifier.padding(horizontal = 12.dp, vertical = 6.dp)) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("Tiempo real en ${s.liveStation.orEmpty()}", style = MaterialTheme.typography.titleSmall)
            Text(
                "Previsión del CRTM · Powered by CRTM",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.primary,
                textDecoration = TextDecoration.Underline,
                modifier = Modifier
                    .clickable(onClickLabel = "Abrir www.crtm.es", role = Role.Button) { runCatching { uriHandler.openUri("https://www.crtm.es") } }
                    .minimumInteractiveComponentSize(),
            )
            s.live.forEach { a ->
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    LineBadge(a.line, null, null)
                    Text(a.destination, modifier = Modifier.weight(1f))
                    val m = (a.time - now) / 60
                    Text(if (m <= 0) "ahora" else "$m min", fontWeight = FontWeight.Bold)
                }
            }
        }
    }
}

@Composable
private fun Notice(text: String) {
    Row(Modifier.glassRow().padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(Icons.Filled.Info, null, tint = MaterialTheme.colorScheme.primary)
        Spacer(Modifier.width(8.dp))
        Text(text, style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
private fun SectionTitle(t: String) {
    Text(t, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(16.dp, 12.dp, 16.dp, 4.dp))
}

@Composable
private fun RecentRow(t: RecentTrip, onClick: () -> Unit) {
    ListItem(
        modifier = Modifier.glassRow().clickable(onClick = onClick),
        colors = ListItemDefaults.colors(containerColor = Color.Transparent),
        leadingContent = { Icon(Icons.Filled.History, null) },
        headlineContent = { Text("${t.originName} → ${t.destName}") },
    )
}

internal fun rideLines(j: Journey): List<Leg.Ride> = j.legs.filterIsInstance<Leg.Ride>()

@Composable
private fun JourneyCard(j: Journey, onClick: () -> Unit) {
    val rides = rideLines(j)
    val description = PlannerFormat.journeyDescription(j.departure, j.arrival, j.transfers.toInt(), rides.map { it.line }, j.approximate)
    GlassCard(
        Modifier.padding(horizontal = 12.dp, vertical = 6.dp)
            .clickable(onClick = onClick)
            .clearAndSetSemantics { contentDescription = description },
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("${hhmm(j.departure)} → ${hhmm(j.arrival)}", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
                Spacer(Modifier.weight(1f))
                Text(PlannerFormat.durationText(j.arrival - j.departure), style = MaterialTheme.typography.titleMedium)
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                rides.forEachIndexed { i, r ->
                    if (i > 0) Text("›", modifier = Modifier.align(Alignment.CenterVertically))
                    LineBadge(r.line, r.color, r.textColor, small = true)
                }
            }
            Text(
                listOfNotNull(PlannerFormat.transfersText(j.transfers.toInt()), "hora aproximada".takeIf { j.approximate }).joinToString(" · "),
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
}
