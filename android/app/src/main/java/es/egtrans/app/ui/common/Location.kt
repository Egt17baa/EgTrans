package es.egtrans.app.ui.common

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationManager
import androidx.core.content.ContextCompat
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlin.coroutines.resume

fun hasLocationPermission(c: Context) =
    ContextCompat.checkSelfPermission(c, Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED ||
        ContextCompat.checkSelfPermission(c, Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED

/** Ubicación con el LocationManager del sistema (sin Google Play Services). */
@SuppressLint("MissingPermission")
suspend fun currentLocation(c: Context): Location? {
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
