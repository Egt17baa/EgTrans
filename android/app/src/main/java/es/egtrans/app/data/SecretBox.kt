package es.egtrans.app.data

import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.security.keystore.StrongBoxUnavailableException
import java.security.KeyStore
import java.security.ProviderException
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey

/**
 * Clave AES-256-GCM no exportable del Android Keystore.
 *
 * Se pide en StrongBox (chip seguro) cuando el móvil lo tiene; si no, en el
 * entorno seguro normal (TEE). La creación está sincronizada para que dos
 * hilos no generen dos claves distintas con el mismo alias.
 */
class KeystoreKeys(private val alias: String, private val preferStrongBox: Boolean) : KeyProvider {

    private fun store(): KeyStore = KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }

    override fun existing(): SecretKey? = store().getKey(alias, null) as? SecretKey

    @Synchronized
    override fun getOrCreate(): SecretKey {
        existing()?.let { return it }
        if (preferStrongBox && Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            try {
                return generate(strongBox = true)
            } catch (_: StrongBoxUnavailableException) {
                // Sin StrongBox: se usa el TEE.
            } catch (_: ProviderException) {
                // Algunos móviles anuncian StrongBox pero fallan al generar la clave.
            }
        }
        return generate(strongBox = false)
    }

    @Synchronized
    fun delete() {
        runCatching { store().deleteEntry(alias) }
    }

    private fun generate(strongBox: Boolean): SecretKey {
        val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setRandomizedEncryptionRequired(true)
        if (strongBox && Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) spec.setIsStrongBoxBacked(true)
        val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, ANDROID_KEYSTORE)
        gen.init(spec.build())
        return gen.generateKey()
    }

    private companion object {
        const val ANDROID_KEYSTORE = "AndroidKeyStore"
    }
}

/** Cifrado de los secretos de la app (contraseña y passKey de la EMT, clave del NAP). */
object SecretBox {
    /** Clave actual (formato v2). */
    private val currentKeys = KeystoreKeys("egtrans_secrets_v2", preferStrongBox = true)

    /** Clave del formato v1: solo se usa para migrar y después se borra. */
    private val legacyKeys = KeystoreKeys("egtrans_secrets_v1", preferStrongBox = false)

    val current = SecretCodec(currentKeys)
    val legacy = SecretCodec(legacyKeys)

    fun deleteLegacyKey() = legacyKeys.delete()
}
