package app.streamdeckvirtual.deck

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** PC pareado. `fingerprint` é o SHA-256 inteiro do certificado dele. */
data class Paired(val host: String, val port: Int, val fingerprint: String, val id: String, val key: String)

/** Guarda o pareamento. A chave é cifrada por outra que o Android Keystore não deixa sair do aparelho. */
class Vault(context: Context) {
    private val prefs = context.getSharedPreferences("link", Context.MODE_PRIVATE)

    private fun secret(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val spec = KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply { init(spec) }.generateKey()
    }

    fun load(): Paired? = runCatching {
        val sealed = Base64.decode(prefs.getString("key", null) ?: return null, Base64.NO_WRAP)
        val cipher = Cipher.getInstance(MODE)
        cipher.init(Cipher.DECRYPT_MODE, secret(), GCMParameterSpec(128, sealed, 0, IV))
        val key = String(cipher.doFinal(sealed, IV, sealed.size - IV))
        Paired(prefs.getString("host", "")!!, prefs.getInt("port", 0), prefs.getString("fp", "")!!, prefs.getString("id", "")!!, key)
    }.getOrNull()

    fun save(p: Paired) {
        val cipher = Cipher.getInstance(MODE).apply { init(Cipher.ENCRYPT_MODE, secret()) }
        val sealed = cipher.iv + cipher.doFinal(p.key.toByteArray())
        prefs.edit().putString("host", p.host).putInt("port", p.port).putString("fp", p.fingerprint).putString("id", p.id)
            .putString("key", Base64.encodeToString(sealed, Base64.NO_WRAP)).apply()
    }

    fun clear() = prefs.edit().clear().apply()

    private companion object {
        const val ALIAS = "deck-link"
        const val MODE = "AES/GCM/NoPadding"
        const val IV = 12
    }
}
