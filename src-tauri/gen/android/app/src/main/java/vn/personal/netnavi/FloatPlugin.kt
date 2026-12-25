package vn.personal.netnavi

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Channel
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

/** Khung navi, tính bằng dp; các con số nằm trong `src/chibi.ts`. `head`: chỗ đuôi bong bóng chỉ vào, `overlap`: phần bong bóng lấn vào khung. */
@InvokeArg
class FloatSize {
  var width: Int = 104
  var height: Int = 104
  var head: Int = 77
  var overlap: Int = 4
}

@InvokeArg
class FloatArgs {
  var enabled: Boolean = false
  lateinit var language: String
  /** Tên dáng và ảnh PNG dạng base64. Bỏ trống là giữ ảnh cũ. */
  var frames: Map<String, String>? = null
  var labels: Map<String, String> = emptyMap()
  var shape: FloatSize = FloatSize()
  lateinit var onEvent: Channel
}

@InvokeArg
class LineArgs {
  var text: String = ""
  var mood: String = ""
}

/** Cầu nối giữa lõi Rust và navi nổi. Navi chỉ hiện khi người dùng rời ứng dụng. */
@TauriPlugin
class FloatPlugin(private val activity: Activity) : Plugin(activity) {
  private var away = false

  /** Trả về đã có quyền chưa; chưa có thì mở trang cấp quyền của hệ thống. */
  @Command
  fun permission(invoke: Invoke) {
    val allowed = Settings.canDrawOverlays(activity)
    if (!allowed) activity.startActivity(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:${activity.packageName}")))
    invoke.resolve(JSObject().put("ready", allowed))
  }

  @Command
  fun set(invoke: Invoke) {
    val args = invoke.parseArgs(FloatArgs::class.java)
    val service = Intent(activity, FloatService::class.java)
    val run = args.enabled && Settings.canDrawOverlays(activity)
    try {
      if (run) {
        FloatService.setUp(args)
        activity.startForegroundService(service)
      } else activity.stopService(service)
      invoke.resolve(JSObject().put("ready", run))
    } catch (e: Exception) {
      invoke.reject("Không bật được navi nổi: ${e.message}")
    }
  }

  @Command
  fun reply(invoke: Invoke) {
    val args = invoke.parseArgs(LineArgs::class.java)
    FloatService.current?.reply(args.text, args.mood)
    invoke.resolve()
  }

  @Command
  fun remind(invoke: Invoke) {
    FloatService.current?.remind(invoke.parseArgs(LineArgs::class.java).text)
    invoke.resolve()
  }

  @Command
  fun confirm(invoke: Invoke) {
    FloatService.current?.confirm(invoke.parseArgs(LineArgs::class.java).text)
    invoke.resolve()
  }

  @Command
  fun open(invoke: Invoke) {
    if (away) FloatService.current?.openApp()
    invoke.resolve()
  }

  override fun onStop() {
    away = true
    FloatService.current?.show()
  }

  override fun onResume() {
    away = false
    FloatService.current?.hide()
  }
}
