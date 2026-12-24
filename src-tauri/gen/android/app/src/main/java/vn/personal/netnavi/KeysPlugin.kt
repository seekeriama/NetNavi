package vn.personal.netnavi

import android.app.Activity
import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

@InvokeArg
class KeyArgs {
  var name: String = ""
  var value: String = ""
}

/** API key và dữ liệu của navi được mã hóa AES-GCM; khóa mã hóa nằm trong Android Keystore và không lấy ra được. */
@TauriPlugin
class KeysPlugin(private val activity: Activity) : Plugin(activity) {
  private val prefs get() = activity.getSharedPreferences("keys", Context.MODE_PRIVATE)

  private fun secret(alias: String): SecretKey {
    val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
    (store.getKey(alias, null) as? SecretKey)?.let { return it }
    val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
      .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
      .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
      .build()
    return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply { init(spec) }.generateKey()
  }

  private fun encrypt(alias: String, text: String): String {
    val cipher = Cipher.getInstance(MODE).apply { init(Cipher.ENCRYPT_MODE, secret(alias)) }
    val data = cipher.doFinal(text.toByteArray(Charsets.UTF_8))
    return listOf(cipher.iv, data).joinToString(":") { Base64.encodeToString(it, Base64.NO_WRAP) }
  }

  private fun decrypt(alias: String, saved: String): String {
    val (iv, data) = saved.split(":").map { Base64.decode(it, Base64.NO_WRAP) }
    val cipher = Cipher.getInstance(MODE).apply { init(Cipher.DECRYPT_MODE, secret(alias), GCMParameterSpec(128, iv)) }
    return String(cipher.doFinal(data), Charsets.UTF_8)
  }

  @Command
  fun load(invoke: Invoke) {
    val saved = prefs.getString(invoke.parseArgs(KeyArgs::class.java).name, null)
    val result = JSObject()
    // Không giải mã được (ví dụ Keystore bị xóa) thì coi như chưa có key, để người dùng nhập lại.
    if (saved != null) runCatching { result.put("value", decrypt(API, saved)) }
    invoke.resolve(result)
  }

  @Command
  fun save(invoke: Invoke) {
    val args = invoke.parseArgs(KeyArgs::class.java)
    try {
      val edit = prefs.edit()
      if (args.value.isEmpty()) edit.remove(args.name) else edit.putString(args.name, encrypt(API, args.value))
      if (edit.commit()) invoke.resolve() else invoke.reject("Không ghi được API key")
    } catch (e: Exception) {
      invoke.reject("Không lưu được API key: ${e.message}")
    }
  }

  @Command
  fun seal(invoke: Invoke) = convert(invoke, ::encrypt)

  @Command
  fun unseal(invoke: Invoke) = convert(invoke, ::decrypt)

  private fun convert(invoke: Invoke, how: (String, String) -> String) {
    try {
      invoke.resolve(JSObject().put("value", how(DATA, invoke.parseArgs(KeyArgs::class.java).value)))
    } catch (e: Exception) {
      invoke.reject("Android Keystore báo lỗi: ${e.javaClass.simpleName}")
    }
  }

  private companion object {
    const val API = "netnavi-keys"
    const val DATA = "netnavi-data"
    const val MODE = "AES/GCM/NoPadding"
  }
}
