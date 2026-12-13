package es.egtrans.app.ui.common

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.DirectionsBus
import androidx.compose.material.icons.filled.DirectionsSubway
import androidx.compose.material.icons.filled.Train
import androidx.compose.material.icons.filled.Tram
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import es.egtrans.app.ui.theme.ColorMath
import es.egtrans.app.ui.theme.Punctuality
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.toArgb
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import uniffi.egtrans_core.TransportMode

val MADRID: ZoneId = ZoneId.of("Europe/Madrid")
private val HHMM = DateTimeFormatter.ofPattern("HH:mm")

fun hhmm(epoch: Long): String = HHMM.format(Instant.ofEpochSecond(epoch).atZone(MADRID))

fun nowEpoch(): Long = System.currentTimeMillis() / 1000

/** "ahora", "3 min", "1 h 05". */
fun minutesUntil(epoch: Long, now: Long = nowEpoch()): String {
    val m = ((epoch - now) / 60.0).let { kotlin.math.floor(it).toLong() }
    return when {
        m <= 0 -> "ahora"
        m < 60 -> "$m min"
        else -> "${m / 60} h ${"%02d".format(m % 60)}"
    }
}

/**
 * Abre un enlace en otra app sin cerrar EgTrans si no hay ninguna que pueda
 * abrirlo (móvil sin navegador) o el sistema no lo permite.
 */
fun openSafely(open: () -> Unit): Boolean = try {
    open()
    true
} catch (_: android.content.ActivityNotFoundException) {
    false
} catch (_: SecurityException) {
    false
}

fun parseColor(hex: String?, fallback: Color): Color = runCatching {
    val h = hex?.trim()?.removePrefix("#")?.takeIf { it.length == 6 } ?: return fallback
    Color(0xFF000000 or h.toLong(16))
}.getOrDefault(fallback)

fun modeIcon(mode: TransportMode): ImageVector = when (mode) {
    TransportMode.CERCANIAS, TransportMode.LARGA_DISTANCIA -> Icons.Filled.Train
    TransportMode.METRO -> Icons.Filled.DirectionsSubway
    TransportMode.METRO_LIGERO -> Icons.Filled.Tram
    TransportMode.BUS_URBANO, TransportMode.BUS_INTERURBANO -> Icons.Filled.DirectionsBus
}

fun modeName(mode: TransportMode): String = when (mode) {
    TransportMode.CERCANIAS -> "Cercanías"
    TransportMode.LARGA_DISTANCIA -> "Larga distancia"
    TransportMode.METRO -> "Metro"
    TransportMode.METRO_LIGERO -> "Metro Ligero"
    TransportMode.BUS_URBANO -> "Autobús urbano"
    TransportMode.BUS_INTERURBANO -> "Autobús interurbano"
}

/** Distintivo de línea con su color oficial. */
@Composable
fun LineBadge(line: String, color: String?, textColor: String?, modifier: Modifier = Modifier, small: Boolean = false) {
    val official = parseColor(color, MaterialTheme.colorScheme.primary)
    val dark = MaterialTheme.colorScheme.background.luminance() < 0.5f
    val bg = Color(ColorMath.readableBadge(official.toArgb(), dark))
    // Si se ha cambiado el gris, el texto del operador (blanco) ya no se leería.
    val fg = if (bg == official) parseColor(textColor, Color(ColorMath.onColor(bg.toArgb()))) else Color(ColorMath.onColor(bg.toArgb()))
    Box(
        modifier
            .widthIn(min = if (small) 26.dp else 40.dp)
            .background(bg, RoundedCornerShape(if (small) 6.dp else 8.dp))
            .padding(horizontal = if (small) 5.dp else 6.dp, vertical = if (small) 1.dp else 3.dp)
            .semantics { contentDescription = "Línea $line" },
        contentAlignment = Alignment.Center,
    ) {
        Text(
            line,
            color = fg,
            style = if (small) MaterialTheme.typography.labelSmall else MaterialTheme.typography.labelLarge,
            fontWeight = FontWeight.Bold,
            maxLines = 1,
        )
    }
}


/** Retraso en texto y color, accesible sin depender solo del color. */
@Composable
fun DelayText(delaySecs: Long?, modifier: Modifier = Modifier, cancelled: Boolean = false) {
    val (text, color) = when {
        cancelled -> "Cancelado" to Punctuality.late
        delaySecs == null -> return
        delaySecs < 60 -> "Puntual" to Punctuality.onTime
        delaySecs < 300 -> "+${delaySecs / 60} min" to Punctuality.slight
        else -> "+${delaySecs / 60} min" to Punctuality.late
    }
    Text(text, color = color, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold, modifier = modifier)
}

@Composable
fun EmptyState(title: String, body: String, action: String? = null, onAction: () -> Unit = {}) {
    Column(
        Modifier.fillMaxSize().padding(32.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(title, style = MaterialTheme.typography.titleMedium, textAlign = TextAlign.Center)
        Text(body, style = MaterialTheme.typography.bodyMedium, textAlign = TextAlign.Center, color = MaterialTheme.colorScheme.onSurfaceVariant)
        if (action != null) Button(onClick = onAction) { Text(action) }
    }
}
