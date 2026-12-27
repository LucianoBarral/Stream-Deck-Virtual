package app.streamdeckvirtual.deck

import android.content.Context
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Image
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.graphics.vector.rememberVectorPainter
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlin.math.roundToInt

val Body = TextStyle(color = Tokens.Ink, fontSize = 16.sp, fontFamily = FontFamily(Font(R.font.barlow)))
val Legend = TextStyle(color = Tokens.Ink, fontSize = 15.sp, lineHeight = 16.sp, fontFamily = FontFamily(Font(R.font.barlow_semi)))

/** Ícones gerados a partir dos mesmos do editor. Cada um só é montado quando aparece. */
object Icons {
    private var paths: Map<String, String>? = null
    private val built = HashMap<String, ImageVector>()

    fun get(context: Context, name: String): ImageVector? = built[name] ?: run {
        val all = paths ?: context.assets.open("icons.txt").bufferedReader().readLines()
            .associate { it.substringBefore('\t') to it.substringAfter('\t') }.also { paths = it }
        val icon = ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f)
        for (path in (all[name] ?: return null).split('|')) icon.addPath(
            PathParser().parsePathString(path).toNodes(),
            stroke = SolidColor(Color.White), strokeLineWidth = 1.9f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round,
        )
        icon.build().also { built[name] = it }
    }
}

@Composable
fun Glyph(vector: ImageVector, size: Dp, color: Color) {
    Image(rememberVectorPainter(vector), null, Modifier.size(size), colorFilter = ColorFilter.tint(color))
}

/** Um toque que acende as vizinhas. `at` diferencia toques seguidos na mesma tecla. */
@Immutable
data class Burst(val source: Item, val at: Long)

private val TOUCHABLE = setOf(Show.Timer, Show.Stopwatch, Show.Counter, Show.NowPlaying)
private const val HOLD_MS = 450L

@Composable
fun Keycap(
    item: Item, width: Dp, height: Dp, enabled: Boolean, live: Live?, status: Status?, burst: Burst?, cover: ImageBitmap?,
    icon: @Composable (size: Dp, color: Color) -> Unit,
    onPress: (Item, hold: Boolean) -> Unit, onLight: (Item) -> Unit, onLevel: (Item, Float) -> Unit,
) {
    val color = Color(item.color)
    val on = Color(ink(item.color))
    val isLevel = item.kind == Kind.Slider || item.kind == Kind.Knob
    val vertical = item.h >= item.w
    val muted = isLevel && live?.on == true
    val rang = item.show == Show.Timer && live?.on == true
    val dark = isLevel || item.kind == Kind.Widget
    // Relógio, CPU e memória só informam: não reagem ao toque.
    val still = item.kind == Kind.Widget && item.show !in TOUCHABLE
    var down by remember { mutableStateOf(false) }
    var drag by remember { mutableStateOf<Float?>(null) }
    val press = remember { Animatable(0f) }
    val glow = remember { Animatable(0f) }
    val spill = remember(burst, item) { burst?.let { spill(it.source, item) } }
    val failed = status?.state == "failed"
    val toggles = item.kind == Kind.Button && live?.on != null
    val lit = toggles && live?.on == true || rang
    val flash = !isLevel && down || status?.state == "started"
    val shine by animateFloatAsState(if (flash) 0.3f else 0f, tween(if (flash) 40 else 260), label = "brilho")
    val value = drag ?: live?.value ?: 0f
    val current by rememberUpdatedState(value)

    LaunchedEffect(down) {
        if (down) press.animateTo(1f, tween(50)) else press.animateTo(0f, Tokens.springPress())
    }
    LaunchedEffect(burst) {
        val s = spill ?: return@LaunchedEffect
        glow.snapTo(0f)
        delay(s.delay.toLong())
        glow.animateTo(s.power * 0.55f, tween(130))
        glow.animateTo(0f, tween(390))
    }
    // O timer terminado pisca por alguns segundos e depois fica aceso, sem gastar mais quadros.
    val pulse = remember { Animatable(0f) }
    LaunchedEffect(rang) {
        if (rang) repeat(6) {
            pulse.animateTo(1f, tween(450))
            pulse.animateTo(0f, tween(450))
        } else pulse.snapTo(0f)
    }
    // Segura o valor do dedo até o PC confirmar, para o controle não pular de volta.
    LaunchedEffect(down, live) {
        if (!down && drag != null) {
            delay(200)
            drag = null
        }
    }

    val gestures = if (!enabled || still) Modifier
    else if (item.kind == Kind.Knob) Modifier.turning(item, { current }, { down = it }, { drag = it; onLevel(item, it) }) { onPress(item, false) }
    else Modifier.pointerInput(item) {
        awaitEachGesture {
            val first = awaitFirstDown()
            first.consume()
            down = true
            if (isLevel) {
                fun set(v: Float) {
                    val next = v.coerceIn(0f, 1f)
                    drag = next
                    onLevel(item, next)
                }
                val inset = 14.dp.toPx()
                fun absolute(p: Offset) =
                    if (vertical) (size.height - inset - p.y) / (size.height - inset * 2) else (p.x - inset) / (size.width - inset * 2)
                set(absolute(first.position))
                while (true) {
                    val change = awaitPointerEvent().changes.firstOrNull { it.id == first.id } ?: break
                    if (!change.pressed) break
                    set(absolute(change.position))
                    change.consume()
                }
            } else {
                onLight(item)
                if (item.hold) {
                    var long = true
                    withTimeoutOrNull(HOLD_MS) {
                        val up = waitForUpOrCancellation()
                        long = false
                        if (up != null) onPress(item, false)
                    }
                    if (long) {
                        onLight(item)
                        onPress(item, true)
                        waitForUpOrCancellation()
                    }
                } else {
                    onPress(item, false) // Sem ação ao segurar, dispara já ao encostar: menor latência.
                    waitForUpOrCancellation()
                }
            }
            down = false
        }
    }

    val words = when {
        !isLevel -> null
        drag != null -> "${(value * 100).roundToInt()}%"
        else -> live?.text.orEmpty()
    }
    val description = listOfNotNull(item.label, live?.text.takeIf { item.kind == Kind.Widget }).filter { it.isNotEmpty() }.joinToString(" ").ifEmpty { "Tecla sem nome" }

    Box(
        Modifier
            .size(width, height)
            .drawBehind {
                // Moldura preta em volta da tela da tecla. Acesa, ela brilha.
                val round = CornerRadius(Tokens.Radius.toPx())
                val line = 1.dp.toPx()
                val bright = lit || status?.state == "done"
                val halo = if (failed) Tokens.Fail else if (bright) lerp(color, Color.White, 0.25f) else Color(0xFF3A3A3F)
                val out = if (failed || bright) 3 * line else line
                drawRoundRect(halo, Offset(-out, -out), Size(size.width + out * 2, size.height + out * 2), CornerRadius(round.x + out), alpha = if (out > line) 0.6f else 1f)
                drawRoundRect(if (failed) Tokens.Fail else if (bright) Color.White else Color(0xFF050506), cornerRadius = round)
            }
            .then(gestures)
            .clearAndSetSemantics {
                contentDescription = description
                if (isLevel) {
                    progressBarRangeInfo = ProgressBarRangeInfo(value, 0f..1f)
                    if (words != null) stateDescription = words
                    setProgress { onLevel(item, it); true }
                } else if (!still) {
                    role = Role.Button
                    if (failed) stateDescription = status?.error ?: "Falhou"
                    onClick { onPress(item, false); true }
                    if (item.hold) onLongClick { onPress(item, true); true }
                }
            }
            .padding(4.dp)
            .graphicsLayer {
                val depth = if (isLevel) 0.3f else 1f
                translationY = press.value * 2.dp.toPx() * depth
                val s = 1 - press.value * 0.045f * depth
                scaleX = s
                scaleY = s
            }
            .clip(RoundedCornerShape(Tokens.Radius - 4.dp))
            // Os gradientes são montados uma vez por tamanho e cor.
            .drawWithCache {
                val lean = size.height * 0.13f // Pela altura, para a tecla larga ter a mesma inclinação.
                val slope = Offset(size.width / 2 + lean, 0f) to Offset(size.width / 2 - lean, size.height)
                val screen = if (dark) Brush.linearGradient(0f to Color(0xFF1B1C20), 0.5f to Color(0xFF0C0D0F), start = slope.first, end = slope.second)
                else Brush.linearGradient(0f to lerp(color, Color.White, 0.14f), 0.42f to color, 1f to lerp(color, Color.Black, 0.22f), start = slope.first, end = slope.second)
                val fill = Brush.verticalGradient(listOf(color, lerp(color, Color.Black, 0.38f)))
                val gloss = Brush.verticalGradient(0f to Color.White.copy(alpha = 0.14f), 0.34f to Color.Transparent)
                val lip = Brush.verticalGradient(0.93f to Color.Transparent, 1f to Color.White.copy(alpha = 0.3f))
                val rim = Stroke(1.dp.toPx())
                val round = CornerRadius((Tokens.Radius - 4.dp).toPx())
                val tab = Path().apply {
                    val t = 22.dp.toPx()
                    moveTo(size.width - t, 0f); lineTo(size.width, 0f); lineTo(size.width, t); close()
                }
                onDrawWithContent {
                    drawRect(screen)
                    if (item.kind == Kind.Slider) {
                        val v = drag ?: live?.value ?: 0f
                        val alpha = if (muted) 0.3f else 1f
                        if (vertical) drawRect(fill, Offset(0f, size.height * (1 - v)), Size(size.width, size.height * v), alpha)
                        else drawRect(fill, Offset.Zero, Size(size.width * v, size.height), alpha)
                    }
                    if (toggles && !lit) drawRect(Color.Black, alpha = 0.34f)
                    if (pulse.value > 0f) drawRect(color, alpha = pulse.value * 0.55f)
                    if (item.kind == Kind.Folder) drawPath(tab, on, alpha = 0.45f)
                    drawContent()
                    // O reflexo do vidro fica por cima de tudo, até das capas de disco.
                    if (shine > 0f) drawRect(Color.White, alpha = shine)
                    drawRect(gloss)
                    drawRect(lip)
                    drawRoundRect(Color.White, cornerRadius = round, style = rim, alpha = 0.16f)
                }
            },
        contentAlignment = Alignment.Center,
    ) {
        if (spill != null && burst != null) {
            val light = Color(burst.source.color)
            Box(
                Modifier.fillMaxSize().drawWithCache {
                    val b = Brush.radialGradient(listOf(light, Color.Transparent), Offset(size.width * spill.x, size.height * spill.y), size.maxDimension * 1.15f)
                    onDrawBehind { if (glow.value > 0f) drawRect(b, alpha = glow.value) } // Sem camada própria: ela custava caro na GPU.
                },
            )
        }
        if (item.kind == Kind.Widget && !failed) return@Box WidgetFace(item, live, width - 8.dp, height - 8.dp, cover)
        val small = min(width, height)
        Column(Modifier.padding(6.dp).alpha(if (live?.off == true) 0.45f else 1f), Arrangement.spacedBy(7.dp), Alignment.CenterHorizontally) {
            val tint = if (failed) Tokens.Fail else if (item.kind == Kind.Slider) Color.White else on
            if (item.kind == Kind.Knob && !failed) Box(Modifier.size(small * 0.36f).metal(live?.off == true) { current })
            else icon(small, tint)
            if (words != null) BasicText(words, style = Legend.copy(fontSize = 17.sp))
            if (item.label.isNotEmpty() && small > 58.dp)
                BasicText(item.label, style = Legend.copy(color = if (dark) Tokens.Ink else on, textAlign = TextAlign.Center), maxLines = if (item.icons.size > 3) 1 else 2, overflow = TextOverflow.Ellipsis)
        }
    }
}
