package es.egtrans.app.data

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** Cifrado con el Android Keystore real (se ejecuta en un móvil o emulador). */
@RunWith(AndroidJUnit4::class)
class KeystoreSecretTest {
    private val keys = KeystoreKeys("egtrans_test_${System.nanoTime()}", preferStrongBox = true)
    private val codec = SecretCodec(keys)

    @After
    fun cleanUp() = keys.delete()

    @Test
    fun roundTripWithKeystore() {
        val enc = codec.encrypt("nap_key", "clave de prueba")
        assertEquals(Opened.Ok("clave de prueba"), codec.decrypt("nap_key", enc))
        assertEquals(Opened.Unreadable(Opened.Reason.TAMPERED), codec.decrypt("emt_password", enc))
    }

    @Test
    fun deletedKeyIsReportedAsLost() {
        val enc = codec.encrypt("f", "x")
        keys.delete()
        assertEquals(Opened.Unreadable(Opened.Reason.KEY_LOST), codec.decrypt("f", enc))
    }
}
