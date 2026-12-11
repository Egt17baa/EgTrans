package es.egtrans.app.data

import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Clave AES-256 en memoria en lugar del Android Keystore. */
private class MemoryKeys(var key: SecretKey? = null) : KeyProvider {
    var created = 0

    override fun existing(): SecretKey? = key

    override fun getOrCreate(): SecretKey = key ?: KeyGenerator.getInstance("AES").apply { init(256) }.generateKey().also {
        key = it
        created++
    }
}

class SecretCodecTest {
    private val keys = MemoryKeys()
    private val codec = SecretCodec(keys)

    @Test
    fun roundTrip() {
        val enc = codec.encrypt("nap_key", "clave-ñ-€")
        assertEquals(Opened.Ok("clave-ñ-€"), codec.decrypt("nap_key", enc))
    }

    @Test
    fun formatHasVersionIvAndTag() {
        val raw = Base64.getDecoder().decode(codec.encrypt("f", "abc"))
        assertEquals(SecretCodec.VERSION, raw[0])
        assertEquals(1 + 12 + 3 + 16, raw.size)
    }

    @Test
    fun ivIsFreshForEveryEncryption() {
        val ivs = (1..50).map { Base64.getDecoder().decode(codec.encrypt("f", "igual")).copyOfRange(1, 13).toList() }.toSet()
        assertEquals(50, ivs.size)
        assertEquals(1, keys.created)
    }

    @Test
    fun valueIsBoundToItsField() {
        val enc = codec.encrypt("nap_key", "secreto")
        assertEquals(Opened.Unreadable(Opened.Reason.TAMPERED), codec.decrypt("emt_password", enc))
    }

    @Test
    fun tamperingIsDetected() {
        val raw = Base64.getDecoder().decode(codec.encrypt("f", "secreto"))
        for (i in raw.indices.drop(1)) {
            val copy = raw.copyOf()
            copy[i] = (copy[i].toInt() xor 1).toByte()
            val r = codec.decrypt("f", Base64.getEncoder().encodeToString(copy))
            assertEquals("byte $i", Opened.Unreadable(Opened.Reason.TAMPERED), r)
        }
    }

    @Test
    fun garbageAndWrongVersionAreRejected() {
        val tampered = Opened.Unreadable(Opened.Reason.TAMPERED)
        assertEquals(tampered, codec.decrypt("f", "no es base64 ☹"))
        assertEquals(tampered, codec.decrypt("f", ""))
        val raw = Base64.getDecoder().decode(codec.encrypt("f", "x"))
        raw[0] = 1
        assertEquals(tampered, codec.decrypt("f", Base64.getEncoder().encodeToString(raw)))
    }

    @Test
    fun lostKeyIsReportedAndNotRecreated() {
        val enc = codec.encrypt("f", "x")
        keys.key = null
        assertEquals(Opened.Unreadable(Opened.Reason.KEY_LOST), codec.decrypt("f", enc))
        assertEquals("leer no crea claves", null, keys.key)
    }

    @Test
    fun otherKeyIsTreatedAsTampered() {
        val enc = codec.encrypt("f", "x")
        keys.key = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()
        assertEquals(Opened.Unreadable(Opened.Reason.TAMPERED), codec.decrypt("f", enc))
    }

    @Test
    fun encryptionFailureNeverReturnsPlaintext() {
        val broken = SecretCodec(object : KeyProvider {
            override fun existing(): SecretKey? = null
            override fun getOrCreate(): SecretKey = throw java.security.ProviderException("Keystore no disponible")
        })
        val e = runCatching { broken.encrypt("f", "secreto") }.exceptionOrNull()
        assertTrue(e is SecretStorageException)
    }

    @Test
    fun legacyFormatIsReadable() {
        // Formato v1: base64(IV ‖ cifrado), sin versión ni AAD.
        val key = keys.getOrCreate()
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key) }
        val v1 = Base64.getEncoder().encodeToString(c.iv + c.doFinal("antigua".toByteArray()))
        assertEquals(Opened.Ok("antigua"), codec.decryptLegacy(v1))
        val v2 = codec.encrypt("f", "nueva")
        assertNotEquals(Opened.Ok("nueva"), codec.decryptLegacy(v2))
    }
}
