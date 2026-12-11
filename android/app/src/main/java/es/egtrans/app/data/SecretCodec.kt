package es.egtrans.app.data

import java.security.GeneralSecurityException
import java.security.InvalidKeyException
import java.security.UnrecoverableKeyException
import java.util.Base64
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** De dónde sale la clave AES. En la app, del Android Keystore; en pruebas, de memoria. */
interface KeyProvider {
    /** La clave si existe; null si se ha perdido o nunca se creó. Nunca la crea. */
    fun existing(): SecretKey?

    /** La clave, creándola si no existe. */
    fun getOrCreate(): SecretKey
}

/** Resultado de abrir un secreto guardado. */
sealed interface Opened {
    data class Ok(val value: String) : Opened

    /** No se puede leer y no se va a poder: hay que volver a pedirlo al usuario. */
    data class Unreadable(val reason: Reason) : Opened

    enum class Reason {
        /** El dato está alterado, dañado o pertenece a otro campo. */
        TAMPERED,

        /** La clave ya no existe o el sistema la invalidó (p. ej. al restablecer el bloqueo). */
        KEY_LOST,
    }
}

/** No se ha podido cifrar: el secreto no se guarda (nunca se guarda en claro). */
class SecretStorageException(cause: Throwable) : Exception("no se pudo cifrar el dato", cause)

/**
 * Formato v2 de los secretos guardados:
 *
 *     base64( 0x02 ‖ IV (12 bytes) ‖ texto cifrado ‖ etiqueta GCM (16 bytes) )
 *
 * AES-256-GCM con AAD = "egtrans/v2/" + nombre del campo: un valor cifrado
 * solo se abre en el campo para el que se cifró (la clave del NAP no puede
 * acabar enviada a la EMT aunque alguien mueva el dato de sitio). El byte de
 * versión permite cambiar el esquema en el futuro.
 */
class SecretCodec(private val keys: KeyProvider) {

    fun encrypt(field: String, plain: String): String {
        val data = plain.toByteArray(Charsets.UTF_8)
        try {
            val c = Cipher.getInstance(TRANSFORM)
            c.init(Cipher.ENCRYPT_MODE, keys.getOrCreate()) // el proveedor genera el IV
            c.updateAAD(aad(field))
            val body = c.doFinal(data)
            val iv = c.iv
            check(iv.size == IV_LEN) { "IV inesperado" }
            return B64E.encodeToString(byteArrayOf(VERSION) + iv + body)
        } catch (e: GeneralSecurityException) {
            throw SecretStorageException(e)
        } catch (e: RuntimeException) {
            throw SecretStorageException(e) // ProviderException, IllegalStateException...
        } finally {
            data.fill(0)
        }
    }

    fun decrypt(field: String, encoded: String): Opened {
        val raw = runCatching { B64D.decode(encoded) }.getOrNull()
        if (raw == null || raw.size < 1 + IV_LEN + TAG_BYTES || raw[0] != VERSION) {
            return Opened.Unreadable(Opened.Reason.TAMPERED)
        }
        val key = keyOrNull() ?: return Opened.Unreadable(Opened.Reason.KEY_LOST)
        return open(key, raw, 1, aad(field))
    }

    /** Formato v1 (sin versión ni AAD): solo para migrar datos antiguos. */
    fun decryptLegacy(encoded: String): Opened {
        val raw = runCatching { B64D.decode(encoded) }.getOrNull()
        if (raw == null || raw.size < IV_LEN + TAG_BYTES) return Opened.Unreadable(Opened.Reason.TAMPERED)
        val key = keyOrNull() ?: return Opened.Unreadable(Opened.Reason.KEY_LOST)
        return open(key, raw, 0, null)
    }

    private fun keyOrNull(): SecretKey? = try {
        keys.existing()
    } catch (_: UnrecoverableKeyException) {
        null
    } catch (_: GeneralSecurityException) {
        null
    }

    private fun open(key: SecretKey, raw: ByteArray, offset: Int, aad: ByteArray?): Opened {
        var plain: ByteArray? = null
        return try {
            val c = Cipher.getInstance(TRANSFORM)
            c.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, raw, offset, IV_LEN))
            aad?.let(c::updateAAD)
            val start = offset + IV_LEN
            plain = c.doFinal(raw, start, raw.size - start)
            Opened.Ok(String(plain, Charsets.UTF_8))
        } catch (_: AEADBadTagException) {
            Opened.Unreadable(Opened.Reason.TAMPERED)
        } catch (_: InvalidKeyException) {
            // Incluye KeyPermanentlyInvalidatedException de Android.
            Opened.Unreadable(Opened.Reason.KEY_LOST)
        } catch (_: GeneralSecurityException) {
            Opened.Unreadable(Opened.Reason.TAMPERED)
        } finally {
            plain?.fill(0)
        }
    }

    companion object {
        const val VERSION: Byte = 2
        private const val TRANSFORM = "AES/GCM/NoPadding"
        private const val TAG_BITS = 128
        private const val TAG_BYTES = TAG_BITS / 8
        private const val IV_LEN = 12
        private val B64E = Base64.getEncoder()
        private val B64D = Base64.getDecoder()

        private fun aad(field: String) = "egtrans/v2/$field".toByteArray(Charsets.UTF_8)
    }
}
