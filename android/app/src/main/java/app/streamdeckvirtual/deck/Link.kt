package app.streamdeckvirtual.deck

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.BitmapFactory
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Base64
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONObject
import java.io.File
import java.net.Inet4Address
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLContext
import javax.net.ssl.X509TrustManager

private fun sha256(b: ByteArray) = hex(MessageDigest.getInstance("SHA-256").digest(b))

/**
 * Aceita só o certificado cuja impressão digital começa com `expected`.
 * No convite são 10 bytes; depois de pareado, o SHA-256 inteiro.
 */
@SuppressLint("CustomX509TrustManager")
private class Pin(private val expected: String) : X509TrustManager {
    @Volatile var seen: String? = null

    override fun checkServerTrusted(chain: Array<X509Certificate>, authType: String) {
        val hash = sha256(chain[0].encoded)
        if (expected.length < 20 || !hash.startsWith(expected)) throw CertificateException("Este não é o PC pareado")
        seen = hash
    }

    override fun checkClientTrusted(chain: Array<X509Certificate>, authType: String) = throw CertificateException()
    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}

sealed interface Nav {
    data class To(val page: String) : Nav
    data object Back : Nav
}

/** `state` é started, done, cancelled ou failed. */
data class Status(val state: String, val error: String?)

/** Conexão com o PC. Todo o estado muda na thread principal. */
class Link(private val context: Context) {
    enum class State { Unpaired, Connecting, Online }

    private val vault = Vault(context)
    private val main = Handler(Looper.getMainLooper())
    private val http = OkHttpClient.Builder()
        .connectTimeout(3, TimeUnit.SECONDS)
        .readTimeout(5, TimeUnit.SECONDS)
        .pingInterval(10, TimeUnit.SECONDS)
        .build()

    private var paired = vault.load()
    private var socket: WebSocket? = null
    private var attempt = 0
    private var failures = 0
    private var active = false

    var state by mutableStateOf(if (paired == null) State.Unpaired else State.Connecting)
        private set
    var profile by mutableStateOf<Profile?>(null)
        private set
    /** Muda a cada configuração recebida, mesmo que ela pareça igual aqui. */
    var revision by mutableIntStateOf(0)
        private set
    val live = mutableStateMapOf<String, Live>()
    var problem by mutableStateOf<String?>(null)
    val status = mutableStateMapOf<String, Status>()
    var onNav: ((Nav) -> Unit)? = null

    /** Com o deck na tela, o Wi-Fi não cochila entre um toque e outro. */
    private val fastWifi = context.getSystemService(WifiManager::class.java).createWifiLock(
        if (Build.VERSION.SDK_INT >= 29) WifiManager.WIFI_MODE_FULL_LOW_LATENCY else @Suppress("DEPRECATION") WifiManager.WIFI_MODE_FULL_HIGH_PERF,
        "deck",
    ).apply { setReferenceCounted(false) }

    fun start() {
        active = true
        fastWifi.acquire()
        paired?.let { connect(it) }
    }

    /** Fora da tela não sobra conexão, busca nem temporizador. */
    fun stop() {
        active = false
        fastWifi.release()
        drop()
        discovery(false)
        if (paired != null) state = State.Connecting
    }

    private fun drop() {
        attempt++
        main.removeCallbacksAndMessages(null)
        socket?.cancel()
        socket = null
        status.clear()
    }

    fun pair(text: String) {
        val invite = parseInvite(text)
        if (invite == null) {
            problem = "Este código não é do Stream Deck Virtual. Leia o que aparece no editor do PC."
            return
        }
        problem = null
        state = State.Connecting
        val name = Build.MODEL.take(40)
        open(invite.host, invite.port, invite.fingerprint, JSONObject().put("t", "pair").put("code", invite.code).put("name", name), invite)
    }

    private fun connect(p: Paired) {
        open(p.host, p.port, p.fingerprint, JSONObject().put("t", "auth").put("id", p.id).put("key", p.key), null)
    }

    private fun open(host: String, port: Int, fingerprint: String, hello: JSONObject, invite: Invite?) {
        drop()
        val mine = attempt
        val pin = Pin(fingerprint)
        val tls = SSLContext.getInstance("TLS").apply { init(null, arrayOf(pin), SecureRandom()) }
        // O nome não importa: a identidade do PC é o próprio certificado, conferido em `Pin`.
        val client = http.newBuilder().sslSocketFactory(tls.socketFactory, pin).hostnameVerifier { _, _ -> true }.build()

        fun onMain(f: () -> Unit) = main.post { if (mine == attempt) f() }
        socket = client.newWebSocket(Request.Builder().url("https://$host:$port/").build(), object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                webSocket.send(hello.toString())
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                val m = runCatching { JSONObject(text) }.getOrNull() ?: return
                onMain { receive(m, host, port, pin) }
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) = lost()
            override fun onClosing(webSocket: WebSocket, code: Int, reason: String) = lost()

            private fun lost() {
                onMain { if (invite != null && paired == null) pairingFailed() else retry() }
            }
        })
    }

    private fun pairingFailed() {
        drop()
        state = State.Unpaired
        if (problem == null)
            problem = "Não encontrei o PC. Confira se os dois estão na mesma rede e se o Windows permitiu o app no firewall."
    }

    private fun retry() {
        drop()
        if (!active) return
        state = State.Connecting
        discovery(true)
        val wait = minOf(3_000L, 500L shl minOf(failures++, 3)) // Só tenta com o app na tela, então pode insistir.
        main.postDelayed({ paired?.let { connect(it) } }, wait)
    }

    private fun receive(m: JSONObject, host: String, port: Int, pin: Pin) {
        when (m.getString("t")) {
            "paired" -> {
                val p = Paired(host, port, pin.seen ?: return, m.getString("id"), m.getString("key"))
                vault.save(p)
                paired = p
            }
            "denied" -> {
                val was = paired != null
                forget()
                problem = if (was) "O PC removeu este aparelho. Conecte de novo para usar o deck."
                else "O código venceu ou já foi usado. Gere outro no PC."
            }
            "config" -> {
                profile = m.optJSONObject("profile")?.let(::parseProfile)
                state = State.Online
                revision++
                failures = 0
                discovery(false)
            }
            "state" -> onLive(m)
            "action" -> onAction(m.getString("item"), m.getString("state"), m.optString("error"))
            "nav" -> onNav?.invoke(if (m.getString("to") == "page") Nav.To(m.getString("page")) else Nav.Back)
            "image" -> saveImage(m.getString("hash"), m.getString("data"))
        }
    }

    fun forget() {
        drop()
        discovery(false)
        vault.clear()
        paired = null
        profile = null
        state = State.Unpaired
    }

    // ---- estado das teclas ----

    private var watched = emptyList<String>()

    /** Diz ao PC qual página está na tela. Ele responde com o estado das teclas dela. */
    fun watch(page: Page) {
        watched = page.items.map { it.id }
        socket?.send(JSONObject().put("t", "page").put("id", page.id).toString())
    }

    private fun onLive(m: JSONObject) {
        val items = m.getJSONObject("items")
        // As teclas da página anterior ficam como estavam, porque ela ainda pode estar saindo da tela.
        if (m.optBoolean("full")) for (id in watched) if (!items.has(id)) live.remove(id)
        val now = SystemClock.elapsedRealtime()
        for (id in items.keys()) live[id] = parseLive(items.getJSONObject(id), now)
    }

    // ---- toques ----

    private val pressedAt = HashMap<String, Long>()

    fun press(id: String, hold: Boolean) {
        pressedAt[id] = SystemClock.elapsedRealtimeNanos()
        socket?.send(JSONObject().put("t", "press").put("id", id).put("hold", hold).toString())
    }

    fun setLevel(id: String, value: Float) {
        socket?.send(JSONObject().put("t", "level").put("id", id).put("value", value.toDouble()).toString())
    }

    private fun onAction(id: String, s: String, error: String) {
        // Ida e volta completa: o PC avisa quando a ação começa.
        if (s == "started") pressedAt.remove(id)?.let { Log.i("Deck", "rtt_us=${(SystemClock.elapsedRealtimeNanos() - it) / 1000}") }
        val now = Status(s, error.ifEmpty { null })
        status[id] = now
        if (s != "started") main.postDelayed({ if (status[id] === now) status.remove(id) }, if (s == "failed") 5000 else 220)
    }

    // ---- imagens ----

    private val images = mutableStateMapOf<String, ImageBitmap>()
    private val asked = HashSet<String>()
    private val folder = File(context.cacheDir, "images")

    /** Vem da memória, do disco ou do PC, nessa ordem. Enquanto não chega, devolve nulo. */
    fun image(hash: String): ImageBitmap? = images[hash]

    fun requestImage(hash: String) {
        if (hash in images) return
        val file = File(folder, hash)
        if (hash.length == 64 && hash.all { it.isLetterOrDigit() } && file.exists()) {
            BitmapFactory.decodeFile(file.path)?.let { images[hash] = it.asImageBitmap(); return }
        }
        if (asked.add("$attempt $hash")) socket?.send(JSONObject().put("t", "image").put("hash", hash).toString())
    }

    private var cover: String? = null

    /** Capas mudam a cada música: só a atual fica na memória, e nenhuma vai para o disco. */
    fun requestCover(hash: String) {
        cover?.takeIf { it != hash }?.let { old ->
            images.remove(old)
            asked.removeAll { it.endsWith(old) }
        }
        cover = hash
        requestImage(hash)
    }

    private fun saveImage(hash: String, data: String) {
        val bytes = Base64.decode(data, Base64.DEFAULT)
        if (sha256(bytes) != hash) return
        val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, size)
        val smaller = BitmapFactory.Options().apply { inSampleSize = maxOf(1, Integer.highestOneBit(maxOf(1, size.outWidth / 300))) }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, smaller)?.let { images[hash] = it.asImageBitmap() }
        if (hash != cover) runCatching { folder.mkdirs(); File(folder, hash).writeBytes(bytes) }
    }

    // ---- reencontrar o PC quando o IP muda ----

    private val nsd by lazy { context.getSystemService(NsdManager::class.java) }
    private var browser: NsdManager.DiscoveryListener? = null

    private fun discovery(on: Boolean) {
        if (!on) {
            browser?.let { runCatching { nsd.stopServiceDiscovery(it) } }
            browser = null
            return
        }
        if (browser != null) return
        val listener = object : NsdManager.DiscoveryListener {
            override fun onServiceFound(info: NsdServiceInfo) = resolve(info)
            override fun onServiceLost(info: NsdServiceInfo) {}
            override fun onDiscoveryStarted(type: String) {}
            override fun onDiscoveryStopped(type: String) {}
            override fun onStartDiscoveryFailed(type: String, code: Int) {
                main.post { browser = null }
            }
            override fun onStopDiscoveryFailed(type: String, code: Int) {}
        }
        browser = listener
        runCatching { nsd.discoverServices("_deckv._tcp", NsdManager.PROTOCOL_DNS_SD, listener) }.onFailure { browser = null }
    }

    @Suppress("DEPRECATION")
    private fun resolve(info: NsdServiceInfo) {
        // O nome do serviço é o início da impressão digital: serviços de outros PCs são ignorados.
        val known = paired ?: return
        if (!known.fingerprint.startsWith(info.serviceName) || info.serviceName.length != 20) return
        nsd.resolveService(info, object : NsdManager.ResolveListener {
            override fun onResolveFailed(info: NsdServiceInfo, code: Int) {}
            override fun onServiceResolved(info: NsdServiceInfo) {
                val host = (info.host as? Inet4Address)?.hostAddress ?: return
                main.post {
                    val p = paired
                    if (p == null || !active || state == State.Online || (p.host == host && p.port == info.port)) return@post
                    val moved = p.copy(host = host, port = info.port)
                    paired = moved
                    vault.save(moved)
                    connect(moved)
                }
            }
        })
    }
}
