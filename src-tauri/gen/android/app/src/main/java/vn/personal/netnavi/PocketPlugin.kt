package vn.personal.netnavi

import android.app.Activity
import android.app.ActivityManager
import android.app.DownloadManager
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.res.Configuration
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.net.Uri
import android.os.PowerManager
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.google.ai.edge.litertlm.Backend
import com.google.ai.edge.litertlm.Contents
import com.google.ai.edge.litertlm.Conversation
import com.google.ai.edge.litertlm.ConversationConfig
import com.google.ai.edge.litertlm.Engine
import com.google.ai.edge.litertlm.EngineConfig
import com.google.ai.edge.litertlm.ExperimentalApi
import com.google.ai.edge.litertlm.Message
import com.google.ai.edge.litertlm.MessageCallback
import com.google.ai.edge.litertlm.OpenApiTool
import com.google.ai.edge.litertlm.SamplerConfig
import com.google.ai.edge.litertlm.SpeculativeDecodingConfig
import com.google.ai.edge.litertlm.SpeculativeDecodingMode
import com.google.ai.edge.litertlm.tool
import java.io.File
import java.security.MessageDigest
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import org.json.JSONArray
import org.json.JSONObject

@InvokeArg
class ThinkArgs {
  var system: String = ""
  var tools: String = "[]"
  var message: String = ""
  var quiet: Boolean = false
  var limit: Int = 160
}

/** AI chạy ngay trên điện thoại. Chỉ trả về lời nói và lệnh model chọn; lõi Rust quyết định có làm hay không. */
@TauriPlugin
class PocketPlugin(private val activity: Activity) : Plugin(activity) {
  private val app get() = activity.applicationContext

  private companion object {
    val REAL = listOf(NetworkCapabilities.NET_CAPABILITY_INTERNET, NetworkCapabilities.NET_CAPABILITY_VALIDATED, NetworkCapabilities.NET_CAPABILITY_NOT_VPN, NetworkCapabilities.NET_CAPABILITY_NOT_SUSPENDED)
  }

  private fun answer(invoke: Invoke, work: () -> JSObject) {
    try {
      invoke.resolve(work())
    } catch (e: Throwable) {
      invoke.reject(e.message ?: e.javaClass.simpleName)
    }
  }

  @Command
  fun state(invoke: Invoke) = answer(invoke) {
    val network = app.getSystemService(ConnectivityManager::class.java)
    // VPN vẫn báo là có mạng khi Wi-Fi đã tắt, nên chỉ tính các mạng thật bên dưới nó.
    @Suppress("DEPRECATION")
    val online = network.allNetworks.any { one ->
      network.getNetworkCapabilities(one)?.let { can -> REAL.all { can.hasCapability(it) } } == true
    }
    PocketModel.state(app).put("online", online).put("loaded", Pocket.loaded)
  }

  @Command
  fun download(invoke: Invoke) = answer(invoke) { PocketModel.download(app); JSObject() }

  @Command
  fun remove(invoke: Invoke) = Pocket.queue {
    answer(invoke) { Pocket.unload(); PocketModel.remove(app); JSObject() }
  }

  /** Mở sẵn hội thoại cho câu kế tiếp. Không tự nạp model. */
  @Command
  fun prepare(invoke: Invoke) {
    val args = invoke.parseArgs(ThinkArgs::class.java)
    Pocket.queue { answer(invoke) { Pocket.prepare(args.system, args.tools, args.limit); JSObject() } }
  }

  @Command
  fun think(invoke: Invoke) {
    val args = invoke.parseArgs(ThinkArgs::class.java)
    Pocket.queue { answer(invoke) { Pocket.think(app, args) } }
  }
}

/** File model: tải bằng trình tải của hệ thống, và chỉ dùng khi đúng mã SHA-256. */
object PocketModel {
  private const val SIZE = 2_481_831_936L
  private const val SHA256 = "3bbd6af6e175fec302cf1a0ebbbf13a0dd15a446215e20abec980042d9f27415"
  private const val SOURCE = "https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm/resolve/c6a1202a829ddd234650c1adaebfa7215c935c8b/gemma-4-E2B-it.litertlm"
  /** Chỗ cho bản dịch sẵn của GPU, khoảng 0,8 GB. */
  private const val EXTRA = 1_500_000_000L

  @Volatile private var checking = false
  @Volatile private var problem = ""
  /** Số lần không đọc hoặc không đổi tên được file đã tải. Khác 0 thì chờ người dùng bấm thử lại. */
  @Volatile private var failures = 0

  /** Tên này chỉ xuất hiện sau khi đã kiểm mã. */
  fun file(app: Context) = File(app.getExternalFilesDir(null), "gemma-4-E2B-it.litertlm")
  fun cache(app: Context) = File(app.noBackupFilesDir, "pocket").apply { mkdirs() }
  private fun part(app: Context) = File(app.getExternalFilesDir(null), "gemma-4-E2B-it.part")
  private fun prefs(app: Context) = app.getSharedPreferences("pocket", Context.MODE_PRIVATE)
  private fun id(app: Context) = prefs(app).getLong("download", -1)
  private fun forget(app: Context) = prefs(app).edit().remove("download").apply()

  @Synchronized
  fun state(app: Context): JSObject {
    var got = 0L
    var status = "none"
    val download = id(app)
    if (file(app).length() == SIZE) status = "ready"
    else if (checking) status = "checking"
    else if (download >= 0) {
      app.getSystemService(DownloadManager::class.java).query(DownloadManager.Query().setFilterById(download)).use { row ->
        fun number(column: String) = row.getLong(row.getColumnIndexOrThrow(column))
        if (!row.moveToFirst()) forget(app)
        else when (number(DownloadManager.COLUMN_STATUS).toInt()) {
          DownloadManager.STATUS_SUCCESSFUL -> { forget(app); check(app); status = "checking" }
          DownloadManager.STATUS_FAILED -> {
            forget(app)
            part(app).delete()
            problem = "Tải không thành công (mã ${number(DownloadManager.COLUMN_REASON)}). Thử lại nhé."
          }
          DownloadManager.STATUS_PENDING, DownloadManager.STATUS_PAUSED -> { status = "waiting"; got = number(DownloadManager.COLUMN_BYTES_DOWNLOADED_SO_FAR) }
          else -> { status = "downloading"; got = number(DownloadManager.COLUMN_BYTES_DOWNLOADED_SO_FAR) }
        }
      }
    } else if (failures == 0 && part(app).length() == SIZE) { check(app); status = "checking" }
    return JSObject().put("status", status).put("done", got).put("total", SIZE).put("problem", problem)
      .put("hot", heat(app) >= PowerManager.THERMAL_STATUS_MODERATE)
  }

  fun heat(app: Context) = app.getSystemService(PowerManager::class.java).currentThermalStatus

  private fun check(app: Context) {
    checking = true
    thread {
      try {
        val digest = MessageDigest.getInstance("SHA-256")
        part(app).inputStream().use { input ->
          val buffer = ByteArray(1 shl 20)
          while (true) { val n = input.read(buffer); if (n < 0) break; digest.update(buffer, 0, n) }
        }
        val same = digest.digest().joinToString("") { "%02x".format(it) } == SHA256
        problem = ""
        if (!same) { part(app).delete(); problem = "File tải về bị hỏng nên tôi đã bỏ. Tải lại nhé." }
        else if (!part(app).renameTo(file(app))) { failures++; problem = "Không lưu được model. Bấm Tải model để thử lại." }
        else failures = 0
      } catch (e: Exception) {
        failures++
        problem = "Không kiểm tra được model: ${e.message}. Bấm Tải model để thử lại."
      } finally {
        checking = false
      }
    }
  }

  @Synchronized
  fun download(app: Context) {
    if (checking || id(app) >= 0 || file(app).length() == SIZE) return
    // File đã tải đủ thì chỉ kiểm lại; hỏng lần nữa mới tải từ đầu.
    if (failures == 1 && part(app).length() == SIZE) { check(app); return }
    failures = 0
    val dir = checkNotNull(app.getExternalFilesDir(null)) { "Bộ nhớ máy chưa sẵn sàng" }
    check(dir.usableSpace > SIZE + EXTRA) { "Cần trống khoảng 4 GB để tải model" }
    problem = ""
    part(app).delete()
    val request = DownloadManager.Request(Uri.parse(SOURCE)).setTitle("NetNavi: AI trên điện thoại")
      .setDestinationUri(Uri.fromFile(part(app))).setAllowedOverMetered(false).setAllowedOverRoaming(false)
    prefs(app).edit().putLong("download", app.getSystemService(DownloadManager::class.java).enqueue(request)).apply()
  }

  @Synchronized
  fun remove(app: Context) {
    check(!checking) { "Đang kiểm tra model, đợi một lát nhé" }
    if (id(app) >= 0) app.getSystemService(DownloadManager::class.java).remove(id(app))
    forget(app)
    problem = ""
    failures = 0
    part(app).delete()
    file(app).delete()
    cache(app).deleteRecursively()
  }
}

/** Giữ model trong RAM khi cần, và trả RAM lại khi rảnh. Mọi việc chạy lần lượt trên một luồng. */
@OptIn(ExperimentalApi::class)
object Pocket {
  private const val NEED_RAM = 2_300_000_000L
  private const val REST_MINUTES = 3L
  private const val LOOK_SECONDS = 20L

  private val worker = Executors.newSingleThreadScheduledExecutor()
  private var engine: Engine? = null
  private var talk: Conversation? = null
  private var talkFor = ""
  private var rest: ScheduledFuture<*>? = null
  private var guard: ScheduledFuture<*>? = null
  private var watching = false
  @Volatile var loaded = false
    private set

  fun queue(work: () -> Unit) = worker.execute(work)

  private class Skill(private val json: String) : OpenApiTool {
    override fun getToolDescriptionJsonString() = json
    override fun execute(paramsJsonString: String) = "{}" // không dùng: tắt tự gọi lệnh
  }

  private fun load(app: Context) {
    if (engine != null) return
    val model = PocketModel.file(app)
    check(model.exists()) { "Chưa tải model trên máy" }
    val memory = memory(app)
    check(!memory.lowMemory && memory.availMem > NEED_RAM) { "Điện thoại đang thiếu RAM trống nên chưa bật được AI trên máy. Đóng bớt ứng dụng rồi thử lại nhé." }
    check(PocketModel.heat(app) < PowerManager.THERMAL_STATUS_SEVERE) { "Điện thoại đang nóng nên tôi tạm nghỉ AI trên máy." }
    watch(app)
    // Giải mã suy đoán làm GPU Xclipse treo khi nạp, nên phải tắt.
    val made = Engine(EngineConfig(model.path, Backend.GPU(), maxNumTokens = 4096, cacheDir = PocketModel.cache(app).path,
      speculativeDecodingConfig = SpeculativeDecodingConfig(SpeculativeDecodingMode.OFF)))
    try {
      made.initialize()
    } catch (e: Throwable) {
      runCatching { made.close() }
      throw e
    }
    engine = made
    loaded = true
    // Khi app đang mở, hệ thống không báo thiếu RAM, nên phải tự xem.
    guard = worker.scheduleWithFixedDelay({ if (memory(app).lowMemory) unload() }, LOOK_SECONDS, LOOK_SECONDS, TimeUnit.SECONDS)
  }

  private fun memory(app: Context) = ActivityManager.MemoryInfo().also { app.getSystemService(ActivityManager::class.java).getMemoryInfo(it) }

  private fun watch(app: Context) {
    if (watching) return
    watching = true
    app.registerComponentCallbacks(object : ComponentCallbacks2 {
      override fun onConfigurationChanged(config: Configuration) {}
      @Deprecated("Hệ thống cũ vẫn gọi")
      override fun onLowMemory() = queue { unload() }
      override fun onTrimMemory(level: Int) { if (level >= ComponentCallbacks2.TRIM_MEMORY_BACKGROUND) queue { unload() } }
    })
  }

  fun unload() {
    rest?.cancel(false)
    guard?.cancel(false)
    talk?.close()
    talk = null
    engine?.close()
    engine = null
    loaded = false
  }

  private fun open(system: String, tools: String, limit: Int): Conversation {
    val list = JSONArray(tools)
    return engine!!.createConversation(ConversationConfig(
      systemInstruction = Contents.of(system), tools = List(list.length()) { tool(Skill(list.getJSONObject(it).toString())) }, automaticToolCalling = false,
      samplerConfig = SamplerConfig(topK = 1, topP = 1.0, temperature = 0.0), prefillPrefaceOnInit = true, maxOutputToken = limit))
  }

  fun prepare(system: String, tools: String, limit: Int) {
    if (engine == null || (talk != null && talkFor == system + tools)) return
    talk?.close()
    talk = null
    talk = open(system, tools, limit)
    talkFor = system + tools
  }

  fun think(app: Context, args: ThinkArgs): JSObject {
    rest?.cancel(false)
    try {
      load(app)
      prepare(args.system, args.tools, args.limit)
      // Mỗi câu dùng một hội thoại riêng; phần cần nhớ đã nằm trong lời dặn đầu.
      val now = talk!!
      talk = null
      return now.use { ask(it, args.message, args.quiet) }
    } finally {
      rest = worker.schedule({ unload() }, REST_MINUTES, TimeUnit.MINUTES)
    }
  }

  /** `quiet`: chỉ cần biết model chọn lệnh nào; nó bắt đầu nói tức là không có lệnh, nên dừng ngay. */
  private fun ask(talk: Conversation, message: String, quiet: Boolean): JSObject {
    val text = StringBuffer()
    val calls = JSONArray()
    val done = CountDownLatch(1)
    var error: Throwable? = null
    talk.sendMessageAsync(message, object : MessageCallback {
      override fun onMessage(message: Message) {
        for (call in message.toolCalls) synchronized(calls) { calls.put(JSONObject().put("name", call.name).put("arguments", JSONObject.wrap(call.arguments))) }
        text.append(message.toString())
      }
      override fun onDone() = done.countDown()
      override fun onError(throwable: Throwable) { error = throwable; done.countDown() }
    })
    var cut = false
    while (!done.await(50, TimeUnit.MILLISECONDS)) {
      if (quiet && !cut && text.isNotBlank()) { cut = true; talk.cancelProcess() }
    }
    if (!cut) error?.let { throw it }
    return JSObject().put("text", if (cut) "" else text.toString()).put("calls", calls)
  }
}
