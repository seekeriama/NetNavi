package vn.personal.netnavi

import android.app.Activity
import android.app.SearchManager
import android.content.ActivityNotFoundException
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.media.AudioManager
import android.media.browse.MediaBrowser
import android.media.session.MediaController
import android.net.Uri
import android.os.BatteryManager
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.AlarmClock
import android.provider.MediaStore
import android.service.media.MediaBrowserService
import android.view.KeyEvent
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.text.Normalizer

/** Việc trên điện thoại. Gọi và nhắn tin chỉ soạn sẵn: người dùng luôn là người bấm nút cuối. */
@TauriPlugin
class PhonePlugin(private val activity: Activity) : Plugin(activity) {
  private class Failure(message: String) : Exception(message)

  private val main = Handler(Looper.getMainLooper())
  private val audio get() = activity.getSystemService(Context.AUDIO_SERVICE) as AudioManager

  @Command
  fun run(invoke: Invoke) {
    val args = invoke.getArgs()
    val input = args.optJSONObject("input") ?: JSObject()
    fun text(key: String) = input.optString(key).trim()
    val later = { done: String?, error: String? -> if (done != null) invoke.resolve(JSObject().put("text", done)) else invoke.reject(error) }
    try {
      val done = when (val name = args.optString("name")) {
        "media" -> return media(text("action"), text("app"), later)
        "play_music" -> return playMusic(text("query"), text("app"), later)
        "open_app" -> openApp(text("name"))
        "set_alarm" -> alarm(text("time"), text("label"))
        "set_timer" -> timer(input.optInt("seconds"), text("label"))
        "flashlight" -> flashlight(input.optBoolean("on"))
        "set_volume" -> volume(input.optInt("percent", -1))
        "phone_status" -> status()
        "search" -> search(text("query"), text("where"))
        "show_map" -> start(Intent(Intent.ACTION_VIEW, Uri.parse("geo:0,0?q=" + Uri.encode(need(text("place"), "place")))), "Đã mở bản đồ.")
        "dial" -> dial(text("number"))
        "draft_message" -> draft(text("number"), text("text"))
        else -> throw Failure("Không có kỹ năng '$name'")
      }
      invoke.resolve(JSObject().put("text", done))
    } catch (e: Failure) {
      invoke.reject(e.message)
    } catch (e: ActivityNotFoundException) {
      invoke.reject("Máy không có ứng dụng làm được việc này")
    } catch (e: Exception) {
      invoke.reject("Không làm được: ${e.message}")
    }
  }

  private fun need(value: String, key: String) = value.ifEmpty { throw Failure("Thiếu '$key'") }

  private fun start(intent: Intent, done: String): String {
    activity.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    return done
  }

  private fun plain(s: String) = Normalizer.normalize(s.lowercase(), Normalizer.Form.NFD)
    .replace(Regex("\\p{Mn}"), "").replace('đ', 'd').filter { it.isLetterOrDigit() }

  private fun search(query: String, where: String): String {
    need(query, "query")
    if (where == "youtube") return searchYouTube(query)
    val url = Uri.parse("https://www.google.com/search?q=" + Uri.encode(query))
    return start(Intent(Intent.ACTION_VIEW, url), "Đã yêu cầu trình duyệt tìm '$query'. Bạn không nhìn thấy kết quả, đừng tự kể nội dung.")
  }

  private fun searchYouTube(query: String): String {
    val id = findApp("YouTube").second
    // Không dùng ACTION_SEARCH: YouTube bản Morphe chỉ mở lên rồi bỏ qua từ khóa.
    val url = Uri.parse("https://www.youtube.com/results?search_query=" + Uri.encode(query))
    return start(Intent(Intent.ACTION_VIEW, url).setPackage(id),
      "Đã yêu cầu YouTube tìm '$query'. Bạn không nhìn thấy màn hình, nên chỉ nói là đang tìm và nhờ người dùng chọn video hoặc kênh.")
  }

  private fun openApp(name: String): String {
    val (label, id) = findApp(name)
    val launch = activity.packageManager.getLaunchIntentForPackage(id) ?: throw Failure("Không mở được $label")
    return start(launch, "Đã mở $label.")
  }

  /** Tên hiển thị và tên gói của ứng dụng khớp nhất. */
  private fun findApp(name: String): Pair<String, String> {
    val wanted = plain(need(name, "name")).ifEmpty { throw Failure("Tên ứng dụng không hợp lệ") }
    val packages = activity.packageManager
    val apps = packages.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0)
      .map { it.loadLabel(packages).toString() to it.activityInfo.packageName }
      .distinctBy { it.second }
    // Tên khớp hẳn trước, rồi khớp đầu, khớp một phần, cuối cùng mới xét tên gói (ví dụ "camera").
    val tests = listOf<(Pair<String, String>) -> Boolean>(
      { plain(it.first) == wanted }, { plain(it.first).startsWith(wanted) }, { plain(it.first).contains(wanted) },
      { app -> app.second.lowercase().split('.').contains(wanted) },
    )
    val found = tests.firstNotNullOfOrNull { test -> apps.filter(test).ifEmpty { null } }
      ?: throw Failure("Không thấy ứng dụng '$name'. Có thể máy dùng tên tiếng Việt hoặc tiếng Anh khác, thử một lần với tên kia.")
    if (found.size > 1) throw Failure("Có nhiều ứng dụng khớp, hỏi người dùng muốn mở cái nào: ${found.take(6).joinToString { it.first }}")
    return found.single()
  }

  private fun alarm(time: String, label: String): String {
    val (hour, minute) = Regex("""(\d{1,2}):(\d{2})""").matchEntire(time)?.destructured?.let { (h, m) -> h.toInt() to m.toInt() }
      ?.takeIf { it.first < 24 && it.second < 60 } ?: throw Failure("Giờ phải có dạng HH:MM, 24 giờ")
    return start(Intent(AlarmClock.ACTION_SET_ALARM)
      .putExtra(AlarmClock.EXTRA_HOUR, hour).putExtra(AlarmClock.EXTRA_MINUTES, minute)
      .putExtra(AlarmClock.EXTRA_MESSAGE, label).putExtra(AlarmClock.EXTRA_SKIP_UI, true), "Đã gửi báo thức %02d:%02d cho ứng dụng Đồng hồ.".format(hour, minute))
  }

  private fun timer(seconds: Int, label: String): String {
    if (seconds !in 1..86_400) throw Failure("Thời gian phải từ 1 giây tới 24 giờ")
    return start(Intent(AlarmClock.ACTION_SET_TIMER)
      .putExtra(AlarmClock.EXTRA_LENGTH, seconds).putExtra(AlarmClock.EXTRA_MESSAGE, label)
      .putExtra(AlarmClock.EXTRA_SKIP_UI, true), "Đã gửi hẹn giờ $seconds giây cho ứng dụng Đồng hồ.")
  }

  private fun flashlight(on: Boolean): String {
    val cameras = activity.getSystemService(Context.CAMERA_SERVICE) as CameraManager
    val id = cameras.cameraIdList.find { cameras.getCameraCharacteristics(it).get(CameraCharacteristics.FLASH_INFO_AVAILABLE) == true }
      ?: throw Failure("Máy không có đèn pin")
    cameras.setTorchMode(id, on)
    return if (on) "Đã bật đèn pin." else "Đã tắt đèn pin."
  }

  private fun percent() = audio.getStreamVolume(AudioManager.STREAM_MUSIC) * 100 / audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC)

  private fun volume(percent: Int): String {
    if (percent !in 0..100) throw Failure("Âm lượng phải từ 0 tới 100")
    val top = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC)
    audio.setStreamVolume(AudioManager.STREAM_MUSIC, Math.round(percent * top / 100f), AudioManager.FLAG_SHOW_UI)
    return "Âm lượng nhạc và video đang ở ${percent()}%."
  }

  /**
   * Ra lệnh thẳng cho ứng dụng nhạc qua MediaBrowserService, như Android Auto.
   * Phím nhạc của hệ thống chỉ tới ứng dụng phát gần nhất, có khi là một trình phát đã dừng hẳn.
   */
  private fun media(action: String, name: String, done: (String?, String?) -> Unit) {
    if (action !in KEYS) throw Failure("'action' phải là play, pause, next hoặc previous")
    val target = if (name.isNotEmpty()) player(name) else if (audio.isMusicActive) null else defaultPlayer()
    if (target == null) {
      press(action)
      return check(action, null, done)
    }
    var browser: MediaBrowser? = null
    var settled = false
    fun finish(text: String?, error: String?) {
      if (settled) return
      settled = true
      browser?.disconnect()
      done(text, error)
    }
    fun fallBack() {
      if (settled) return
      press(action) // ứng dụng không cho kết nối
      check(action, target.first, ::finish)
    }
    val link = MediaBrowser(activity, target.second, object : MediaBrowser.ConnectionCallback() {
      override fun onConnected() {
        if (settled) return
        val controls = MediaController(activity, browser!!.sessionToken).transportControls
        when (action) {
          "play" -> controls.play()
          "pause" -> controls.pause()
          "next" -> controls.skipToNext()
          else -> controls.skipToPrevious()
        }
        check(action, target.first, ::finish)
      }

      override fun onConnectionFailed() = fallBack()
    }, null)
    browser = link
    link.connect()
    main.postDelayed({ if (!settled && !link.isConnected) fallBack() }, 4000)
  }

  private fun press(action: String) {
    val now = SystemClock.uptimeMillis()
    for (kind in listOf(KeyEvent.ACTION_DOWN, KeyEvent.ACTION_UP)) audio.dispatchMediaKeyEvent(KeyEvent(now, now, kind, KEYS.getValue(action), 0))
  }

  /** Chờ tới khi nhạc phát hoặc dừng thật rồi mới báo, để navi không nói đã làm khi chưa có gì xảy ra. */
  private fun check(action: String, app: String?, done: (String?, String?) -> Unit) {
    val who = app ?: "trình phát"
    if (action == "next" || action == "previous") return done("Đã gửi lệnh chuyển bài cho $who.", null)
    val playing = action == "play"
    fun look(left: Int) {
      when {
        audio.isMusicActive == playing -> done(if (playing) "$who đang phát." else "Đã dừng nhạc.", null)
        left == 0 -> done(null, if (playing) "Đã gửi lệnh nhưng $who chưa phát gì. Thử play_music với tên bài, hoặc hỏi người dùng muốn dùng ứng dụng nhạc nào." else "Đã gửi lệnh nhưng nhạc chưa dừng.")
        else -> main.postDelayed({ look(left - 1) }, 300)
      }
    }
    main.postDelayed({ look(12) }, 300)
  }

  private fun playMusic(query: String, name: String, done: (String?, String?) -> Unit) {
    val intent = Intent(MediaStore.INTENT_ACTION_MEDIA_PLAY_FROM_SEARCH)
      .putExtra(MediaStore.EXTRA_MEDIA_FOCUS, "vnd.android.cursor.item/*")
      .putExtra(SearchManager.QUERY, need(query, "query"))
    val app = if (name.isEmpty()) defaultPlayer() else player(name)
    // YouTube nhận yêu cầu phát theo tên nhưng không làm gì, chỉ tìm kiếm là chạy.
    if (app != null && plain(app.first) == "youtube") return done(searchYouTube(query), null)
    val able = activity.packageManager.queryIntentActivities(intent, 0).map { it.activityInfo.packageName }
    if (app != null && app.second.packageName in able) intent.setPackage(app.second.packageName)
    else if (name.isNotEmpty()) throw Failure("$name không nhận yêu cầu phát theo tên bài")
    start(intent, "")
    check("play", app?.first, done)
  }

  /** Các ứng dụng cho phép điều khiển nhạc: tên hiển thị và dịch vụ của nó. */
  private fun players() = activity.packageManager.let { packages ->
    packages.queryIntentServices(Intent(MediaBrowserService.SERVICE_INTERFACE), 0)
      .map { it.serviceInfo.applicationInfo.loadLabel(packages).toString() to ComponentName(it.serviceInfo.packageName, it.serviceInfo.name) }
  }

  private fun player(name: String): Pair<String, ComponentName> {
    val wanted = plain(name)
    val all = players()
    return all.find { plain(it.first) == wanted } ?: all.find { plain(it.first).contains(wanted) }
      ?: throw Failure("Không điều khiển được nhạc trong '$name'")
  }

  private fun defaultPlayer(): Pair<String, ComponentName>? {
    val music = activity.packageManager.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_APP_MUSIC), 0)
      .map { it.activityInfo.packageName }
    return players().find { it.second.packageName in music }
  }

  private fun status(): String {
    val battery = activity.getSystemService(Context.BATTERY_SERVICE) as BatteryManager
    val level = battery.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY)
    return "Pin $level%, ${if (battery.isCharging) "đang sạc" else "không sạc"}. Âm lượng nhạc và video ${percent()}%."
  }

  private fun number(raw: String) = raw.filterNot { it in " .-()" }.also {
    // Chặn mã điều khiển như *#...# và chuỗi bấm thêm sau khi kết nối.
    if (!Regex("""\+?\d{2,15}""").matches(it)) throw Failure("Số điện thoại không hợp lệ")
  }

  private fun dial(raw: String) = start(Intent(Intent.ACTION_DIAL, Uri.fromParts("tel", number(need(raw, "number")), null)),
    "Đã điền số vào màn hình gọi. CHƯA gọi: người dùng phải tự bấm nút gọi.")

  private fun draft(raw: String, text: String): String {
    need(text, "text")
    val intent = if (raw.isEmpty()) Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text), null)
    else Intent(Intent.ACTION_SENDTO, Uri.fromParts("smsto", number(raw), null)).putExtra("sms_body", text)
    return start(intent, "Đã soạn sẵn tin. CHƯA gửi: người dùng phải tự ${if (raw.isEmpty()) "chọn ứng dụng, người nhận và " else ""}bấm gửi.")
  }

  private companion object {
    val KEYS = mapOf(
      "play" to KeyEvent.KEYCODE_MEDIA_PLAY, "pause" to KeyEvent.KEYCODE_MEDIA_PAUSE,
      "next" to KeyEvent.KEYCODE_MEDIA_NEXT, "previous" to KeyEvent.KEYCODE_MEDIA_PREVIOUS,
    )
  }
}
