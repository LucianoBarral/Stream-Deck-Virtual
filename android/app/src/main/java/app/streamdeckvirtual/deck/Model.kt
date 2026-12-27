package app.streamdeckvirtual.deck

import android.os.SystemClock
import androidx.compose.runtime.Immutable
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.pow

enum class Kind { Button, Folder, Slider, Knob, Widget }
enum class Show { Clock, Analog, Timer, Stopwatch, Counter, NowPlaying, Cpu, Gpu, Ram, Net, Disk, Battery }

@Immutable
data class Item(
    val id: String, val x: Int, val y: Int, val w: Int, val h: Int,
    val label: String, val icon: String, val color: Int, val kind: Kind,
    /** Tem ação ao segurar, então o toque curto só vale ao soltar. */
    val hold: Boolean, val page: String?, val show: Show? = null, val minutes: Int = 0,
    /** Todos os ícones da tecla, começando pelo principal. */
    val icons: List<String> = listOf(icon).filter { it.isNotEmpty() },
)

/** Os ícones a desenhar agora. */
fun Item.iconsNow(live: Live?): List<String> = live?.icon?.let { listOf(it) + if (icon.isEmpty()) icons else icons.drop(1) } ?: icons

@Immutable
data class Page(
    val id: String, val name: String, val cols: Int, val rows: Int, val items: List<Item>,
    /** Tem tecla que leva de volta. Sem ela, a seta aparece no topo. */
    val exit: Boolean = false,
)

@Immutable
data class Profile(val id: String, val name: String, val home: String, val pages: List<Page>, val dials: List<Item> = emptyList())

/** O que muda em uma tecla, já calculado pelo PC. `ends` é o fim do timer, ou o começo do cronômetro, no relógio deste aparelho. */
@Immutable
data class Live(
    val value: Float?, val on: Boolean?, val text: String?, val sub: String?, val art: String?,
    val off: Boolean, val run: Boolean, val left: Long, val ends: Long,
    /** Conta para cima: `left` é o tempo que já passou. */
    val up: Boolean = false,
    /** Ícone deste momento, no lugar do principal. */
    val icon: String? = null,
) {
    fun leftNow() = if (run) maxOf(0, (ends - SystemClock.elapsedRealtime()) * if (up) -1 else 1) else left
}

private fun JSONObject.text(key: String) = if (has(key)) getString(key) else null

fun parseLive(o: JSONObject, now: Long): Live {
    val left = o.optLong("left")
    val up = o.optBoolean("up")
    return Live(
        if (o.has("value")) o.getDouble("value").toFloat() else null, if (o.has("on")) o.getBoolean("on") else null,
        o.text("text"), o.text("sub"), o.text("art"), o.optBoolean("off"), o.optBoolean("run"), left, if (up) now - left else now + left, up, o.text("icon"),
    )
}

/** Arredonda para cima, para mostrar 0:00 só quando acabou. */
fun countdown(ms: Long): String {
    val s = (ms + 999) / 1000
    return if (s >= 3600) "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60) else "%d:%02d".format(s / 60, s % 60)
}

private fun <T> JSONArray.map(f: (JSONObject) -> T) = List(length()) { f(getJSONObject(it)) }

fun parseProfile(o: JSONObject) = Profile(
    o.getString("id"), o.getString("name"), o.getString("home"),
    o.getJSONArray("pages").map { p ->
        Page(p.getString("id"), p.getString("name"), p.getInt("cols"), p.getInt("rows"), p.getJSONArray("items").map(::parseItem), p.optBoolean("exit"))
    },
    o.optJSONArray("dials")?.map(::parseItem).orEmpty(), // A versão 1.0 do PC não manda a faixa.
)

private fun parseItem(o: JSONObject) = Item(
    o.getString("id"), o.getInt("x"), o.getInt("y"), o.getInt("w"), o.getInt("h"),
    o.getString("label"), o.getString("icon"), o.getString("color").drop(1).toInt(16) or (0xFF shl 24),
    when (o.getString("type")) {
        "folder" -> Kind.Folder
        "slider" -> Kind.Slider
        "knob" -> Kind.Knob
        "widget" -> Kind.Widget
        else -> Kind.Button
    },
    o.optBoolean("hold"), o.text("page"),
    Show.entries.firstOrNull { it.name.equals(o.optString("show"), ignoreCase = true) }, o.optInt("minutes"),
    (listOf(o.getString("icon")) + (o.optJSONArray("icons")?.let { a -> List(a.length(), a::getString) }.orEmpty())).filter { it.isNotEmpty() },
)

/** Preto ou branco, o que se lê melhor sobre a cor. Mesma conta de `ink` em ui/src/lib/grid.js. */
fun ink(color: Int): Int {
    fun light(shift: Int) = ((color shr shift and 0xFF) / 255.0).pow(2.2)
    return if (0.2126 * light(16) + 0.7152 * light(8) + 0.0722 * light(0) > 0.42) 0xFF111214.toInt() else -1
}

fun hex(b: ByteArray) = b.joinToString("") { "%02x".format(it) }

/** Conteúdo do QR code: onde está o PC, como reconhecê-lo e o código de uso único. */
data class Invite(val host: String, val port: Int, val fingerprint: String, val code: String)

fun parseInvite(text: String): Invite? {
    val body = text.uppercase().filter { it.isLetterOrDigit() }.removePrefix("DECK1").takeIf { it.length == 34 } ?: return null
    if (!text.trim().uppercase().startsWith("DECK1")) return null
    val out = ArrayList<Byte>()
    var acc = 0
    var bits = 0
    for (c in body) {
        val v = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567".indexOf(c)
        if (v < 0) return null
        acc = ((acc shl 5) or v) and 0xFFFF
        bits += 5
        if (bits >= 8) {
            bits -= 8
            out += (acc shr bits).toByte()
        }
    }
    val b = out.toByteArray()
    return Invite(
        host = (0..3).joinToString(".") { (b[it].toInt() and 0xFF).toString() },
        port = ((b[4].toInt() and 0xFF) shl 8) or (b[5].toInt() and 0xFF),
        fingerprint = hex(b.copyOfRange(6, 16)),
        code = hex(b.copyOfRange(16, 21)),
    )
}

/** Luz que chega em uma tecla vizinha: força, atraso em ms e de onde ela vem, em fração da tecla. */
@Immutable
data class Spill(val power: Float, val delay: Int, val x: Float, val y: Float)

/** Mesma conta de `spill` em ui/src/lib/grid.js. */
fun spill(source: Item, to: Item): Spill? {
    if (source.id == to.id) return null
    val dx = (source.x + source.w / 2f) - (to.x + to.w / 2f)
    val dy = (source.y + source.h / 2f) - (to.y + to.h / 2f)
    val dist = hypot(dx, dy)
    val power = 1 - (dist - 0.6f) / 2.2f
    if (power <= 0) return null
    return Spill(min(1f, power), (dist * 26).toInt(), 0.5f + dx / to.w, 0.5f + dy / to.h)
}
