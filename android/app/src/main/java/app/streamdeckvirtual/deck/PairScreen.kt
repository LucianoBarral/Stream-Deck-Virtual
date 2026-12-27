package app.streamdeckvirtual.deck

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning

@Composable
private fun Action(text: String, main: Boolean, onClick: () -> Unit) {
    Box(
        Modifier.fillMaxWidth().heightIn(min = 52.dp).clip(RoundedCornerShape(12.dp)).background(if (main) Tokens.Signal else Tokens.Cap)
            .clickable(role = Role.Button, onClick = onClick),
        Alignment.Center,
    ) { BasicText(text, style = Legend.copy(fontSize = 17.sp, color = if (main) Color(0xFF23130A) else Tokens.Ink)) }
}

@Composable
fun PairScreen(link: Link) {
    val context = LocalContext.current
    var typing by rememberSaveable { mutableStateOf(false) }
    var text by rememberSaveable { mutableStateOf("") }

    fun scan() {
        val options = GmsBarcodeScannerOptions.Builder().setBarcodeFormats(Barcode.FORMAT_QR_CODE).build()
        GmsBarcodeScanning.getClient(context, options).startScan()
            .addOnSuccessListener { link.pair(it.rawValue.orEmpty()) }
            .addOnFailureListener {
                link.problem = "Não foi possível abrir o leitor de QR code. Digite o código."
                typing = true
            }
    }

    Box(Modifier.fillMaxSize().background(Tokens.Case).imePadding(), Alignment.Center) {
        Column(
            Modifier.widthIn(max = 420.dp).verticalScroll(rememberScrollState()).padding(24.dp),
            Arrangement.spacedBy(16.dp),
        ) {
            BasicText("Conecte ao seu PC", style = Legend.copy(fontSize = 30.sp, lineHeight = 32.sp))
            BasicText("No PC, abra o editor e escolha Conectar aparelho. Os dois precisam estar na mesma rede.", style = Body.copy(color = Tokens.InkSoft))
            link.problem?.let { BasicText(it, style = Body.copy(color = Tokens.Fail)) }
            if (link.state == Link.State.Connecting) {
                BasicText("Conectando…", style = Body)
                return@Column
            }
            Action("Ler QR code", true, ::scan)
            if (typing) {
                BasicTextField(
                    text,
                    { // Enter de um teclado físico chega como quebra de linha: vale como Conectar.
                        text = it.replace("\n", "").take(80)
                        if ('\n' in it) link.pair(text)
                    },
                    Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(Tokens.Well)
                        .border(1.dp, Tokens.Line, RoundedCornerShape(12.dp)).padding(14.dp).semantics { contentDescription = "Código do PC" },
                    textStyle = Body, cursorBrush = SolidColor(Tokens.Signal),
                    keyboardOptions = KeyboardOptions(KeyboardCapitalization.Characters, autoCorrectEnabled = false, imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { link.pair(text) }),
                )
                Action("Conectar", false) { link.pair(text) }
            } else Action("Digitar o código", false) { typing = true }
        }
    }
}
