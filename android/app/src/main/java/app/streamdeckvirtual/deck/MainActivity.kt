package app.streamdeckvirtual.deck

import android.os.Bundle
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.displayCutoutPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat

class MainActivity : ComponentActivity() {
    private lateinit var link: Link
    private lateinit var updater: Updater

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // Enquanto o app está na frente, a tela não apaga nem escurece.
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        link = Link(applicationContext)
        updater = Updater(applicationContext)
        setContent {
            val deck = link.state != Link.State.Unpaired && (link.profile != null || link.state == Link.State.Connecting && link.problem == null)
            LaunchedEffect(deck) { immersive(deck) }
            Box(Modifier.fillMaxSize().displayCutoutPadding()) { // O fundo já vem do tema e de cada tela.
                if (deck) DeckScreen(link) else PairScreen(link)
                updater.ready?.let { version -> UpdateButton(version, Modifier.align(Alignment.TopEnd)) { updater.install(ask = true) } }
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
        updater.start()
    }

    override fun onStop() {
        super.onStop()
        link.stop()
        if (!isChangingConfigurations) updater.stop()
    }
}

/** Fica no canto da barra do topo, sem cobrir teclas. */
@Composable
private fun UpdateButton(version: String, modifier: Modifier, onClick: () -> Unit) {
    BasicText(
        "Atualizar para $version",
        modifier.padding(top = 4.dp, end = Tokens.Pad).clip(RoundedCornerShape(10.dp)).background(Tokens.Signal)
            .clickable(role = Role.Button, onClick = onClick).padding(horizontal = 12.dp, vertical = 6.dp),
        style = Legend.copy(color = Color.White),
    )
}
