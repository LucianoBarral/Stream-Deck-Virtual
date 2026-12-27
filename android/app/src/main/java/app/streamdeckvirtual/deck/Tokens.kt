// Gerado por scripts/android-assets.mjs. Edite ui/tokens.json.
package app.streamdeckvirtual.deck

import androidx.compose.animation.core.spring
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

object Tokens {
    val Case = Color(0xFF161617)
    val CaseHigh = Color(0xFF222224)
    val Well = Color(0xFF060607)
    val Cap = Color(0xFF2A2A2D)
    val CapHigh = Color(0xFF38383C)
    val Line = Color(0xFF333337)
    val Ink = Color(0xFFF3F3F4)
    val InkSoft = Color(0xFFA2A2A9)
    val Signal = Color(0xFF3D7BFF)
    val Ok = Color(0xFF3AA878)
    val Fail = Color(0xFFFF5A52)
    val Gap = 12.dp
    val Pad = 18.dp
    val Radius = 20.dp
    fun <T> springPress() = spring<T>(dampingRatio = 0.55f, stiffness = 900f)
    fun <T> springMove() = spring<T>(dampingRatio = 0.78f, stiffness = 420f)
}
