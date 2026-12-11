package es.egtrans.app.ui.stops

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Clear
import androidx.compose.material.icons.filled.MyLocation
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Star
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import es.egtrans.app.data.Repository
import es.egtrans.app.data.SettingsStore
import es.egtrans.app.data.userMessage
import es.egtrans.app.ui.common.EmptyState
import es.egtrans.app.ui.common.LineBadge
import es.egtrans.app.ui.common.modeIcon
import es.egtrans.app.ui.common.modeName
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import uniffi.egtrans_core.StopInfo
import kotlin.coroutines.resume
import es.egtrans.app.ui.theme.glassRow

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun StopsScreen(repo: Repository, settings: SettingsStore, onOpenStop: (String, String) -> Unit, onGoToData: () -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var query by rememberSaveable { mutableStateOf("") }
    // Al volver a la pestaña se recuperan las últimas paradas cercanas (10 min) sin pedir otra vez la ubicación.
    val recent = remember { if (query.isBlank()) repo.recentNearby.get() else null }
    var results by remember { mutableStateOf(recent ?: emptyList()) }
    var title by remember { mutableStateOf(if (recent != null) NEARBY else null) }
    var loading by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var anyFeed by remember { mutableStateOf(true) }
    val favorites by settings.favorites.collectAsState(initial = emptyList())

    LaunchedEffect(Unit) { anyFeed = runCatching { repo.feeds().any { it.installed } }.getOrDefault(true) }

    LaunchedEffect(query) {
        if (query.isBlank()) {
            val near = repo.recentNearby.get()
            if (near != null) {
                results = near
                title = NEARBY
            } else if (title != NEARBY) {
                results = emptyList()
            }
            return@LaunchedEffect
        }
        delay(250) // espera a que el usuario deje de escribir
        loading = true
        runCatching { repo.search(query) }
            .onSuccess { results = it; title = "Resultados"; error = null }
            .onFailure { error = it.userMessage() }
        loading = false
    }

    fun searchNearby() = scope.launch {
        loading = true
        val loc = currentLocation(context)
        if (loc == null) {
            error = "No se ha podido obtener tu ubicación. Activa la ubicación del dispositivo."
        } else {
            runCatching { repo.nearby(loc.latitude, loc.longitude) }
                .onSuccess {
                    repo.recentNearby.put(it)
                    results = it
                    title = NEARBY
                    query = ""
                    error = null
                }
                .onFailure { error = it.userMessage() }
        }
        loading = false
    }

    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { granted ->
        if (granted.values.any { it }) searchNearby() else error = "Sin permiso de ubicación no se pueden buscar paradas cercanas."
    }

    Column(Modifier.fillMaxSize()) {
        TopAppBar(title = { Text("Paradas y estaciones") })
        OutlinedTextField(
            value = query,
            onValueChange = { query = it },
            leadingIcon = { Icon(Icons.Filled.Search, null) },
            trailingIcon = {
                if (query.isNotEmpty()) IconButton(onClick = { query = "" }) { Icon(Icons.Filled.Clear, "Borrar") }
            },
            placeholder = { Text("Estación, parada o código EMT") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp),
        )
        TextButton(
            onClick = {
                if (hasLocationPermission(context)) searchNearby()
                else permission.launch(arrayOf(Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION))
            },
            modifier = Modifier.padding(horizontal = 4.dp),
        ) {
            Icon(Icons.Filled.MyLocation, null)
            Text("  Paradas cercanas")
        }
        if (loading) LinearProgressIndicator(Modifier.fillMaxWidth())
        error?.let { Text(it, color = MaterialTheme.colorScheme.error, modifier = Modifier.padding(12.dp)) }

        if (!anyFeed) {
            EmptyState(
                "Descarga los horarios",
                "Para buscar paradas primero descarga los datos de las redes que uses (Cercanías, Metro, EMT...).",
                "Ir a Datos",
                onGoToData,
            )
            return@Column
        }

        LazyColumn(Modifier.fillMaxSize()) {
            if (showFavorites(query, results.size, favorites.size)) {
                item { SectionTitle("Favoritas") }
                items(favorites, key = { "fav:${it.feedId}:${it.stopId}" }) { f ->
                    ListItem(
                        modifier = Modifier.glassRow().clickable { onOpenStop(f.feedId, f.stopId) },
                        leadingContent = { Icon(Icons.Filled.Star, null, tint = MaterialTheme.colorScheme.primary) },
                        headlineContent = { Text(f.name) },
                    )
                }
            }
            if (results.isNotEmpty()) item { SectionTitle(title ?: "") }
            items(results, key = { "${it.feedId}:${it.stopId}" }) { s -> StopRow(s) { onOpenStop(s.feedId, s.stopId) } }
            if (results.isEmpty() && query.length >= 3 && !loading) {
                item { EmptyState("Sin resultados", "Comprueba que has descargado los datos de esa red en «Datos».") }
            }
        }
    }
}

@Composable
private fun SectionTitle(t: String) {
    Text(t, style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary, modifier = Modifier.padding(16.dp, 12.dp, 16.dp, 4.dp))
}

@Composable
private fun StopRow(s: StopInfo, onClick: () -> Unit) {
    ListItem(
        modifier = Modifier.glassRow().clickable(onClick = onClick),
        leadingContent = { Icon(modeIcon(s.mode), contentDescription = modeName(s.mode)) },
        headlineContent = { Text(s.name) },
        supportingContent = {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    listOfNotNull(modeName(s.mode), s.code?.let { "Cód. $it" }, s.distanceM?.let { "${it.toInt()} m" }).joinToString(" · "),
                    style = MaterialTheme.typography.labelMedium,
                )
                if (s.lines.isNotEmpty()) {
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        s.lines.forEach { LineBadge(it, null, null) }
                    }
                }
            }
        },
    )
}

private const val NEARBY = "Cerca de ti"

/** Las favoritas se ven siempre que no se esté buscando, también encima de las paradas cercanas. */
internal fun showFavorites(query: String, results: Int, favorites: Int): Boolean = query.isBlank() && favorites > 0

private fun hasLocationPermission(c: Context) =
    ContextCompat.checkSelfPermission(c, Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED ||
        ContextCompat.checkSelfPermission(c, Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED

/** Ubicación con el LocationManager del sistema (sin Google Play Services). */
@SuppressLint("MissingPermission")
private suspend fun currentLocation(c: Context): Location? {
    if (!hasLocationPermission(c)) return null
    val lm = c.getSystemService(LocationManager::class.java) ?: return null
    val providers = lm.getProviders(true)
    val last = providers.mapNotNull { runCatching { lm.getLastKnownLocation(it) }.getOrNull() }
        .maxByOrNull { it.time }
    if (last != null && System.currentTimeMillis() - last.time < 5 * 60_000) return last
    val provider = when {
        LocationManager.FUSED_PROVIDER in providers -> LocationManager.FUSED_PROVIDER
        LocationManager.NETWORK_PROVIDER in providers -> LocationManager.NETWORK_PROVIDER
        LocationManager.GPS_PROVIDER in providers -> LocationManager.GPS_PROVIDER
        else -> return last
    }
    return suspendCancellableCoroutine { cont ->
        val signal = android.os.CancellationSignal()
        cont.invokeOnCancellation { signal.cancel() }
        lm.getCurrentLocation(provider, signal, c.mainExecutor) { loc -> cont.resume(loc ?: last) }
    }
}
