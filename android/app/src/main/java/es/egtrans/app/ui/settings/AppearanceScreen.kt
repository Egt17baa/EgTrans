package es.egtrans.app.ui.settings

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import es.egtrans.app.data.SettingsStore
import es.egtrans.app.ui.common.DelayText
import es.egtrans.app.ui.common.LineBadge
import es.egtrans.app.ui.theme.AppearanceSettings
import es.egtrans.app.ui.theme.ColorMath
import es.egtrans.app.ui.theme.GlassCard
import es.egtrans.app.ui.theme.GlassStyle
import es.egtrans.app.ui.theme.LocalIsDark
import es.egtrans.app.ui.theme.PaletteColors
import es.egtrans.app.ui.theme.PaletteId
import es.egtrans.app.ui.theme.ThemeMode
import es.egtrans.app.ui.theme.glassRow
import es.egtrans.app.ui.theme.glassTokens
import es.egtrans.app.ui.theme.paletteFor
import kotlinx.coroutines.launch

/** Resumen corto de la apariencia, para la tarjeta de Ajustes. */
fun AppearanceSettings.summary(): String = "${mode.label} · ${style.label} · ${palette.label}"

/** Ajustes → Apariencia: modo, estilo de los paneles y paleta, con vista previa en vivo. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AppearanceScreen(settings: SettingsStore, onBack: () -> Unit) {
    val scope = rememberCoroutineScope()
    val current by settings.appearance.collectAsState(initial = AppearanceSettings())
    fun update(change: (AppearanceSettings) -> AppearanceSettings) = scope.launch { settings.updateAppearance(change) }

    Column(Modifier.fillMaxSize()) {
        TopAppBar(
            title = { Text("Apariencia") },
            navigationIcon = {
                IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Atrás") }
            },
        )
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            PreviewCard()

            Section("Modo") {
                SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth().padding(horizontal = 12.dp)) {
                    ThemeMode.entries.forEachIndexed { i, m ->
                        SegmentedButton(
                            selected = current.mode == m,
                            onClick = { update { it.copy(mode = m) } },
                            shape = SegmentedButtonDefaults.itemShape(i, ThemeMode.entries.size),
                        ) { Text(m.label, maxLines = 2, textAlign = TextAlign.Center, style = MaterialTheme.typography.labelMedium) }
                    }
                }
            }

            Section("Estilo de los paneles") {
                Row(
                    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp).selectableGroup(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    GlassStyle.entries.forEach { s ->
                        StyleOption(s, selected = current.style == s, onClick = { update { it.copy(style = s) } })
                    }
                }
            }

            Section("Paleta") {
                Row(
                    Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp).selectableGroup(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    PaletteId.entries.forEach { p ->
                        PaletteOption(p, current.customSeed, selected = current.palette == p, onClick = { update { it.copy(palette = p) } })
                    }
                }
                if (current.palette == PaletteId.CUSTOM) {
                    CustomColorPicker(current.customSeed, onPick = { seed -> update { it.copy(customSeed = seed) } })
                }
            }
        }
    }
}

@Composable
private fun Section(title: String, content: @Composable () -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(title, style = MaterialTheme.typography.titleSmall, modifier = Modifier.padding(horizontal = 16.dp))
        content()
    }
}

/** Una tarjeta y una fila de salida dibujadas con los componentes reales. */
@Composable
private fun PreviewCard() {
    GlassCard(Modifier.padding(horizontal = 12.dp)) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text("Vista previa", style = MaterialTheme.typography.titleSmall)
            Text("Próximas salidas en Aluche", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Row(Modifier.fillMaxWidth().glassRow().padding(12.dp), verticalAlignment = Alignment.CenterVertically) {
            LineBadge("5", "#96C11F", "#000000")
            Spacer(Modifier.width(10.dp))
            Text("Casa de Campo", style = MaterialTheme.typography.titleSmall, modifier = Modifier.weight(1f))
            Column(horizontalAlignment = Alignment.End) {
                Text("2 min", style = MaterialTheme.typography.titleSmall)
                DelayText(0)
            }
        }
        Spacer(Modifier.height(8.dp))
    }
}

/** Ficha de un estilo con una muestra del panel sobre el fondo de la paleta activa. */
@Composable
private fun StyleOption(style: GlassStyle, selected: Boolean, onClick: () -> Unit) {
    val colors = es.egtrans.app.ui.theme.LocalPalette.current
    val dark = LocalIsDark.current
    val tokens = remember(style, colors, dark) { glassTokens(style, colors, dark) }
    val outline = if (selected) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outlineVariant
    Column(
        Modifier
            .sizeIn(minWidth = 84.dp, minHeight = 48.dp)
            .clip(RoundedCornerShape(16.dp))
            .border(if (selected) 2.dp else 1.dp, outline, RoundedCornerShape(16.dp))
            .selectable(selected = selected, onClick = onClick, role = Role.RadioButton)
            .padding(8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Box(Modifier.size(width = 68.dp, height = 44.dp)) {
            Backdrop(colors, Modifier.fillMaxSize())
            Box(
                Modifier
                    .padding(8.dp)
                    .fillMaxSize()
                    .background(Color(tokens.fill), RoundedCornerShape(8.dp))
                    .border(1.dp, (if (dark) Color.White else MaterialTheme.colorScheme.onSurface).copy(alpha = 0.5f * tokens.borderAlpha), RoundedCornerShape(8.dp)),
            )
        }
        Text(style.label, style = MaterialTheme.typography.labelMedium, maxLines = 1)
    }
}

/** Miniatura del fondo: el degradado de la paleta con sus luces. */
@Composable
private fun Backdrop(p: PaletteColors, modifier: Modifier) {
    Canvas(modifier) {
        drawRoundRect(Brush.verticalGradient(listOf(Color(p.bgTop), Color(p.bgBottom))), cornerRadius = androidx.compose.ui.geometry.CornerRadius(10.dp.toPx()))
        val g = p.glows.firstOrNull() ?: return@Canvas
        drawCircle(
            Brush.radialGradient(listOf(Color(g.first).copy(alpha = g.second), Color.Transparent), center = Offset(size.width * 0.2f, size.height * 0.2f), radius = size.width * 0.7f),
            radius = size.width * 0.7f,
            center = Offset(size.width * 0.2f, size.height * 0.2f),
        )
    }
}

/** Círculo con los tres acentos de una paleta y su nombre debajo. */
@Composable
private fun PaletteOption(id: PaletteId, customSeed: Int, selected: Boolean, onClick: () -> Unit) {
    val dark = LocalIsDark.current
    val colors = remember(id, customSeed, dark) { paletteFor(id, customSeed).let { if (dark) it.dark else it.light } }
    val ring = if (selected) MaterialTheme.colorScheme.onSurface else Color.Transparent
    Column(
        Modifier
            .sizeIn(minWidth = 64.dp, minHeight = 48.dp)
            .clip(RoundedCornerShape(12.dp))
            .selectable(selected = selected, onClick = onClick, role = Role.RadioButton)
            .padding(4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Box(
            Modifier
                .size(48.dp)
                .border(3.dp, ring, CircleShape)
                .padding(5.dp)
                .background(
                    Brush.sweepGradient(listOf(Color(colors.primary), Color(colors.secondary), Color(colors.tertiary), Color(colors.primary))),
                    CircleShape,
                ),
        )
        Text(id.label, style = MaterialTheme.typography.labelSmall, maxLines = 1, textAlign = TextAlign.Center)
    }
}

private const val SATURATION = 0.75f

/** Nombre de cada uno de los 12 tonos (cada 30°), para el lector de pantalla. */
private val HUE_NAMES = listOf(
    "Rojo", "Naranja", "Amarillo", "Lima", "Verde", "Verde esmeralda",
    "Turquesa", "Azul celeste", "Azul", "Añil", "Violeta", "Rosa",
)

/** 12 tonos (cada 30°) y un deslizador de luminosidad para la paleta personalizada. */
@Composable
private fun CustomColorPicker(seed: Int, onPick: (Int) -> Unit) {
    val hsl = remember(seed) { ColorMath.toHsl(seed) }
    var lightness by remember(seed) { mutableFloatStateOf(hsl[2].coerceIn(0.35f, 0.65f)) }
    val selectedHue = (Math.round(hsl[0] / 30f) * 30) % 360
    Column(Modifier.padding(horizontal = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("Color principal", style = MaterialTheme.typography.labelLarge)
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).selectableGroup(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            (0 until 12).forEach { i ->
                val hue = i * 30
                val color = ColorMath.hsl(hue.toFloat(), SATURATION, lightness)
                val selected = hue == selectedHue
                Box(
                    Modifier
                        .size(48.dp)
                        .selectable(selected = selected, onClick = { onPick(color) }, role = Role.RadioButton)
                        .semantics { contentDescription = HUE_NAMES[i] }
                        .border(if (selected) 3.dp else 0.dp, if (selected) MaterialTheme.colorScheme.onSurface else Color.Transparent, CircleShape)
                        .padding(6.dp)
                        .background(Color(color), CircleShape),
                )
            }
        }
        Text("Luminosidad", style = MaterialTheme.typography.labelLarge)
        Slider(
            value = lightness,
            onValueChange = { lightness = it },
            onValueChangeFinished = { onPick(ColorMath.hsl(hsl[0], SATURATION, lightness)) },
            valueRange = 0.35f..0.65f,
            modifier = Modifier.semantics { contentDescription = "Luminosidad del color principal" },
        )
        Text(
            "Los colores del texto y de la puntualidad se ajustan solos para que se lean bien.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}
