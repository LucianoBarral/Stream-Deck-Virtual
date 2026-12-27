package app.streamdeckvirtual.deck

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.IntentCompat
import androidx.core.content.pm.PackageInfoCompat
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

private const val TAG = "Atualizacao"
private const val RELEASES = "https://github.com/LucianoBarral/Stream-Deck-Virtual/releases/"
private const val EVERY = 6 * 60 * 60 * 1000L
private const val RETRY = 15 * 60 * 1000L
private const val MAX_APK = 50 * 1024 * 1024

/** O que o `android.json` de cada versão publicada diz. */
data class Release(val code: Long, val name: String, val url: String, val sha256: String)

/** `null` se não é mais nova que `current`. Um endereço de fora do projeto é recusado. */
fun parseRelease(json: String, current: Long): Release? {
    val o = JSONObject(json)
    val r = Release(o.getLong("versionCode"), o.getString("version"), o.getString("url"), o.getString("sha256").lowercase())
    if (r.code <= current) return null
    require(r.url.startsWith(RELEASES) && ".." !in r.url) { "Endereço inesperado" }
    require(r.sha256.length == 64) { "Código de conferência inválido" }
    return r
}

/**
 * Baixa as versões novas do GitHub enquanto o app está na tela.
 * O Android só instala por cima se o APK tiver a mesma assinatura deste app.
 */
class Updater(private val context: Context) {
    private val main = Handler(Looper.getMainLooper())
    private val file = File(context.cacheDir, "atualizacao.apk")
    private val current = PackageInfoCompat.getLongVersionCode(context.packageManager.getPackageInfo(context.packageName, 0))
    private var next = 0L
    private var busy = false
    /** Com a pergunta do Android na tela, sair do app não pode começar outra instalação. */
    private var asking = false
    private val look = Runnable { check() }

    /** Versão baixada e conferida, pronta para instalar. */
    var ready by mutableStateOf<String?>(null)
        private set

    fun start() {
        asking = false
        main.postDelayed(look, maxOf(3_000, next - SystemClock.elapsedRealtime()))
    }

    /** Ao sair do app, instala sem perguntar, se o Android já permite. */
    fun stop() {
        main.removeCallbacks(look)
        if (Build.VERSION.SDK_INT >= 31 && ready != null && !asking && context.packageManager.canRequestPackageInstalls()) install(ask = false)
    }

    private fun check() {
        if (busy) return
        busy = true
        Thread {
            val found = runCatching { fetch() }.onFailure { Log.w(TAG, "Não foi possível procurar atualizações", it) }
            main.post {
                busy = false
                found.getOrNull()?.let { ready = it }
                val wait = if (found.isSuccess) EVERY else RETRY
                next = SystemClock.elapsedRealtime() + wait
                main.removeCallbacks(look)
                main.postDelayed(look, wait)
            }
        }.start()
    }

    private fun fetch(): String? {
        val text = open(RELEASES + "latest/download/android.json") { it.readBytes().decodeToString() }
        val release = parseRelease(text, current)
        if (release == null) {
            file.delete()
            return null
        }
        if (!file.exists() || digest(file) != release.sha256) {
            val part = File(context.cacheDir, "atualizacao.parte")
            open(release.url) { input ->
                part.outputStream().use { out ->
                    val buffer = ByteArray(64 * 1024)
                    var total = 0
                    while (true) {
                        val n = input.read(buffer)
                        if (n < 0) break
                        total += n
                        if (total > MAX_APK) throw IOException("Arquivo grande demais")
                        out.write(buffer, 0, n)
                    }
                }
            }
            if (digest(part) != release.sha256) {
                part.delete()
                throw IOException("O arquivo baixado não confere")
            }
            if (!part.renameTo(file)) throw IOException("Não foi possível guardar o arquivo")
        }
        return release.name
    }

    private fun <T> open(url: String, read: (java.io.InputStream) -> T): T {
        val http = URL(url).openConnection() as HttpURLConnection
        http.connectTimeout = 10_000
        http.readTimeout = 20_000
        try {
            if (http.responseCode != 200) throw IOException("O GitHub respondeu ${http.responseCode}")
            return http.inputStream.use(read)
        } finally {
            http.disconnect()
        }
    }

    private fun digest(f: File): String {
        val sha = MessageDigest.getInstance("SHA-256")
        f.inputStream().use { input ->
            val buffer = ByteArray(64 * 1024)
            while (true) {
                val n = input.read(buffer)
                if (n < 0) break
                sha.update(buffer, 0, n)
            }
        }
        return sha.digest().joinToString("") { "%02x".format(it) }
    }

    /** Com `ask`, o Android mostra a tela de confirmação, que no fim oferece reabrir o app. */
    fun install(ask: Boolean) {
        asking = ask
        runCatching {
            val installer = context.packageManager.packageInstaller
            // Sobras de uma instalação que não terminou.
            installer.mySessions.forEach { runCatching { installer.abandonSession(it.sessionId) } }
            val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
            params.setAppPackageName(context.packageName)
            if (Build.VERSION.SDK_INT >= 31) {
                params.setRequireUserAction(
                    if (ask) PackageInstaller.SessionParams.USER_ACTION_REQUIRED else PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED,
                )
            }
            val id = installer.createSession(params)
            installer.openSession(id).use { session ->
                session.openWrite("deck", 0, file.length()).use { out ->
                    file.inputStream().use { it.copyTo(out) }
                    session.fsync(out)
                }
                val answer = Intent(context, InstallReceiver::class.java).putExtra(InstallReceiver.ASK, ask)
                val mutable = if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0 // O Android preenche o resultado.
                session.commit(PendingIntent.getBroadcast(context, id, answer, PendingIntent.FLAG_UPDATE_CURRENT or mutable).intentSender)
            }
        }.onFailure { Log.w(TAG, "Não foi possível instalar", it) }
    }
}

/** Recebe a resposta do instalador do Android. */
class InstallReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            // Fora da tela, uma pergunta só atrapalharia: o botão continua no app.
            if (!intent.getBooleanExtra(ASK, false)) return
            IntentCompat.getParcelableExtra(intent, Intent.EXTRA_INTENT, Intent::class.java)
                ?.let { context.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
        } else if (status != PackageInstaller.STATUS_SUCCESS) {
            Log.w(TAG, "Instalação não concluída: ${intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}")
        }
    }

    companion object {
        const val ASK = "ask"
    }
}
