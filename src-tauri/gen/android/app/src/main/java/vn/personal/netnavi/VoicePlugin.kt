package vn.personal.netnavi

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import app.tauri.PermissionState
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.util.Locale
import java.util.concurrent.ConcurrentHashMap

@InvokeArg
class SpeakArgs {
  lateinit var language: String
  var text: String = ""
}

@InvokeArg
class ListenArgs {
  lateinit var language: String
  lateinit var onText: Channel
}

/** Nghe và nói bằng dịch vụ giọng nói có sẵn của điện thoại. */
@TauriPlugin(permissions = [Permission(strings = [Manifest.permission.RECORD_AUDIO], alias = "microphone")])
class VoicePlugin(private val activity: Activity) : Plugin(activity) {
  // Bộ đọc mặc định trước; nếu thiếu ngôn ngữ thì thử bộ đọc của Google.
  private val engines = listOf(null, "com.google.android.tts")
  private val readers = HashMap<String?, TextToSpeech>()
  /** Mỗi câu đang đọc và việc cần làm khi xong; tham số là mã lỗi, null nếu ổn. */
  private val speaking = ConcurrentHashMap<String, (String?) -> Unit>()
  private var count = 0
  private var recognizer: SpeechRecognizer? = null
  private var listening: ((text: String?, error: String?) -> Unit)? = null

  init { current = this }

  // Đọc thành tiếng

  private fun reader(language: String, index: Int = 0, use: (TextToSpeech?) -> Unit) {
    if (index == engines.size) return use(null)
    val engine = engines[index]
    val locale = Locale.forLanguageTag(language)
    fun check(tts: TextToSpeech) {
      if (tts.setLanguage(locale) >= TextToSpeech.LANG_AVAILABLE) use(tts) else reader(language, index + 1, use)
    }
    readers[engine]?.let { return check(it) }
    var tts: TextToSpeech? = null
    tts = TextToSpeech(activity, { status ->
      // Có thể được gọi ngay trong hàm dựng, khi `tts` chưa được gán.
      activity.window.decorView.post {
        val ready = tts
        if (status == TextToSpeech.SUCCESS && ready != null) {
          ready.setOnUtteranceProgressListener(progress)
          readers[engine] = ready
          check(ready)
        } else {
          ready?.shutdown()
          reader(language, index + 1, use)
        }
      }
    }, engine)
  }

  private val progress = object : UtteranceProgressListener() {
    override fun onStart(id: String) {}
    override fun onDone(id: String) { speaking.remove(id)?.invoke(null) }
    override fun onStop(id: String, interrupted: Boolean) { speaking.remove(id)?.invoke(null) }
    @Deprecated("Deprecated in Java")
    override fun onError(id: String) { speaking.remove(id)?.invoke("speech-failed") }
    override fun onError(id: String, code: Int) { speaking.remove(id)?.invoke("speech-failed") }
  }

  @Command
  fun ready(invoke: Invoke) = reader(invoke.parseArgs(SpeakArgs::class.java).language) {
    invoke.resolve(JSObject().put("ready", it != null))
  }

  @Command
  fun speak(invoke: Invoke) {
    val args = invoke.parseArgs(SpeakArgs::class.java)
    say(args.language, args.text) { error -> if (error == null) invoke.resolve() else invoke.reject(error) }
  }

  fun say(language: String, text: String, done: (String?) -> Unit) {
    val turn = ++count
    reader(language) { tts ->
      if (turn != count) return@reader done(null) // đã bị ngắt trong lúc nạp bộ đọc
      if (tts == null) return@reader done("no-voice")
      val id = turn.toString()
      speaking[id] = done
      tts.setPitch(0.95f)
      tts.setSpeechRate(1.08f)
      val words = text.take(TextToSpeech.getMaxSpeechInputLength())
      if (tts.speak(words, TextToSpeech.QUEUE_FLUSH, null, id) != TextToSpeech.SUCCESS) speaking.remove(id)?.invoke("speech-failed")
    }
  }

  fun silence() {
    count++
    readers.values.forEach { it.stop() }
    speaking.keys.toList().forEach { speaking.remove(it)?.invoke(null) }
  }

  @Command
  fun hush(invoke: Invoke) {
    silence()
    invoke.resolve()
  }

  // Nghe

  @Command
  fun listen(invoke: Invoke) {
    if (getPermissionState("microphone") == PermissionState.GRANTED) start(invoke)
    else requestPermissionForAlias("microphone", invoke, "microphoneAnswered")
  }

  @PermissionCallback
  private fun microphoneAnswered(invoke: Invoke) {
    if (getPermissionState("microphone") == PermissionState.GRANTED) start(invoke) else invoke.reject("denied")
  }

  private fun start(invoke: Invoke) {
    val args = invoke.parseArgs(ListenArgs::class.java)
    hear(args.language, { args.onText.send(JSObject().put("text", it)) }) { text, error ->
      if (text != null) invoke.resolve(JSObject().put("text", text)) else invoke.reject(error)
    }
  }

  fun hear(language: String, onText: (String) -> Unit, done: (text: String?, error: String?) -> Unit) {
    if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) return done(null, "denied")
    if (!SpeechRecognizer.isRecognitionAvailable(activity)) return done(null, "unavailable")
    stopHearing()
    silence()
    listening = done
    recognizer = SpeechRecognizer.createSpeechRecognizer(activity).apply {
      setRecognitionListener(Listener(done, onText))
      startListening(Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
        .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
        .putExtra(RecognizerIntent.EXTRA_LANGUAGE, language)
        .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true))
    }
  }

  /** Thôi ghi âm, giữ lại phần đã nói. */
  fun finishHearing() { recognizer?.stopListening() }

  /** Tắt micro ngay và bỏ phần đang nghe. */
  fun stopHearing() = finish(null, "aborted")

  private fun finish(text: String?, error: String?) {
    recognizer?.destroy()
    recognizer = null
    val done = listening
    listening = null
    done?.invoke(text, error)
  }

  private inner class Listener(private val owner: (String?, String?) -> Unit, private val onText: (String) -> Unit) : RecognitionListener {
    private var latest = ""

    private fun best(results: Bundle?) = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()

    override fun onPartialResults(results: Bundle?) {
      val text = best(results)
      if (listening !== owner || text.isEmpty()) return
      latest = text
      onText(text)
    }

    override fun onResults(results: Bundle?) {
      if (listening !== owner) return
      val text = best(results).ifEmpty { latest }
      if (text.isEmpty()) finish(null, "no-speech") else finish(text, null)
    }

    override fun onError(error: Int) {
      if (listening !== owner) return
      val reason = when (error) {
        SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> "no-speech"
        SpeechRecognizer.ERROR_NETWORK, SpeechRecognizer.ERROR_NETWORK_TIMEOUT, SpeechRecognizer.ERROR_SERVER -> "network"
        SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> "denied"
        else -> "unavailable ($error)"
      }
      finish(null, reason)
    }

    override fun onReadyForSpeech(params: Bundle?) {}
    override fun onBeginningOfSpeech() {}
    override fun onRmsChanged(rms: Float) {}
    override fun onBufferReceived(buffer: ByteArray?) {}
    override fun onEndOfSpeech() {}
    override fun onEvent(type: Int, params: Bundle?) {}
  }

  @Command
  fun stop(invoke: Invoke) {
    finishHearing()
    invoke.resolve()
  }

  // Rời ứng dụng là tắt micro và ngừng nói.
  override fun onStop() {
    stopHearing()
    silence()
  }

  override fun onDestroy() {
    if (current === this) current = null
    readers.values.forEach { it.shutdown() }
    readers.clear()
  }

  companion object {
    /** Navi nổi dùng chung bộ nghe và bộ đọc này. */
    var current: VoicePlugin? = null
      private set
  }
}
