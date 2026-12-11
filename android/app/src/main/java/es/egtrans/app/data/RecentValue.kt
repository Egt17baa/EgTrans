package es.egtrans.app.data

import android.os.SystemClock

/**
 * Último valor guardado, válido durante [ttlMillis]. Vive mientras viva el proceso
 * (no se escribe a disco): sirve para que una pantalla recupere su resultado al volver a ella.
 * Por defecto mide con el reloj monotónico, que no cambia si el usuario ajusta la hora.
 */
class RecentValue<T : Any>(
    private val ttlMillis: Long,
    private val clock: () -> Long = SystemClock::elapsedRealtime,
) {
    private var value: T? = null
    private var savedAt = 0L

    @Synchronized fun put(v: T) {
        value = v
        savedAt = clock()
    }

    @Synchronized fun get(): T? {
        val age = clock() - savedAt
        return value?.takeIf { age in 0..ttlMillis }
    }

    @Synchronized fun clear() {
        value = null
    }
}
