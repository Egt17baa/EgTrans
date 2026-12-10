package es.egtrans.app.ui.settings

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Avisos de copyright y licencias de terceros (obligatorios al distribuir el APK). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LicensesScreen(onBack: () -> Unit) {
    val context = LocalContext.current
    var blocks by remember { mutableStateOf<List<String>>(emptyList()) }
    LaunchedEffect(Unit) {
        blocks = withContext(Dispatchers.IO) {
            val own = context.assets.open("licenses/egtrans.txt").bufferedReader().readText()
            val third = context.assets.open("licenses/third_party.txt").bufferedReader().readText()
            // Bloques de tamaño moderado para que la lista sea fluida.
            listOf(own) + third.split("\n### ").mapIndexed { i, s -> if (i == 0) s else "### $s" }
        }
    }
    Column(Modifier.fillMaxSize()) {
        TopAppBar(
            title = { Text("Licencias de código abierto") },
            navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Volver") } },
        )
        LazyColumn(Modifier.fillMaxSize().padding(horizontal = 12.dp)) {
            items(blocks) { b ->
                Text(b, style = MaterialTheme.typography.bodySmall, fontFamily = FontFamily.Monospace, modifier = Modifier.padding(vertical = 6.dp))
            }
        }
    }
}
