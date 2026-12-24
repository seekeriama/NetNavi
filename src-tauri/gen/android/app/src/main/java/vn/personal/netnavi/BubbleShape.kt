package vn.personal.netnavi

import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Outline
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.drawable.Drawable

/** Nền bong bóng thoại: bo góc, có đuôi ở cạnh trái hoặc phải chỉ vào người nói. */
class BubbleShape(color: Int, private val radius: Float, private val tail: Float) : Drawable() {
  private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { this.color = color }
  private val path = Path()
  private var left = true
  private var at = 0f

  /** Đuôi nằm bên trái hay phải, và độ cao của mũi đuôi tính từ đỉnh bong bóng. */
  fun point(left: Boolean, at: Float) {
    this.left = left
    this.at = at
    rebuild(bounds)
    invalidateSelf()
  }

  override fun onBoundsChange(bounds: Rect) = rebuild(bounds)

  private fun rebuild(b: Rect) {
    path.reset()
    if (b.isEmpty) return
    val from = b.left + if (left) tail else 0f
    val to = b.right - if (left) 0f else tail
    path.addRoundRect(from, b.top.toFloat(), to, b.bottom.toFloat(), radius, radius, Path.Direction.CW)
    val y = (b.top + at).coerceIn(b.top + radius + tail * 0.6f, maxOf(b.top + radius + tail * 0.6f, b.bottom - radius - tail * 0.6f))
    val base = if (left) from + 1 else to - 1
    val tip = if (left) b.left.toFloat() else b.right.toFloat()
    val arrow = Path().apply {
      moveTo(base, y - tail * 0.7f)
      quadTo((base + tip) / 2, y - tail * 0.1f, tip, y)
      quadTo((base + tip) / 2, y + tail * 0.4f, base, y + tail * 0.7f)
      close()
    }
    path.op(arrow, Path.Op.UNION)
  }

  override fun draw(canvas: Canvas) = canvas.drawPath(path, paint)
  override fun getOutline(outline: Outline) = outline.setPath(path)
  override fun setAlpha(alpha: Int) { paint.alpha = alpha }
  override fun setColorFilter(filter: ColorFilter?) { paint.colorFilter = filter }
  @Deprecated("Deprecated in Java")
  override fun getOpacity() = PixelFormat.TRANSLUCENT
}
