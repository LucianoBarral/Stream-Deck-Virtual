package app.streamdeckvirtual.deck

import android.view.HapticFeedbackConstants
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlin.math.abs
import kotlin.math.roundToInt

private val GLASS = 60.dp
private val TRAY = 88.dp

fun stripHeight(compact: Boolean): Dp = if (compact) GLASS else GLASS + Tokens.Gap + TRAY

private val steel = listOf(0xFFEEF1F2, 0xFF98A1A6, 0xFFDDE2E4, 0xFF7D868B, 0xFFE6EAEB, 0xFF949DA2, 0xFFDCE1E3, 0xFF868F94, 0xFFEEF1F2).map { Color(it) }
private val knurl = List(121) { if (it % 2 == 0) Color(0xFF2C2F32) else Color(0xFFA3AAAE) }

/** Um knob de metal. O desenho é montado uma vez; girar só muda o ângulo do traço. */
fun Modifier.metal(off: Boolean = false, value: () -> Float) = drawWithCache {
    val c = Offset(size.width / 2, size.height / 2)
    val r = size.minDimension / 2
    val rim = Brush.sweepGradient(knurl, c)
    val face = Brush.sweepGradient(steel, c)
    val shadow = Brush.radialGradient(0.8f to Color.Black.copy(alpha = 0.8f), 1f to Color.Transparent, center = c.copy(y = c.y + r * 0.16f), radius = r * 1.18f)
    onDrawBehind {
        drawCircle(shadow, r * 1.18f, c.copy(y = c.y + r * 0.16f))
        drawCircle(rim, r, c)
        drawCircle(face, r * 0.86f, c)
        rotate(value() * 270 - 135, c) {
            drawLine(Color(0xFF17181A), Offset(c.x, c.y - r * 0.76f), Offset(c.x, c.y - r * 0.36f), r * 0.11f, StrokeCap.Round)
        }
        if (off) drawCircle(Color.Black, r, c, alpha = 0.4f)
    }
}

/** Gesto de knob: girar arrastando, e apertar é soltar sem ter girado. */
fun Modifier.turning(key: Any, current: () -> Float, onDown: (Boolean) -> Unit, onTurn: (Float) -> Unit, onPress: () -> Unit) = pointerInput(key) {
    awaitEachGesture {
        val first = awaitFirstDown()
        first.consume()
        onDown(true)
        var last = first.position
        var value = current()
        var turned = false
        while (true) {
            val change = awaitPointerEvent().changes.firstOrNull { it.id == first.id } ?: break
            if (!change.pressed) {
                if (!turned) onPress()
                break
            }
            val turn = (change.position.x - last.x) - (change.position.y - last.y)
            change.consume()
            if (!turned && abs(turn) < viewConfiguration.touchSlop / 2) continue
            turned = true
            last = change.position
            value = (value + turn / 220.dp.toPx()).coerceIn(0f, 1f)
            onTurn(value)
        }
        onDown(false)
    }
}

/** A faixa de vidro com os níveis e os knobs embaixo. `compact` deixa só a faixa, para telas baixas. */
@Composable
fun Strip(dials: List<Item>, live: Map<String, Live>, enabled: Boolean, compact: Boolean, icon: @Composable (String, Dp, Color) -> Unit, onLevel: (Item, Float) -> Unit, onPress: (Item) -> Unit) {
    Row(
        Modifier.fillMaxWidth().height(stripHeight(compact)).drawWithCache {
            val glass = Brush.linearGradient(listOf(Color(0xFF15181D), Color(0xFF0B0C0F), Color(0xFF14171C)), Offset.Zero, Offset(size.width, GLASS.toPx()))
            val top = GLASS.toPx() + Tokens.Gap.toPx()
            val tray = Brush.verticalGradient(listOf(Color(0xFF070709), Color(0xFF19191B)), top, size.height)
            onDrawBehind {
                val edge = 3.dp.toPx()
                val line = 1.dp.toPx()
                fun pane(out: Float, color: Color) =
                    drawRoundRect(color, Offset(-out, -out), Size(size.width + out * 2, GLASS.toPx() + out * 2), CornerRadius(9.dp.toPx() + out))
                pane(edge + line, Color(0xFF36363A))
                pane(edge, Color(0xFF050506))
                drawRoundRect(glass, size = Size(size.width, GLASS.toPx()), cornerRadius = CornerRadius(9.dp.toPx()))
                if (!compact) drawRoundRect(tray, Offset(0f, top), Size(size.width, size.height - top), CornerRadius(26.dp.toPx()))
            }
        },
    ) {
        for (d in dials) Dial(d, live[d.id], enabled, compact, Modifier.weight(1f), icon, onLevel, onPress)
    }
}

@Composable
private fun Dial(item: Item, live: Live?, enabled: Boolean, compact: Boolean, modifier: Modifier, icon: @Composable (String, Dp, Color) -> Unit, onLevel: (Item, Float) -> Unit, onPress: (Item) -> Unit) {
    var down by remember { mutableStateOf(false) }
    var drag by remember { mutableStateOf<Float?>(null) }
    val current by rememberUpdatedState(drag ?: live?.value ?: 0f)
    val view = LocalView.current
    // Segura o valor do dedo até o PC confirmar, para o knob não pular de volta.
    LaunchedEffect(down, live) {
        if (!down && drag != null) {
            delay(200)
            drag = null
        }
    }
    fun turn(v: Float) {
        // Um estalo a cada 5%, como o knob de verdade.
        if ((v * 20).toInt() != (current * 20).toInt()) view.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
        drag = v
        onLevel(item, v)
    }
    val words = drag?.let { "${(it * 100).roundToInt()}%" } ?: live?.text.orEmpty()
    val off = live?.off == true

    Column(
        modifier.fillMaxHeight()
            .then(if (enabled) Modifier.turning(item, { current }, { down = it }, ::turn) { onPress(item) } else Modifier)
            .clearAndSetSemantics {
                contentDescription = item.label.ifEmpty { "Knob sem nome" }
                stateDescription = words
                progressBarRangeInfo = ProgressBarRangeInfo(current, 0f..1f)
                setProgress { onLevel(item, it); true }
                onClick { onPress(item); true }
            },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Column(Modifier.fillMaxWidth().height(GLASS).padding(horizontal = 14.dp, vertical = 7.dp).alpha(if (off) 0.5f else 1f), Arrangement.SpaceBetween) {
            BasicText(item.label, style = Legend.copy(color = Color(0xFFC9CBD0), fontSize = Legend.fontSize * 0.87f), maxLines = 1, overflow = TextOverflow.Ellipsis)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                if (item.icons.isNotEmpty()) Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    for (name in item.iconsNow(live)) icon(name, if (item.icons.size > 1) 18.dp else 24.dp, Color(item.color))
                }
                Column(Modifier.weight(1f), Arrangement.spacedBy(4.dp)) {
                    BasicText(words, Modifier.fillMaxWidth(), Legend.copy(textAlign = TextAlign.End, fontFeatureSettings = "tnum"), maxLines = 1)
                    Box(
                        Modifier.fillMaxWidth().height(4.dp).drawBehind {
                            val round = CornerRadius(size.height / 2)
                            drawRoundRect(Color(0xFF3B3E45), cornerRadius = round)
                            drawRoundRect(if (live?.on == true) Tokens.Fail else Color.White, size = Size(size.width * current, size.height), cornerRadius = round)
                        },
                    )
                }
            }
        }
        if (!compact) Box(Modifier.weight(1f).padding(top = Tokens.Gap), Alignment.Center) { Box(Modifier.size(64.dp).metal(off) { current }) }
    }
}
