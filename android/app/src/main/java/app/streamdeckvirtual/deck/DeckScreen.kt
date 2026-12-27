package app.streamdeckvirtual.deck

import android.os.SystemClock
import android.view.HapticFeedbackConstants
import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay

private val WORDMARK = buildAnnotatedString {
    append("STREAM DECK ")
    withStyle(SpanStyle(Tokens.InkSoft)) { append("VIRTUAL") }
}
private val BAR = 40.dp
private val MAX_CELL = 190.dp

private fun span(n: Int, cell: Dp) = cell * n + Tokens.Gap * (n - 1)

@Composable
fun DeckScreen(link: Link) {
    val profile = link.profile
    if (profile == null) {
        Box(Modifier.fillMaxSize().background(Tokens.Case), Alignment.Center) {
            BasicText("Procurando o PC…", style = Body.copy(color = Tokens.InkSoft))
        }
        return
    }
    val online = link.state == Link.State.Online
    var trail by remember(profile.id) { mutableStateOf(listOf<String>()) }
    var forward by remember { mutableStateOf(true) }
    var origin by remember { mutableStateOf(TransformOrigin.Center) }
    var burst by remember { mutableStateOf<Burst?>(null) }
    val home = profile.pages.first { it.id == profile.home }
    val page = profile.pages.firstOrNull { it.id == trail.lastOrNull() } ?: home
    val view = LocalView.current

    fun open(id: String) {
        if (id == page.id || profile.pages.none { it.id == id }) return
        forward = true
        // Ir para uma página já aberta é voltar até ela.
        trail = if (id == home.id) emptyList() else if (id in trail) trail.take(trail.indexOf(id) + 1) else trail + id
    }
    fun back() {
        forward = false
        trail = trail.dropLast(1)
    }
    LaunchedEffect(page.id, link.revision) { link.watch(page) }
    // Quem volta de página são as teclas. A seta e o gesto do Android só valem se a página não tiver nenhuma saída.
    val stuck = trail.isNotEmpty() && !page.exit
    BackHandler(trail.isNotEmpty()) { if (stuck) back() }
    DisposableEffect(profile.id, page.id) {
        link.onNav = { if (it is Nav.To) open(it.page) else back() }
        onDispose { link.onNav = null }
    }

    // Só o valor mais novo de cada controle é enviado, no máximo um por quadro. Dois dedos giram dois knobs.
    val pending = remember { LinkedHashMap<String, Float>() }
    val wake = remember { Channel<Unit>(Channel.CONFLATED) }
    fun level(item: Item, v: Float) {
        pending[item.id] = v
        wake.trySend(Unit)
    }
    LaunchedEffect(Unit) {
        for (x in wake) {
            val now = pending.toList()
            pending.clear()
            for ((id, v) in now) link.setLevel(id, v)
            delay(16)
        }
    }

    val icon: @Composable (String, Dp, Color) -> Unit = { name, size, color -> KeyIcon(link, name, size, color) }
    Column(
        Modifier.fillMaxSize().background(Brush.verticalGradient(0f to Color(0xFF2B2B2E), 0.6f to Tokens.Case)).padding(horizontal = Tokens.Pad),
    ) {
        val error = link.status.values.firstOrNull { it.state == "failed" }?.error
        val screen = LocalConfiguration.current
        Box(Modifier.fillMaxWidth().height(BAR), Alignment.CenterStart) {
            if (online && error == null && screen.screenWidthDp >= 560) BasicText(WORDMARK, Modifier.align(Alignment.Center), Legend.copy(letterSpacing = 1.sp))
            Row(verticalAlignment = Alignment.CenterVertically) {
            if (stuck) {
                Icons.get(LocalContext.current, "chevron-left")?.let {
                    Box(
                        Modifier.size(BAR).clip(RoundedCornerShape(10.dp)).clickable { back() }.semantics { contentDescription = "Voltar" },
                        Alignment.Center,
                    ) { Glyph(it, 22.dp, Tokens.InkSoft) }
                }
            }
            BasicText(
                when {
                    !online -> "Sem conexão com o PC. Reconectando…"
                    error != null -> error
                    trail.isNotEmpty() -> page.name
                    else -> profile.name
                },
                style = Legend.copy(color = if (!online || error != null) Tokens.Fail else Tokens.InkSoft),
                maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
            }
        }

        AnimatedContent(
            page, Modifier.weight(1f).fillMaxWidth().padding(bottom = Tokens.Pad).alpha(if (online) 1f else 0.4f),
            transitionSpec = {
                val (from, to) = if (forward) 0.55f to 1.12f else 1.12f to 0.55f
                (scaleIn(Tokens.springMove(), from, origin) + fadeIn(tween(140)))
                    .togetherWith(scaleOut(tween(160), to, origin) + fadeOut(tween(120)))
            },
            contentAlignment = Alignment.Center, contentKey = { it.id }, label = "página",
        ) { shown ->
            BoxWithConstraints(Modifier.fillMaxSize(), Alignment.Center) {
                val cell = min(
                    min((maxWidth - Tokens.Gap * (shown.cols - 1)) / shown.cols, (maxHeight - Tokens.Gap * (shown.rows - 1)) / shown.rows), MAX_CELL,
                )
                val (w, h) = span(shown.cols, cell) to span(shown.rows, cell)
                val (areaW, areaH) = maxWidth to maxHeight
                val (left, top) = (areaW - w) / 2 to (areaH - h) / 2
                Box(Modifier.size(w, h)) {
                    for (item in shown.items) key(item.id) {
                        Box(Modifier.offset((cell + Tokens.Gap) * item.x, (cell + Tokens.Gap) * item.y)) {
                            Keycap(
                                item, span(item.w, cell), span(item.h, cell), online && shown.id == page.id, link.live[item.id], link.status[item.id], burst,
                                cover = link.live[item.id]?.art?.let { art -> LaunchedEffect(art, link.state) { link.requestCover(art) }; link.image(art) },
                                icon = { side, color -> KeyIcons(item, link.status[item.id]?.state == "failed", side, color, link.live[item.id], icon) },
                                onPress = { it, hold ->
                                    view.performHapticFeedback(if (hold) HapticFeedbackConstants.LONG_PRESS else HapticFeedbackConstants.VIRTUAL_KEY)
                                    if (it.kind == Kind.Folder) {
                                        origin = TransformOrigin(
                                            (left + (cell + Tokens.Gap) * it.x + span(it.w, cell) / 2) / areaW,
                                            (top + (cell + Tokens.Gap) * it.y + span(it.h, cell) / 2) / areaH,
                                        )
                                        it.page?.let(::open)
                                    } else link.press(it.id, hold)
                                },
                                onLight = { burst = Burst(it, SystemClock.uptimeMillis()) },
                                onLevel = ::level,
                            )
                        }
                    }
                }
                if (shown.items.isEmpty())
                    BasicText("Esta página está vazia. Coloque teclas pelo editor no PC.", style = Body.copy(color = Tokens.InkSoft))
            }
        }
        if (profile.dials.isNotEmpty()) Box(Modifier.padding(start = 4.dp, end = 4.dp, bottom = Tokens.Pad).alpha(if (online) 1f else 0.4f)) {
            Strip(profile.dials, link.live, online, compact = screen.screenHeightDp < 480, icon, ::level) {
                view.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
                link.press(it.id, false)
            }
        }
    }
}

/** Os ícones de uma tecla de lado `side`. As proporções são as de Icons.svelte. */
@Composable
fun KeyIcons(item: Item, failed: Boolean, side: Dp, color: Color, live: Live?, icon: @Composable (String, Dp, Color) -> Unit) {
    val list = if (failed) listOf("triangle-alert") else item.iconsNow(live)
    val wide = item.w > item.h * 1.8f
    val rows = if (list.size > 3 && !wide) 2 else 1
    val share = if (list.size < 2) 0.4f else if (wide) 0.34f else if (list.size > 2) 0.21f else 0.31f
    if (list.isEmpty()) return
    // O ícone novo salta para o lugar, só na troca.
    val pop = remember { Animatable(1f) }
    var last by remember { mutableStateOf(list[0]) }
    LaunchedEffect(list[0]) {
        if (last == list[0]) return@LaunchedEffect
        last = list[0]
        pop.snapTo(0.5f)
        pop.animateTo(1f, Tokens.springMove())
    }
    Column(verticalArrangement = Arrangement.spacedBy(side * 0.05f), horizontalAlignment = Alignment.CenterHorizontally) {
        for (line in list.chunked((list.size + rows - 1) / rows)) Row(horizontalArrangement = Arrangement.spacedBy(side * 0.05f), verticalAlignment = Alignment.CenterVertically) {
            for (name in line) Box(if (name == list[0]) Modifier.graphicsLayer { scaleX = pop.value; scaleY = pop.value } else Modifier) {
                icon(name, side * share * if (!name.startsWith("img:")) 1f else if (list.size < 2) 1.35f else 1.12f, color)
            }
        }
    }
}

@Composable
private fun KeyIcon(link: Link, name: String, size: Dp, color: Color) {
    if (name.startsWith("img:")) {
        val hash = name.drop(4)
        LaunchedEffect(hash, link.state) { link.requestImage(hash) }
        val image = link.image(hash)
        if (image != null) Image(image, null, Modifier.size(size).clip(RoundedCornerShape(size * 0.18f))) else Box(Modifier.size(size))
        return
    }
    Icons.get(LocalContext.current, name)?.let { Glyph(it, size, color) }
}
