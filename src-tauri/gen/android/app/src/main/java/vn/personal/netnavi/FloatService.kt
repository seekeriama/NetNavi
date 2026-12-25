package vn.personal.netnavi

import android.Manifest
import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.content.res.ColorStateList
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.PixelFormat
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.util.Base64
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.WindowManager
import android.view.WindowManager.LayoutParams
import android.view.animation.DecelerateInterpolator
import android.widget.Button
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import app.tauri.plugin.Channel
import app.tauri.plugin.JSObject
import kotlin.math.abs

/** Navi thu nhỏ đứng trên các ứng dụng khác: kéo để dời chỗ, chạm để nói chuyện. */
class FloatService : Service() {
  private enum class Mode { IDLE, LISTENING, THINKING, TALKING, ASKING }

  private val main = Handler(Looper.getMainLooper())
  private val windows by lazy { getSystemService(WINDOW_SERVICE) as WindowManager }
  private val prefs by lazy { getSharedPreferences("float", Context.MODE_PRIVATE) }
  private var mode = Mode.IDLE
  private var visible = false
  private var tick = 0
  private var mood = "idle"

  private lateinit var sprite: ImageView
  private lateinit var spriteAt: LayoutParams
  /** Cửa sổ khung thoại, rộng hơn bong bóng một chút để chứa bóng đổ. */
  private lateinit var panel: LinearLayout
  private lateinit var bubble: LinearLayout
  private val shape by lazy { BubbleShape(PAPER, dp(20).toFloat(), dp(TAIL).toFloat()) }
  private lateinit var panelAt: LayoutParams
  private lateinit var line: TextView
  private lateinit var scroll: ScrollView
  private lateinit var talk: Button
  private lateinit var refuse: Button
  private lateinit var open: ImageButton
  private lateinit var close: ImageButton

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    current = this
    buildSprite()
    buildPanel()
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    val channel = NotificationChannel("float", "Navi nổi", NotificationManager.IMPORTANCE_MIN)
    getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
    val note = Notification.Builder(this, "float")
      .setSmallIcon(R.mipmap.ic_launcher_foreground)
      .setContentTitle(label("running"))
      .setContentIntent(PendingIntent.getActivity(this, 0, appIntent(), PendingIntent.FLAG_IMMUTABLE))
      .setOngoing(true)
      .build()
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
      // Khai báo micro khi chưa được cấp quyền thì hệ thống từ chối cả dịch vụ.
      val mic = checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
      startForeground(NOTE, note, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE or if (mic) ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE else 0)
    } else startForeground(NOTE, note)
    talk.text = label("talk")
    refuse.text = label("no")
    open.contentDescription = label("open")
    close.contentDescription = label("hide")
    resize()
    draw()
    return START_NOT_STICKY
  }

  // Vuốt bỏ ứng dụng thì lõi Rust cũng dừng, navi không còn ai trả lời.
  override fun onTaskRemoved(rootIntent: Intent?) = stopSelf()

  override fun onDestroy() {
    hide()
    if (current === this) current = null
    super.onDestroy()
  }

  // Hiện và ẩn

  fun show() {
    if (visible || frames.isEmpty()) return
    try {
      windows.addView(sprite, spriteAt)
      visible = true
    } catch (e: RuntimeException) {
      return // quyền vừa bị thu hồi
    }
    animate()
  }

  fun hide() {
    main.removeCallbacksAndMessages(null)
    if (!visible) return
    visible = false
    if (mode == Mode.LISTENING) VoicePlugin.current?.stopHearing()
    if (mode != Mode.THINKING) become(Mode.IDLE)
    closePanel()
    windows.removeView(sprite)
  }

  private fun openPanel(text: String) {
    line.text = text
    scroll.scrollTo(0, 0)
    if (!visible) return
    val fresh = panel.parent == null
    if (fresh) windows.addView(panel, panelAt)
    placePanel()
    if (fresh) {
      // Bong bóng nở ra từ phía navi.
      bubble.pivotX = if (onLeft()) 0f else (panelAt.width - 2 * dp(SHADE)).toFloat()
      bubble.pivotY = dp(size.head).toFloat()
      bubble.scaleX = 0.8f; bubble.scaleY = 0.8f; bubble.alpha = 0f
      bubble.animate().scaleX(1f).scaleY(1f).alpha(1f).setDuration(180).setInterpolator(DecelerateInterpolator()).start()
    }
  }

  private fun closePanel() {
    if (panel.parent != null) windows.removeView(panel)
  }

  private fun onLeft() = spriteAt.x + spriteAt.width / 2 < screen().first / 2

  /** Đặt bong bóng ngang hàng với navi, đuôi chỉ vào đầu. */
  private fun placePanel() {
    if (panel.parent == null) return
    val (width, height) = screen()
    val left = onLeft()
    val free = (if (left) width - spriteAt.x - spriteAt.width else spriteAt.x) + dp(size.overlap)
    panelAt.width = minOf(free, dp(320))
    val tail = dp(TAIL)
    bubble.setPadding(dp(14) + if (left) tail else 0, dp(12), dp(14) + if (left) 0 else tail, dp(12))
    panel.measure(View.MeasureSpec.makeMeasureSpec(panelAt.width, View.MeasureSpec.EXACTLY), View.MeasureSpec.UNSPECIFIED)
    panelAt.x = if (left) spriteAt.x + spriteAt.width - dp(size.overlap) else spriteAt.x + dp(size.overlap) - panelAt.width
    panelAt.y = spriteAt.y.coerceIn(0, maxOf(0, height - panel.measuredHeight))
    shape.point(left, (spriteAt.y + dp(size.head) - panelAt.y - dp(SHADE)).toFloat())
    bubble.invalidateOutline()
    windows.updateViewLayout(panel, panelAt)
  }

  // Trò chuyện

  private fun tapped() {
    when (mode) {
      Mode.IDLE -> if (panel.parent == null) { openPanel(label("hello")); become(Mode.IDLE) } else closePanel()
      Mode.TALKING -> { VoicePlugin.current?.silence(); become(Mode.IDLE) }
      else -> if (panel.parent == null) openPanel(line.text.toString())
    }
  }

  private fun talkPressed() {
    val voice = VoicePlugin.current ?: return openPanel(label("unavailable"))
    when (mode) {
      Mode.LISTENING -> return voice.finishHearing()
      Mode.THINKING -> return
      Mode.ASKING -> return answer(true)
      else -> {}
    }
    voice.silence()
    become(Mode.LISTENING)
    openPanel(label("listening"))
    voice.hear(language, { line.text = it; placePanel() }) { text, error ->
      if (text != null) {
        become(Mode.THINKING)
        openPanel(label("thinking"))
        send("heard", text)
      } else {
        become(Mode.IDLE)
        val reason = listOf("denied", "network", "unavailable").find { error.orEmpty().startsWith(it) } ?: "unheard"
        if (visible) openPanel(label(reason))
      }
    }
  }

  fun reply(text: String, feeling: String) {
    mood = if (feeling == "happy") "happy" else "talk"
    become(Mode.TALKING)
    openPanel(text)
    val words = text.replace(UNSPOKEN, " ").trim()
    val voice = VoicePlugin.current
    val rest = { main.post { if (mode == Mode.TALKING) become(Mode.IDLE) } }
    if (voice == null || words.isEmpty()) rest() else voice.say(language, words) { rest() }
  }

  fun remind(text: String) {
    if (!visible || mode != Mode.IDLE) return
    openPanel(text)
    sprite.setImageBitmap(frames["happy"] ?: frames["idle"])
  }

  /** Hỏi trước khi mở liên kết. */
  fun confirm(url: String) {
    if (!visible) return
    become(Mode.ASKING)
    openPanel("${label("ask")}\n$url")
  }

  private fun answer(yes: Boolean) {
    become(Mode.THINKING)
    openPanel(label("thinking"))
    send(if (yes) "approve" else "refuse", "")
  }

  private fun send(kind: String, text: String) {
    events?.send(JSObject().put("kind", kind).put("text", text))
  }

  fun openApp() = startActivity(appIntent())

  private fun appIntent() = Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)

  // Hình ảnh

  private fun become(next: Mode) {
    mode = next
    talk.text = label(when (next) { Mode.LISTENING -> "stop"; Mode.ASKING -> "yes"; else -> "talk" })
    talk.isEnabled = next != Mode.THINKING
    talk.alpha = if (talk.isEnabled) 1f else 0.5f
    val icon = when (next) { Mode.ASKING -> null; Mode.LISTENING -> getDrawable(R.drawable.float_stop); else -> getDrawable(R.drawable.float_mic) }
    icon?.setTint(ON_AMBER)
    icon?.setBounds(0, 0, dp(20), dp(20))
    talk.setCompoundDrawablesRelative(icon, null, null, null)
    refuse.visibility = if (next == Mode.ASKING) View.VISIBLE else View.GONE
    for (b in listOf(open, close)) b.visibility = if (next == Mode.ASKING) View.GONE else View.VISIBLE
    if (visible) animate()
  }

  /** Chỉ vẽ lại khi đổi dáng, để không tốn pin lúc đứng yên. */
  private fun animate() {
    main.removeCallbacksAndMessages(null)
    tick++
    draw()
    val wait = when (mode) {
      Mode.TALKING -> 150L
      Mode.IDLE -> if (tick % 2 == 0) 130L else 3600L
      else -> return
    }
    main.postDelayed(::animate, wait)
  }

  private fun draw() {
    val name = when (mode) {
      Mode.IDLE -> if (tick % 2 == 0) "blink" else "idle"
      Mode.LISTENING, Mode.ASKING -> "listen"
      Mode.THINKING -> "think"
      Mode.TALKING -> if (tick % 2 == 0) mood else "${mood}2"
    }
    sprite.setImageBitmap(frames[name] ?: frames["idle"])
  }

  @SuppressLint("ClickableViewAccessibility")
  private fun buildSprite() {
    sprite = ImageView(this).apply { contentDescription = "Navi" }
    spriteAt = overlay(dp(size.width), dp(size.height))
    val (width, height) = screen()
    // Kiểu navi có thể đã đổi từ lần trước, nên giữ lại phía màn hình chứ không giữ đúng số cũ.
    val left = prefs.getInt("x", width) < width / 2
    spriteAt.x = if (left) 0 else width - spriteAt.width
    spriteAt.y = prefs.getInt("y", height / 2).coerceIn(0, maxOf(0, height - spriteAt.height))
    val slop = ViewConfiguration.get(this).scaledTouchSlop
    var downX = 0f; var downY = 0f; var fromX = 0; var fromY = 0; var moved = false; var spoke = false
    sprite.setOnTouchListener { _, e ->
      when (e.actionMasked) {
        MotionEvent.ACTION_DOWN -> { downX = e.rawX; downY = e.rawY; fromX = spriteAt.x; fromY = spriteAt.y; moved = false }
        MotionEvent.ACTION_MOVE -> {
          val dx = e.rawX - downX; val dy = e.rawY - downY
          if (moved || abs(dx) > slop || abs(dy) > slop) {
            if (!moved) {
              // Cất bong bóng lúc kéo, thả ra thì hiện lại đúng phía.
              moved = true
              spoke = panel.parent != null
              closePanel()
            }
            moveTo(fromX + dx.toInt(), fromY + dy.toInt())
          }
        }
        MotionEvent.ACTION_UP -> if (!moved) tapped() else {
          // Dạt vào cạnh gần nhất để ít che màn hình.
          val (w, _) = screen()
          moveTo(if (spriteAt.x + spriteAt.width / 2 < w / 2) 0 else w - spriteAt.width, spriteAt.y)
          prefs.edit().putInt("x", spriteAt.x).putInt("y", spriteAt.y).apply()
          if (spoke) openPanel(line.text.toString())
        }
      }
      true
    }
  }

  /** Đổi khung theo kiểu navi vừa chọn, giữ nguyên chân và phía màn hình. */
  private fun resize() {
    val width = dp(size.width); val height = dp(size.height)
    if (width == spriteAt.width && height == spriteAt.height) return
    val left = onLeft()
    val feet = spriteAt.y + spriteAt.height
    spriteAt.width = width
    spriteAt.height = height
    moveTo(if (left) 0 else screen().first - width, feet - height)
  }

  private fun moveTo(x: Int, y: Int) {
    val (width, height) = screen()
    spriteAt.x = x.coerceIn(0, width - spriteAt.width)
    spriteAt.y = y.coerceIn(0, maxOf(0, height - spriteAt.height))
    if (visible) windows.updateViewLayout(sprite, spriteAt)
  }

  @SuppressLint("ClickableViewAccessibility")
  private fun buildPanel() {
    line = TextView(this).apply {
      setTextColor(INK)
      textSize = 16f
      setLineSpacing(0f, 1.15f)
    }
    scroll = object : ScrollView(this) {
      override fun onMeasure(width: Int, height: Int) = super.onMeasure(width, MeasureSpec.makeMeasureSpec(dp(200), MeasureSpec.AT_MOST))
    }.apply {
      isVerticalFadingEdgeEnabled = true
      addView(line)
    }
    talk = button(AMBER, ON_AMBER) { talkPressed() }
    refuse = button(MIST, INK) { answer(false) }
    open = iconButton(R.drawable.float_open) { openApp() }
    close = iconButton(R.drawable.float_hide) {
      VoicePlugin.current?.silence()
      hide()
    }
    val row = LinearLayout(this).apply {
      gravity = Gravity.CENTER_VERTICAL
      setPadding(0, dp(12), 0, 0)
      addView(talk, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, dp(44)))
      addView(refuse, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, dp(44)).apply { leftMargin = dp(8) })
      addView(View(context), LinearLayout.LayoutParams(0, 0, 1f)) // đẩy hai nút phụ sang phải
      for (b in listOf(open, close)) addView(b, LinearLayout.LayoutParams(dp(44), dp(44)).apply { leftMargin = dp(8) })
    }
    bubble = LinearLayout(this).apply {
      orientation = LinearLayout.VERTICAL
      background = shape
      elevation = dp(6).toFloat()
      addView(scroll)
      addView(row)
    }
    panel = LinearLayout(this).apply {
      setPadding(dp(SHADE), dp(SHADE), dp(SHADE), dp(SHADE))
      clipToPadding = false
      clipChildren = false
      addView(bubble, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
      setOnTouchListener { _, e ->
        if (e.actionMasked == MotionEvent.ACTION_OUTSIDE && mode == Mode.IDLE) closePanel()
        false
      }
    }
    panelAt = overlay(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT)
    panelAt.flags = panelAt.flags or LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH or LayoutParams.FLAG_HARDWARE_ACCELERATED // bóng đổ cần GPU
    become(Mode.IDLE)
  }

  private fun button(fill: Int, ink: Int, press: () -> Unit) = Button(this, null, 0).apply {
    background = pill(fill)
    setTextColor(ink)
    textSize = 15f
    typeface = Typeface.create("sans-serif-medium", Typeface.NORMAL)
    isAllCaps = false
    isSingleLine = true
    gravity = Gravity.CENTER
    compoundDrawablePadding = dp(6)
    setPadding(dp(14), 0, dp(14), 0)
    filterTouchesWhenObscured = true // bỏ qua cú chạm khi có cửa sổ khác che lên
    setOnClickListener { press() }
  }

  private fun iconButton(icon: Int, press: () -> Unit) = ImageButton(this, null, 0).apply {
    background = pill(MIST)
    setImageResource(icon)
    setColorFilter(INK)
    scaleType = ImageView.ScaleType.CENTER
    filterTouchesWhenObscured = true
    setOnClickListener { press() }
  }

  private fun pill(color: Int) = RippleDrawable(ColorStateList.valueOf(0x33000000),
    GradientDrawable().apply { setColor(color); cornerRadius = dp(22).toFloat() }, null)

  private fun overlay(width: Int, height: Int) =
    LayoutParams(width, height, LayoutParams.TYPE_APPLICATION_OVERLAY, LayoutParams.FLAG_NOT_FOCUSABLE, PixelFormat.TRANSLUCENT)
      .apply { gravity = Gravity.TOP or Gravity.START }

  private fun dp(n: Int) = (n * resources.displayMetrics.density).toInt()

  private fun screen(): Pair<Int, Int> {
    val m = resources.displayMetrics
    return m.widthPixels to m.heightPixels
  }

  companion object {
    private const val NOTE = 0x6e617669
    private const val INK = 0xFF0B1A45.toInt()
    private const val PAPER = 0xFFFFFFFF.toInt()
    private const val MIST = 0xFFE6ECFA.toInt()
    private const val AMBER = 0xFFF2B632.toInt()
    private const val ON_AMBER = 0xFF2A1A05.toInt()
    // Kích thước tính bằng dp
    private const val TAIL = 12
    private const val SHADE = 10
    /** Địa chỉ web, ký hiệu Markdown và emoji không nên đọc thành lời. */
    private val UNSPOKEN = Regex("""https?://\S+|[*_#`~|>\p{So}\uFE0F]""")

    var current: FloatService? = null
      private set
    private var frames: Map<String, Bitmap> = emptyMap()
    private var labels: Map<String, String> = emptyMap()
    private var size = FloatSize()
    private var language = "vi-VN"
    private var events: Channel? = null

    private fun label(name: String) = labels[name].orEmpty()

    fun setUp(args: FloatArgs) {
      args.frames?.let { all ->
        frames = all.mapValues { (_, png) -> Base64.decode(png, Base64.DEFAULT).let { BitmapFactory.decodeByteArray(it, 0, it.size) } }
      }
      labels = args.labels
      size = args.shape
      language = args.language
      events = args.onEvent
    }
  }
}
