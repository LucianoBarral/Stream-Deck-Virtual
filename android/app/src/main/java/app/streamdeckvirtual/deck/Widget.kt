package app.streamdeckvirtual.deck

import android.os.SystemClock
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.coerceIn
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import kotlinx.coroutines.delay
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale

private val PT = Locale("pt", "BR")

private val GAUGES = setOf(Show.Cpu, Show.Gpu, Show.Ram, Show.Disk, Show.Battery, Show.Timer)

/** Relógio de ponteiros, redesenhado uma vez por minuto. */
@Composable
private fun Hands(now: Long, color: Color) = Box(
    Modifier.fillMaxSize().drawBehind {
        if (now == 0L) return@drawBehind
        val time = Calendar.getInstance().apply { timeInMillis = now }
        val minutes = time.get(Calendar.MINUTE)
        val r = size.minDimension * 0.45f
        fun hand(angle: Float, from: Float, to: Float, width: Float, alpha: Float = 1f) = rotate(angle) {
            drawLine(Color.White, center.copy(y = center.y - r * from), center.copy(y = center.y - r * to), r * width, StrokeCap.Round, alpha = alpha)
        }
        drawCircle(color, r)
        for (i in 0..11) hand(i * 30f, if (i % 3 == 0) 0.76f else 0.82f, 0.89f, 0.035f, 0.75f)
        hand(time.get(Calendar.HOUR) * 30 + minutes / 2f, 0f, 0.48f, 0.1f)
        hand(minutes * 6f, 0f, 0.74f, 0.065f)
        drawCircle(Color.White, r * 0.075f)
    },
)

/** O conteúdo de uma tecla de informação. Mesmo desenho de ui/src/Widget.svelte. */
@Composable
fun WidgetFace(item: Item, live: Live?, width: Dp, height: Dp, cover: ImageBitmap?) {
    val color = Color(item.color)
    if (item.show == Show.NowPlaying) return Playing(live, width, height, color, cover)

    var now by remember { mutableLongStateOf(0L) }
    // Acorda só quando o texto muda: a cada minuto no relógio, a cada segundo no timer andando.
    LaunchedEffect(item.show, live) {
        if (item.show == Show.Clock || item.show == Show.Analog) while (true) {
            now = System.currentTimeMillis()
            delay(60_000 - now % 60_000 + 15)
        }
        if (item.show == Show.Timer && live?.run == true) while (live.leftNow() > 0) {
            now = SystemClock.elapsedRealtime()
            delay(live.leftNow() % 1000 + 15)
        }
        if (item.show == Show.Stopwatch && live?.run == true) while (true) {
            now = SystemClock.elapsedRealtime()
            delay(1000 - live.leftNow() % 1000 + 15)
        }
        now = SystemClock.elapsedRealtime()
    }
    if (item.show == Show.Analog) return Hands(now, color)
    val left = now.let { live?.leftNow() ?: 0 }
    val dial = item.show in GAUGES
    val value = if (item.show == Show.Timer) (left / (item.minutes * 60_000f)).coerceIn(0f, 1f) else live?.value ?: 0f
    val text = when (item.show) {
        Show.Clock -> if (now == 0L) "" else SimpleDateFormat("HH:mm", PT).format(Date(now))
        Show.Timer -> if (live == null) "" else countdown(left)
        Show.Stopwatch -> if (live == null) "" else countdown(left / 1000 * 1000)
        else -> live?.text.orEmpty()
    }
    val sub = when (item.show) {
        Show.Clock -> if (now == 0L) "" else SimpleDateFormat("EEE, d 'de' MMM", PT).format(Date(now)).replace(".", "")
        Show.Timer -> if (live?.on == true) "Terminou" else item.label
        else -> live?.sub?.ifEmpty { null } ?: item.label
    }
    Box(
        Modifier.fillMaxSize().drawBehind {
            if (!dial) return@drawBehind
            val d = size.minDimension * 0.82f
            val at = Offset((size.width - d) / 2, (size.height - d) / 2)
            val stroke = Stroke(d * 0.07f, cap = StrokeCap.Round)
            drawArc(Color(0xFF34363B), 135f, 270f, false, at, Size(d, d), style = stroke)
            if (value > 0.004f) drawArc(color, 135f, 270f * value, false, at, Size(d, d), style = stroke)
        },
        Alignment.Center,
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
            val big = min(height * if (dial) 0.25f else 0.36f, width * 1.5f / maxOf(4, text.length))
            Line(text, big, Tokens.Ink)
            if (sub.isNotEmpty())
                Line(sub, (height * 0.12f).coerceIn(11.dp, 17.dp), Tokens.InkSoft, if (dial) Modifier.padding(horizontal = width * 0.18f) else Modifier)
        }
    }
}

@Composable
private fun Line(text: String, size: Dp, color: Color, modifier: Modifier = Modifier) {
    val font = with(LocalDensity.current) { size.toSp() }
    BasicText(
        text, modifier, Legend.copy(color = color, fontSize = font, lineHeight = font * 1.15f, fontFeatureSettings = "tnum"),
        maxLines = 1, overflow = TextOverflow.Ellipsis,
    )
}

@Composable
private fun Playing(live: Live?, width: Dp, height: Dp, color: Color, cover: ImageBitmap?) {
    val wide = width > height * 1.5f
    val paused = live != null && !live.off && live.on != true
    val font = (height * 0.16f).coerceIn(12.dp, 20.dp)

    @Composable
    fun Art(modifier: Modifier) = Box(modifier, Alignment.Center) {
        val context = LocalContext.current
        if (cover != null) Image(cover, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
        else Icons.get(context, "music")?.let { Glyph(it, height * 0.32f, color) }
        if (paused) Box(Modifier.fillMaxSize().background(Tokens.Well.copy(alpha = 0.5f)), Alignment.Center) {
            Icons.get(context, "pause")?.let { Glyph(it, height * 0.24f, Color.White) }
        }
    }

    @Composable
    fun Words(modifier: Modifier) = Column(modifier, Arrangement.spacedBy(2.dp)) {
        Line(live?.text.orEmpty(), font, Tokens.Ink)
        if (!live?.sub.isNullOrEmpty()) Line(live!!.sub!!, font * 0.85f, Tokens.InkSoft)
    }

    val dim = Modifier.fillMaxSize().alpha(if (live?.off == true) 0.6f else 1f)
    if (wide) Row(dim, verticalAlignment = Alignment.CenterVertically) {
        Art(Modifier.size(height))
        Words(Modifier.weight(1f).padding(horizontal = 12.dp))
    } else Box(dim) {
        Art(if (cover == null) Modifier.fillMaxSize().padding(bottom = height * 0.26f) else Modifier.fillMaxSize())
        Words(
            Modifier.align(Alignment.BottomStart).fillMaxWidth()
                .background(Brush.verticalGradient(0f to Color.Transparent, 0.6f to Tokens.Well.copy(alpha = 0.9f)))
                .padding(start = 8.dp, end = 8.dp, top = 22.dp, bottom = 8.dp),
        )
    }
}
