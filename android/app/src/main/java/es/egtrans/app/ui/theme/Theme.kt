package es.egtrans.app.ui.theme

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext

private val Granate = Color(0xFF8A1538)

private val Light = lightColorScheme(primary = Granate, secondary = Color(0xFF5B5F97), tertiary = Color(0xFF00796B))
private val Dark = darkColorScheme(primary = Color(0xFFFFB1C2), secondary = Color(0xFFC3C5FF), tertiary = Color(0xFF7FD6C6))

/** Colores semánticos para puntualidad. */
object Punctuality {
    val onTime = Color(0xFF2E7D32)
    val slight = Color(0xFFF9A825)
    val late = Color(0xFFC62828)
}

@Composable
fun EgTransTheme(content: @Composable () -> Unit) {
    val dark = isSystemInDarkTheme()
    val scheme = when {
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ->
            if (dark) dynamicDarkColorScheme(LocalContext.current) else dynamicLightColorScheme(LocalContext.current)
        dark -> Dark
        else -> Light
    }
    MaterialTheme(colorScheme = scheme, content = content)
}
