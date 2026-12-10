package es.egtrans.app.data

import android.content.Context
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.intPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.core.stringSetPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import uniffi.egtrans_core.EmtCredentials

private val Context.dataStore by preferencesDataStore(name = "ajustes")

data class FavoriteStop(val feedId: String, val stopId: String, val name: String) {
    fun encode() = listOf(feedId, stopId, name).joinToString(SEP)

    companion object {
        private const val SEP = "\u001F"
        fun decode(s: String): FavoriteStop? = s.split(SEP).takeIf { it.size == 3 }?.let { FavoriteStop(it[0], it[1], it[2]) }
    }
}

class SettingsStore(private val context: Context) {
    private object K {
        val emtEmail = stringPreferencesKey("emt_email")
        val emtPassword = stringPreferencesKey("emt_password_enc")
        val emtClientId = stringPreferencesKey("emt_client_id")
        val emtPassKey = stringPreferencesKey("emt_pass_key_enc")
        val napKey = stringPreferencesKey("nap_key_enc")
        val favorites = stringSetPreferencesKey("favoritos")
        val daysAhead = intPreferencesKey("dias_horarios")
    }

    val favorites: Flow<List<FavoriteStop>> = context.dataStore.data.map { p ->
        p[K.favorites].orEmpty().mapNotNull(FavoriteStop::decode).sortedBy { it.name }
    }

    val emtEmail: Flow<String> = context.dataStore.data.map { it[K.emtEmail].orEmpty() }
    val hasEmtCredentials: Flow<Boolean> = context.dataStore.data.map {
        (!it[K.emtEmail].isNullOrBlank() && it[K.emtPassword] != null) ||
            (!it[K.emtClientId].isNullOrBlank() && it[K.emtPassKey] != null)
    }
    val hasNapKey: Flow<Boolean> = context.dataStore.data.map { it[K.napKey] != null }
    val daysAhead: Flow<Int> = context.dataStore.data.map { it[K.daysAhead] ?: 3 }

    suspend fun toggleFavorite(f: FavoriteStop) {
        context.dataStore.edit { p ->
            val cur = p[K.favorites].orEmpty()
            val existing = cur.firstOrNull { FavoriteStop.decode(it)?.let { x -> x.feedId == f.feedId && x.stopId == f.stopId } == true }
            p[K.favorites] = if (existing != null) cur - existing else cur + f.encode()
        }
    }

    suspend fun saveEmt(email: String, password: String, clientId: String, passKey: String) {
        context.dataStore.edit { p ->
            setOrRemove(p, K.emtEmail, email.trim())
            setOrRemove(p, K.emtClientId, clientId.trim())
            if (password.isNotEmpty()) p[K.emtPassword] = SecretBox.encrypt(password)
            if (passKey.isNotEmpty()) p[K.emtPassKey] = SecretBox.encrypt(passKey.trim())
            if (email.isBlank()) p.remove(K.emtPassword)
            if (clientId.isBlank()) p.remove(K.emtPassKey)
        }
    }

    suspend fun saveNapKey(key: String) {
        context.dataStore.edit { p -> if (key.isBlank()) p.remove(K.napKey) else p[K.napKey] = SecretBox.encrypt(key.trim()) }
    }

    suspend fun setDaysAhead(days: Int) {
        context.dataStore.edit { it[K.daysAhead] = days.coerceIn(1, 14) }
    }

    suspend fun emtCredentials(): EmtCredentials {
        val p = context.dataStore.data.first()
        return EmtCredentials(
            email = p[K.emtEmail],
            password = p[K.emtPassword]?.let(SecretBox::decrypt),
            clientId = p[K.emtClientId],
            passKey = p[K.emtPassKey]?.let(SecretBox::decrypt),
        )
    }

    suspend fun napKey(): String? = context.dataStore.data.first()[K.napKey]?.let(SecretBox::decrypt)

    private fun setOrRemove(
        p: androidx.datastore.preferences.core.MutablePreferences,
        key: androidx.datastore.preferences.core.Preferences.Key<String>,
        v: String,
    ) {
        if (v.isEmpty()) p.remove(key) else p[key] = v
    }
}
