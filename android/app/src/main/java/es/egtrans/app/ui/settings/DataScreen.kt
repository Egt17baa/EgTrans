package es.egtrans.app.ui.settings

import androidx.compose.material3.Switch
import androidx.compose.foundation.selection.toggleable
import android.widget.Toast
import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.view.WindowManager
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CloudDownload
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import es.egtrans.app.data.FeedSync
import es.egtrans.app.data.REJECT_COOLDOWN_DAYS
import es.egtrans.app.data.SyncStatus
import es.egtrans.app.data.feedNotes
import java.time.LocalDate
import java.time.ZoneId
import es.egtrans.app.BuildConfig
import es.egtrans.app.data.AutoSyncScheduler
import es.egtrans.app.data.Repository
import es.egtrans.app.data.Secret
import es.egtrans.app.data.SettingsStore
import es.egtrans.app.data.userMessage
import es.egtrans.app.ui.common.modeIcon
import es.egtrans.app.ui.common.openSafely
import java.time.Instant
import java.time.format.DateTimeFormatter
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import uniffi.egtrans_core.FeedInfo
import uniffi.egtrans_core.coreVersion
import es.egtrans.app.ui.theme.GlassCard
import es.egtrans.app.ui.theme.AppearanceSettings
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Palette
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.clickable


@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DataScreen(repo: Repository, settings: SettingsStore, onOpenLicenses: () -> Unit, onOpenAppearance: () -> Unit) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    var feeds by remember { mutableStateOf<List<FeedInfo>>(emptyList()) }
    val sync by SyncStatus.feeds.collectAsStateWithLifecycle()
    val errors = remember { mutableStateMapOf<String, String>() }
    val rejected by settings.rejected.collectAsState(initial = emptyMap())
    val days by settings.daysAhead.collectAsState(initial = 3)
    val crtmOn by settings.crtmRealtime.collectAsState(initial = true)
    val autoOn by settings.autoSync.collectAsState(initial = true)
    val appearance by settings.appearance.collectAsState(initial = AppearanceSettings())

    suspend fun reload() { feeds = runCatching { repo.feeds() }.getOrDefault(emptyList()) }
    LaunchedEffect(Unit) { reload() }
    SecureWindow()

    // Al terminar cada red se recarga la lista (fecha, filas omitidas), sin esperar al resto.
    var lastActive by remember { mutableStateOf(emptySet<String>()) }
    LaunchedEffect(sync) {
        val active = sync.filterValues { it !is FeedSync.Failed }.keys
        if ((lastActive - active).isNotEmpty()) reload()
        lastActive = active
    }

    // La notificación de progreso es opcional: se pide el permiso la primera vez.
    val notifications = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { }
    fun sync(f: FeedInfo) = scope.launch {
        errors.remove(f.id)
        if (f.requiresNapKey && !settings.hasNapKey.first()) {
            errors[f.id] = "Esta red necesita la clave gratuita del NAP. Guárdala más abajo y vuelve a intentarlo."
            return@launch
        }
        SyncStatus.set(f.id, FeedSync.Queued)
        if (ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            notifications.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
        // Descargada a mano: vuelve a actualizarse sola.
        settings.setDeletedByUser(f.id, deleted = false)
        AutoSyncScheduler.download(context, listOf(f.id), wifiOnly = false, manual = true)
    }
    fun cancel() = scope.launch {
        AutoSyncScheduler.cancelDownloads(context, autoSync = settings.autoSync.first())
        SyncStatus.clearAllPending()
    }

    Column(Modifier.fillMaxSize()) {
        TopAppBar(title = { Text("Datos y ajustes") })
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            GlassCard(
                Modifier
                    .clip(RoundedCornerShape(24.dp))
                    .clickable(onClickLabel = "Cambiar la apariencia", role = Role.Button, onClick = onOpenAppearance),
            ) {
                Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Icon(Icons.Filled.Palette, contentDescription = null)
                    Column(Modifier.weight(1f).padding(start = 12.dp)) {
                        Text("Apariencia", style = MaterialTheme.typography.titleSmall)
                        Text(appearance.summary(), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null)
                }
            }
            Text(
                "Los horarios se descargan directamente de las fuentes oficiales de datos abiertos (o de una copia pública, si la oficial no los da) y se guardan en el móvil. " +
                    "El tiempo real se consulta cada vez que abres una pantalla. No hay servidor intermedio.",
                style = MaterialTheme.typography.bodySmall,
            )
            feeds.forEach { f ->
                val state = sync[f.id]
                FeedCard(
                    f,
                    state.takeUnless { it is FeedSync.Failed },
                    errors[f.id] ?: (state as? FeedSync.Failed)?.message,
                    feedNotes(
                        f.skippedRows.toLong(),
                        rejected[f.id]?.let { LocalDate.ofEpochDay(it + REJECT_COOLDOWN_DAYS) },
                        today = LocalDate.now(ZoneId.of("Europe/Madrid")),
                        // Las del NAP nunca se bajan solas, ni nada con la descarga automática apagada.
                        autoRetry = autoOn && !f.requiresNapKey,
                        fromMirror = f.fromMirror,
                    ),
                    onSync = { sync(f) },
                    onCancel = { cancel() },
                    onDelete = {
                    scope.launch {
                        errors.remove(f.id)
                        // Borrada a mano: no se vuelve a descargar sola. Se marca antes de borrar para
                        // que una descarga automática en curso ya no la vuelva a bajar.
                        settings.setDeletedByUser(f.id, deleted = true)
                        SyncStatus.clear(f.id)
                        runCatching { repo.deleteFeed(f.id); settings.setRejected(f.id, null) }.onFailure {
                            settings.setDeletedByUser(f.id, deleted = false)
                            errors[f.id] = "No se ha podido borrar: " + it.userMessage()
                        }
                        reload()
                    }
                    },
                )
            }
            GlassCard {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .toggleable(value = autoOn, role = Role.Switch, onValueChange = { on ->
                            scope.launch {
                                settings.setAutoSync(on)
                                if (on) {
                                    AutoSyncScheduler.schedulePeriodic(context)
                                    // Al encenderla, se baja ya lo que falte (solo con wifi).
                                    AutoSyncScheduler.runNow(context, wifiOnly = true)
                                } else {
                                    AutoSyncScheduler.cancelAll(context)
                                }
                            }
                        })
                        .padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f).padding(end = 12.dp)) {
                        Text("Actualizar horarios automáticamente", style = MaterialTheme.typography.titleSmall)
                        Text(
                            "Con wifi se descargan y se mantienen al día todas las redes, también los autobuses (en total, " +
                                "unos 180 MB de descarga), salvo las que piden la clave del NAP (esas, con «Actualizar»). " +
                                "Con datos móviles solo se bajan los trenes y metros, y antes se pregunta. " +
                                "Si falta espacio en el móvil, se espera a que lo haya. Al actualizar se borran los horarios anteriores para no llenar el móvil. " +
                                "Las redes que borres no se vuelven a descargar solas.",
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                    Switch(checked = autoOn, onCheckedChange = null)
                }
            }
            GlassCard {
                Column(Modifier.padding(12.dp)) {
                    Text("Días de horarios a guardar: $days", style = MaterialTheme.typography.titleSmall)
                    Slider(value = days.toFloat(), onValueChange = { scope.launch { settings.setDaysAhead(it.toInt()) } }, valueRange = 1f..14f, steps = 12)
                    Text("Más días ocupan más espacio. Actualiza los datos con regularidad.", style = MaterialTheme.typography.bodySmall)
                }
            }
            GlassCard {
                Row(
                    Modifier
                        .fillMaxWidth()
                        .toggleable(value = crtmOn, role = Role.Switch, onValueChange = { scope.launch { settings.setCrtmRealtime(it) } })
                        .padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(Modifier.weight(1f).padding(end = 12.dp)) {
                        Text("Tiempo real del CRTM", style = MaterialTheme.typography.titleSmall)
                        Text(
                            "Próximas llegadas de Metro, Metro Ligero, autobuses interurbanos y urbanos, y de la EMT si no " +
                                "tienes cuenta de MobilityLabs. Se consulta al abrir una parada y cada 30 segundos mientras la tienes en pantalla, enviando al CRTM solo el código de la parada. Es un servicio del CRTM sin " +
                                "documentar: puede cambiar o dejar de funcionar.",
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                    Switch(checked = crtmOn, onCheckedChange = null)
                }
            }
            EmtCard(repo, settings)
            NapCard(settings)
            AboutCard(
                onOpen = { url ->
                    val opened = openSafely { context.startActivity(Intent(Intent.ACTION_VIEW, url.toUri())) }
                    if (!opened) Toast.makeText(context, "No hay ninguna app para abrir el enlace", Toast.LENGTH_SHORT).show()
                },
                onOpenLicenses = onOpenLicenses,
            )
        }
    }
}

/**
 * Mientras se ve esta pantalla (credenciales), el sistema no permite capturas
 * ni la muestra en la vista de apps recientes.
 */
@Composable
private fun SecureWindow() {
    val view = LocalView.current
    DisposableEffect(view) {
        val window = view.context.findActivity()?.window
        window?.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        onDispose { window?.clearFlags(WindowManager.LayoutParams.FLAG_SECURE) }
    }
}

private tailrec fun Context.findActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}

/** Teclado de contraseña: sin sugerencias ni aprendizaje de lo que se escribe. */
private val SECRET_KEYBOARD = KeyboardOptions(keyboardType = KeyboardType.Password, autoCorrectEnabled = false)

private const val REENTER =
    "No se ha podido leer el valor guardado (por ejemplo, tras cambiar el bloqueo de pantalla o restaurar el móvil). Vuelve a introducirlo."

private val DATE_FMT = DateTimeFormatter.ofPattern("dd/MM/yyyy HH:mm")

@Composable
private fun FeedCard(
    f: FeedInfo,
    p: FeedSync?,
    error: String?,
    notes: List<String>,
    onSync: () -> Unit,
    onCancel: () -> Unit,
    onDelete: () -> Unit,
) {
    GlassCard {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Icon(modeIcon(f.mode), null)
                Column(Modifier.weight(1f)) {
                    Text(f.name, style = MaterialTheme.typography.titleSmall)
                    Text(
                        listOfNotNull(
                            f.operator,
                            "≈${f.approxSizeMb} MB",
                            if (f.realtime != uniffi.egtrans_core.RealtimeKind.NONE) "tiempo real" else null,
                            if (f.requiresNapKey) "requiere clave NAP" else null,
                        ).joinToString(" · "),
                        style = MaterialTheme.typography.labelSmall,
                    )
                }
                if (p == null) {
                    IconButton(onClick = onSync) {
                        if (f.installed) Icon(Icons.Filled.Refresh, "Actualizar") else Icon(Icons.Filled.CloudDownload, "Descargar")
                    }
                    if (f.installed) IconButton(onClick = onDelete) { Icon(Icons.Filled.Delete, "Borrar") }
                }
            }
            f.importedAt?.let {
                Text(
                    "Actualizado: " + DATE_FMT.format(Instant.ofEpochSecond(it).atZone(es.egtrans.app.ui.common.MADRID)),
                    style = MaterialTheme.typography.labelSmall,
                )
            }
            if (f.approximateCalendar) {
                Text(
                    "Aviso: la fuente publica un calendario caducado; los horarios se aproximan por día de la semana.",
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.tertiary,
                )
            }
            notes.forEach {
                Text(it, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.tertiary)
            }
            if (p != null) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        val stage = (p as? FeedSync.Running)?.stage ?: "en cola"
                        Text(
                            stage.replaceFirstChar { it.uppercase() } + "…",
                            style = MaterialTheme.typography.labelSmall,
                            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                        )
                        val fraction = (p as? FeedSync.Running)?.fraction
                        if (fraction != null) LinearProgressIndicator(progress = { fraction }, modifier = Modifier.fillMaxWidth())
                        else LinearProgressIndicator(Modifier.fillMaxWidth())
                    }
                    // Para todas las descargas, no solo esta: así lo dice TalkBack.
                    TextButton(
                        onClick = onCancel,
                        modifier = Modifier.semantics { contentDescription = "Cancelar todas las descargas" },
                    ) { Text("Cancelar") }
                }
            }
            error?.let {
                Text(
                    it,
                    color = MaterialTheme.colorScheme.error,
                    style = MaterialTheme.typography.bodySmall,
                    modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                )
            }
            Text(f.attribution + " · " + f.license, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
private fun EmtCard(repo: Repository, settings: SettingsStore) {
    val scope = rememberCoroutineScope()
    val savedEmail by settings.emtEmail.collectAsState(initial = "")
    val savedClientId by settings.emtClientId.collectAsState(initial = "")
    val has by settings.hasEmtCredentials.collectAsState(initial = false)
    val unreadable by settings.unreadableSecrets.collectAsState(initial = emptySet())
    var email by remember(savedEmail) { mutableStateOf(savedEmail) }
    var password by remember { mutableStateOf("") }
    var clientId by remember(savedClientId) { mutableStateOf(savedClientId) }
    var passKey by remember { mutableStateOf("") }
    var status by remember { mutableStateOf<String?>(null) }
    GlassCard {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("EMT Madrid: llegadas en tiempo real", style = MaterialTheme.typography.titleSmall)
            Text(
                "La EMT exige una cuenta gratuita de MobilityLabs (mobilitylabs.emtmadrid.es). Tus credenciales se cifran " +
                    "con el Keystore de Android y solo se envían a la EMT.",
                style = MaterialTheme.typography.bodySmall,
            )
            OutlinedTextField(email, { email = it }, label = { Text("Correo") }, singleLine = true, modifier = Modifier.fillMaxWidth(),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email))
            OutlinedTextField(password, { password = it }, label = { Text(if (has) "Contraseña (guardada)" else "Contraseña") }, singleLine = true,
                visualTransformation = PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth(),
                keyboardOptions = SECRET_KEYBOARD)
            if (Secret.EMT_PASSWORD in unreadable) Text(REENTER, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
            Text("O, si eres desarrollador, X-ClientId y passKey:", style = MaterialTheme.typography.labelSmall)
            OutlinedTextField(clientId, { clientId = it }, label = { Text("X-ClientId") }, singleLine = true, modifier = Modifier.fillMaxWidth(),
                keyboardOptions = KeyboardOptions(autoCorrectEnabled = false))
            OutlinedTextField(passKey, { passKey = it }, label = { Text("passKey") }, singleLine = true,
                visualTransformation = PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth(),
                keyboardOptions = SECRET_KEYBOARD)
            if (Secret.EMT_PASS_KEY in unreadable) Text(REENTER, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = {
                    scope.launch {
                        status = runCatching {
                            settings.saveEmt(email, password, clientId, passKey)
                            password = ""; passKey = ""
                            repo.emtLogout()
                            repo.checkEmt()
                        }.fold({ "Cuenta verificada correctamente." }, { it.userMessage() })
                    }
                }) { Text("Guardar y comprobar") }
                if (has) OutlinedButton(onClick = {
                    scope.launch {
                        status = runCatching {
                            settings.saveEmt("", "", "", "")
                            repo.emtLogout()
                            email = ""; clientId = ""
                        }.fold({ "Credenciales borradas." }, { it.userMessage() })
                    }
                }) {
                    Text("Borrar")
                }
            }
            status?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
        }
    }
}

@Composable
private fun NapCard(settings: SettingsStore) {
    val scope = rememberCoroutineScope()
    val has by settings.hasNapKey.collectAsState(initial = false)
    val unreadable by settings.unreadableSecrets.collectAsState(initial = emptySet())
    var key by remember { mutableStateOf("") }
    var status by remember { mutableStateOf<String?>(null) }
    GlassCard {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("Punto de Acceso Nacional (OUIGO, Metro de Granada…)", style = MaterialTheme.typography.titleSmall)
            Text(
                "Algunos operadores (OUIGO, Metro de Granada…) solo publican sus horarios en nap.transportes.gob.es, que pide una clave " +
                    "gratuita. No publican posición en tiempo real.",
                style = MaterialTheme.typography.bodySmall,
            )
            OutlinedTextField(key, { key = it }, label = { Text(if (has) "Clave guardada (escribe para cambiarla)" else "Clave API del NAP") },
                singleLine = true, visualTransformation = PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth(),
                keyboardOptions = SECRET_KEYBOARD)
            if (Secret.NAP_KEY in unreadable) Text(REENTER, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(onClick = {
                    scope.launch {
                        status = runCatching { settings.saveNapKey(key); key = "" }.fold({ "Clave guardada." }, { it.userMessage() })
                    }
                }, enabled = key.isNotBlank()) { Text("Guardar") }
                if (has) TextButton(onClick = {
                    scope.launch { status = runCatching { settings.saveNapKey("") }.fold({ "Clave borrada." }, { it.userMessage() }) }
                }) { Text("Borrar clave") }
            }
            status?.let { Text(it, style = MaterialTheme.typography.bodySmall) }
        }
    }
}

@Composable
private fun AboutCard(onOpen: (String) -> Unit, onOpenLicenses: () -> Unit) {
    GlassCard {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text("Acerca de EgTrans", style = MaterialTheme.typography.titleSmall)
            Text("Versión ${BuildConfig.VERSION_NAME} · núcleo ${coreVersion()}", style = MaterialTheme.typography.bodySmall)
            Text(
                "Software libre bajo licencia MIT o Apache-2.0, a tu elección. App independiente: no está afiliada ni " +
                    "patrocinada por Renfe, ADIF, CRTM, Metro de Madrid, EMT, el Ajuntament de València, la Generalitat " +
                    "Valenciana ni ningún otro operador o administración. Los datos pueden contener errores o retrasos; " +
                    "consulta siempre la información oficial.",
                style = MaterialTheme.typography.bodySmall,
            )
            Text(
                "Datos de transporte: Origen de los datos: Renfe Operadora · Powered by CRTM · Powered by EMT de Madrid · " +
                    "Powered by MITRAMS · Fuente de los datos: Ajuntament de València – Dades Obertes · Generalitat " +
                    "Valenciana – Dades Obertes (CC BY 4.0). Datos explotados (procesados) y modificados por EgTrans a " +
                    "partir de los originales.\n" +
                    "Mapas: © OpenMapTiles · Data from OpenStreetMap (ODbL) · teselas de OpenFreeMap · motor MapLibre.",
                style = MaterialTheme.typography.bodySmall,
            )
            TextButton(onClick = onOpenLicenses) { Text("Licencias de código abierto") }
            TextButton(onClick = { onOpen("https://github.com/Egt17baa/EgTrans/blob/main/DATA_SOURCES.md") }) { Text("Fuentes de datos y condiciones de uso") }
            TextButton(onClick = { onOpen("https://github.com/Egt17baa/EgTrans/blob/main/PRIVACY.md") }) { Text("Política de privacidad") }
            TextButton(onClick = { onOpen("https://www.openstreetmap.org/copyright") }) { Text("© OpenStreetMap") }
        }
    }
}
