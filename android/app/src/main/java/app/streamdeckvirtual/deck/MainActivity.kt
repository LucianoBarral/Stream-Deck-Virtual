package app.streamdeckvirtual.deck

import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.displayCutoutPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

class MainActivity : ComponentActivity() {
    private lateinit var link: Link

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // Enquanto o app está na frente, a tela não apaga nem escurece.
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        link = Link(applicationContext)
        setContent {
            val deck = link.state != Link.State.Unpaired && (link.profile != null || link.state == Link.State.Connecting && link.problem == null)
            LaunchedEffect(deck) { immersive(deck) }
            Box(Modifier.fillMaxSize().displayCutoutPadding()) { // O fundo já vem do tema e de cada tela.
                if (deck) DeckScreen(link) else PairScreen(link)
            }
        }
    }

    /** Com o deck aberto, as barras do sistema somem. */
    private fun immersive(on: Boolean) {
        val bars = WindowCompat.getInsetsController(window, window.decorView)
        bars.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        if (on) bars.hide(WindowInsetsCompat.Type.systemBars()) else bars.show(WindowInsetsCompat.Type.systemBars())
    }

    override fun onStart() {
        super.onStart()
        link.start()
    }

    override fun onStop() {
        super.onStop()
        link.stop()
    }
}
