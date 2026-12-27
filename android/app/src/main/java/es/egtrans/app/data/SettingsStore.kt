package es.egtrans.app.data

import android.content.Context
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.intPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.core.stringSetPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import es.egtrans.app.ui.theme.AppearanceSettings
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import androidx.datastore.preferences.core.MutablePreferences
import androidx.datastore.preferences.core.Preferences
import uniffi.egtrans_core.EmtCredentials

private val Context.dataStore by preferencesDataStore(name = "ajustes")

data class FavoriteStop(val feedId: String, val stopId: String, val name: String) {
    fun encode() = listOf(feedId, stopId, name).joinToString(SEP)

    companion object {
        private const val SEP = "\u001F"
        fun decode(s: String): FavoriteStop? = s.split(SEP).takeIf { it.size == 3 }?.let { FavoriteStop(it[0], it[1], it[2]) }
    }
}

/** Redes retiradas del catálogo: sus favoritas y trayectos guardados ya no se pueden abrir. */
val RETIRED_FEEDS = setOf("tmb-metro", "metro-bilbao")

/** Secretos que la app guarda cifrados (nombre de campo = AAD del cifrado). */
enum class Secret(val field: String, internal val key: Preferences.Key<String>, internal val legacyKey: Preferences.Key<String>) {
    EMT_PASSWORD("emt_password", stringPreferencesKey("emt_password_v2"), stringPreferencesKey("emt_password_enc")),
    EMT_PASS_KEY("emt_pass_key", stringPreferencesKey("emt_pass_key_v2"), stringPreferencesKey("emt_pass_key_enc")),
    NAP_KEY("nap_key", stringPreferencesKey("nap_key_v2"), stringPreferencesKey("nap_key_enc")),
}

/** Ajustes del Metro de Barcelona (TMB), retirado en la 0.7.0: se borran al arrancar. */
private val RETIRED_KEYS = listOf(
    stringPreferencesKey("tmb_app_id"),
    stringPreferencesKey("tmb_app_key_v2"),
    stringPreferencesKey("tmb_app_key_enc"),
)
private const val RETIRED_SECRET = "tmb_app_key"

class SettingsStore(private val context: Context) {
    private object K {
        val emtEmail = stringPreferencesKey("emt_email")
        val emtClientId = stringPreferencesKey("emt_client_id")
        val favorites = stringSetPreferencesKey("favoritos")
        val daysAhead = intPreferencesKey("dias_horarios")
        val crtmRealtime = booleanPreferencesKey("crtm_tiempo_real")
        val themeMode = stringPreferencesKey("apariencia_modo")
        val glassStyle = stringPreferencesKey("apariencia_estilo")
        val palette = stringPreferencesKey("apariencia_paleta")
        val customSeed = stringPreferencesKey("apariencia_color")
        val recentTrips = stringPreferencesKey("planificador_recientes")
        val autoSync = booleanPreferencesKey("auto_sync")
        val autoInitialDone = booleanPreferencesKey("auto_inicial_hecha")
        val deletedByUser = stringSetPreferencesKey("redes_borradas_a_mano")
        val noSpace = stringSetPreferencesKey("redes_sin_espacio")
        val rejected = stringSetPreferencesKey("redes_rechazadas")
        val mobileDownloadOk = booleanPreferencesKey("descarga_datos_moviles")
        val wifiOnlyInitial = booleanPreferencesKey("descarga_inicial_solo_wifi")

        /** Secretos guardados que no se han podido descifrar y hay que volver a pedir. */
        val unreadable = stringSetPreferencesKey("secretos_ilegibles")
    }

    private val migration = Mutex()

    @Volatile private var migrated = false

    private val data get() = context.dataStore.data.onStart { ensureMigrated() }

    val favorites: Flow<List<FavoriteStop>> = data.map { p ->
        p[K.favorites].orEmpty().mapNotNull(FavoriteStop::decode).filter { it.feedId !in RETIRED_FEEDS }.sortedBy { it.name }
    }

    val emtEmail: Flow<String> = data.map { it[K.emtEmail].orEmpty() }
    val emtClientId: Flow<String> = data.map { it[K.emtClientId].orEmpty() }
    val hasEmtCredentials: Flow<Boolean> = data.map {
        (!it[K.emtEmail].isNullOrBlank() && it[Secret.EMT_PASSWORD.key] != null) ||
            (!it[K.emtClientId].isNullOrBlank() && it[Secret.EMT_PASS_KEY.key] != null)
    }
    val hasNapKey: Flow<Boolean> = data.map { it[Secret.NAP_KEY.key] != null }
    val daysAhead: Flow<Int> = data.map { it[K.daysAhead] ?: 3 }

    /** Trayectos buscados hace poco en el planificador (el último, primero). */
    val recentTrips: Flow<List<RecentTrip>> = data.map { RecentTrips.without(RecentTrips.decode(it[K.recentTrips].orEmpty()), RETIRED_FEEDS) }

    suspend fun addRecentTrip(t: RecentTrip) {
        context.dataStore.edit {
            it[K.recentTrips] = RecentTrips.encode(RecentTrips.add(RecentTrips.decode(it[K.recentTrips].orEmpty()), t))
        }
    }

    /** Descarga y actualización automáticas de horarios (activado por defecto). */
    val autoSync: Flow<Boolean> = data.map { it[K.autoSync] ?: true }
    val autoInitialDone: Flow<Boolean> = data.map { it[K.autoInitialDone] ?: false }

    /** Redes que el usuario borró a mano: no se vuelven a descargar solas. */
    val deletedByUser: Flow<Set<String>> = data.map { it[K.deletedByUser].orEmpty() }

    /** Redes que la última descarga automática no bajó por falta de espacio. */
    val noSpace: Flow<Set<String>> = data.map { it[K.noSpace].orEmpty() }

    /** Redes cuya fuente publicó datos no válidos, con el día (epoch) del rechazo. */
    val rejected: Flow<Map<String, Long>> = data.map { p ->
        p[K.rejected].orEmpty().mapNotNull { entry ->
            val (id, day) = entry.split('=', limit = 2).takeIf { it.size == 2 } ?: return@mapNotNull null
            day.toLongOrNull()?.let { id to it }
        }.toMap()
    }

    /** Rechazada hoy ([epochDay]) o, con null, ya no está rechazada. */
    suspend fun setRejected(feedId: String, epochDay: Long?) {
        context.dataStore.edit {
            val rest = it[K.rejected].orEmpty().filterNot { e -> e.startsWith("$feedId=") }.toSet()
            it[K.rejected] = if (epochDay == null) rest else rest + "$feedId=$epochDay"
        }
    }

    /** El usuario aceptó la descarga inicial por datos móviles. */
    val mobileDownloadOk: Flow<Boolean> = data.map { it[K.mobileDownloadOk] ?: false }

    /** El usuario prefirió esperar al wifi para la descarga inicial. */
    val wifiOnlyInitial: Flow<Boolean> = data.map { it[K.wifiOnlyInitial] ?: false }

    suspend fun setAutoSync(on: Boolean) {
        context.dataStore.edit { it[K.autoSync] = on }
    }

    suspend fun setAutoInitialDone() {
        context.dataStore.edit { it[K.autoInitialDone] = true }
    }

    suspend fun setInitialDownloadChoice(mobileOk: Boolean) {
        context.dataStore.edit {
            it[K.mobileDownloadOk] = mobileOk
            it[K.wifiOnlyInitial] = !mobileOk
        }
    }

    suspend fun setNoSpace(feeds: Set<String>) {
        context.dataStore.edit { it[K.noSpace] = feeds }
    }

    /** Borrada a mano (true) o descargada a mano (false). */
    suspend fun setDeletedByUser(feedId: String, deleted: Boolean) {
        context.dataStore.edit {
            val cur = it[K.deletedByUser].orEmpty()
            it[K.deletedByUser] = if (deleted) cur + feedId else cur - feedId
        }
    }

    /** Llegadas en tiempo real del CRTM (activado por defecto). */
    val crtmRealtime: Flow<Boolean> = data.map { it[K.crtmRealtime] ?: true }

    suspend fun setCrtmRealtime(on: Boolean) {
        context.dataStore.edit { it[K.crtmRealtime] = on }
    }

    /** Secretos que hay que volver a introducir (clave perdida o dato dañado). */
    val unreadableSecrets: Flow<Set<Secret>> = data.map { p ->
        p[K.unreadable].orEmpty().mapNotNull { f -> Secret.entries.firstOrNull { it.field == f } }.toSet()
    }

    suspend fun toggleFavorite(f: FavoriteStop) {
        context.dataStore.edit { p ->
            val cur = p[K.favorites].orEmpty()
            val existing = cur.firstOrNull { FavoriteStop.decode(it)?.let { x -> x.feedId == f.feedId && x.stopId == f.stopId } == true }
            p[K.favorites] = if (existing != null) cur - existing else cur + f.encode()
        }
    }

    /**
     * Guarda las credenciales de la EMT. Un campo secreto vacío conserva el valor
     * guardado. Lanza [SecretStorageException] si no se puede cifrar: entonces no
     * se guarda nada.
     */
    suspend fun saveEmt(email: String, password: String, clientId: String, passKey: String) {
        ensureMigrated()
        // Se cifra antes de abrir la transacción: si falla, no se escribe nada.
        val encPassword = password.takeIf { it.isNotEmpty() }?.let { SecretBox.current.encrypt(Secret.EMT_PASSWORD.field, it) }
        val encPassKey = passKey.trim().takeIf { it.isNotEmpty() }?.let { SecretBox.current.encrypt(Secret.EMT_PASS_KEY.field, it) }
        context.dataStore.edit { p ->
            setOrRemove(p, K.emtEmail, email.trim())
            setOrRemove(p, K.emtClientId, clientId.trim())
            encPassword?.let { store(p, Secret.EMT_PASSWORD, it) }
            encPassKey?.let { store(p, Secret.EMT_PASS_KEY, it) }
            if (email.isBlank()) remove(p, Secret.EMT_PASSWORD)
            if (clientId.isBlank()) remove(p, Secret.EMT_PASS_KEY)
        }
    }

    /** Guarda (o borra, si está vacía) la clave del NAP. Lanza [SecretStorageException]. */
    suspend fun saveNapKey(key: String) {
        ensureMigrated()
        val enc = key.trim().takeIf { it.isNotEmpty() }?.let { SecretBox.current.encrypt(Secret.NAP_KEY.field, it) }
        context.dataStore.edit { p -> if (enc == null) remove(p, Secret.NAP_KEY) else store(p, Secret.NAP_KEY, enc) }
    }

    /**
     * Modo, estilo y paleta elegidos (valores por defecto si no hay nada guardado). La lee la
     * raíz de la app: si el fichero de ajustes no se puede leer, se usa la apariencia por
     * defecto en vez de cerrar la app.
     */
    val appearance: Flow<AppearanceSettings> =
        // Sin la migración de secretos: la apariencia no la necesita y se lee al arrancar.
        context.dataStore.data.map(::appearanceOf).catch { emit(AppearanceSettings()) }

    /** La apariencia guardada para el primer fotograma, sin esperar más de [timeoutMs]. */
    suspend fun initialAppearance(timeoutMs: Long = 300): AppearanceSettings =
        withTimeoutOrNull(timeoutMs) { appearance.first() } ?: AppearanceSettings()

    private fun appearanceOf(p: Preferences) =
        AppearanceSettings.fromStored(p[K.themeMode], p[K.glassStyle], p[K.palette], p[K.customSeed])

    /** Cambia la apariencia a partir de la guardada, en una sola escritura (no se pierden toques seguidos). */
    suspend fun updateAppearance(change: (AppearanceSettings) -> AppearanceSettings) {
        context.dataStore.edit {
            val value = change(appearanceOf(it))
            it[K.themeMode] = value.mode.name
            it[K.glassStyle] = value.style.name
            it[K.palette] = value.palette.name
            it[K.customSeed] = AppearanceSettings.opaque(value.customSeed).toString()
        }
    }

    suspend fun setDaysAhead(days: Int) {
        context.dataStore.edit { it[K.daysAhead] = days.coerceIn(1, 14) }
    }

    suspend fun emtCredentials(): EmtCredentials {
        val p = data.first()
        return EmtCredentials(
            email = p[K.emtEmail],
            password = open(Secret.EMT_PASSWORD),
            clientId = p[K.emtClientId],
            passKey = open(Secret.EMT_PASS_KEY),
        )
    }

    suspend fun napKey(): String? = open(Secret.NAP_KEY)

    /** Descifra un secreto. Si no se puede, lo borra y lo marca para pedirlo de nuevo. */
    private suspend fun open(secret: Secret): String? {
        val enc = data.first()[secret.key] ?: return null
        return when (val o = SecretBox.current.decrypt(secret.field, enc)) {
            is Opened.Ok -> o.value
            is Opened.Unreadable -> {
                context.dataStore.edit { p ->
                    if (p[secret.key] == enc) {
                        p.remove(secret.key)
                        p[K.unreadable] = p[K.unreadable].orEmpty() + secret.field
                    }
                }
                null
            }
        }
    }

    /**
     * Pasa los secretos del formato v1 (clave `egtrans_secrets_v1`, sin AAD) al
     * v2 y, cuando ya no queda ninguno, borra la clave antigua del Keystore.
     */
    private suspend fun ensureMigrated() {
        if (migrated) return
        migration.withLock {
            if (migrated) return
            val p = context.dataStore.data.first()
            val pending = Secret.entries.mapNotNull { s -> p[s.legacyKey]?.let { s to it } }
            if (pending.isNotEmpty()) {
                // Cifrado fuera de la transacción. null = no se pudo leer; fallo al
                // cifrar = se deja el dato antiguo para reintentar en otro arranque.
                val results = pending.mapNotNull { (s, old) ->
                    when (val o = SecretBox.legacy.decryptLegacy(old)) {
                        is Opened.Ok -> runCatching { SecretBox.current.encrypt(s.field, o.value) }.getOrNull()?.let { s to it }
                        is Opened.Unreadable -> s to null
                    }
                }
                context.dataStore.edit { e ->
                    for ((s, enc) in results) {
                        e.remove(s.legacyKey)
                        if (enc != null) e[s.key] = enc else e[K.unreadable] = e[K.unreadable].orEmpty() + s.field
                    }
                }
            }
            val retired = context.dataStore.data.first().let { q ->
                RETIRED_KEYS.any { q[it] != null } || RETIRED_SECRET in q[K.unreadable].orEmpty()
            }
            if (retired) {
                context.dataStore.edit { e ->
                    RETIRED_KEYS.forEach { e.remove(it) }
                    e[K.unreadable] = e[K.unreadable].orEmpty() - RETIRED_SECRET
                }
            }
            val left = context.dataStore.data.first().let { q -> Secret.entries.any { q[it.legacyKey] != null } }
            if (!left) SecretBox.deleteLegacyKey()
            migrated = true
        }
    }

    private fun store(p: MutablePreferences, s: Secret, enc: String) {
        p[s.key] = enc
        p[K.unreadable] = p[K.unreadable].orEmpty() - s.field
    }

    private fun remove(p: MutablePreferences, s: Secret) {
        p.remove(s.key)
        p[K.unreadable] = p[K.unreadable].orEmpty() - s.field
    }

    private fun setOrRemove(p: MutablePreferences, key: Preferences.Key<String>, v: String) {
        if (v.isEmpty()) p.remove(key) else p[key] = v
    }
}
