package app.streamdeckvirtual.deck

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ModelTest {
    // 192.168.1.101, porta 47811, impressão 00..09, código ff x5
    private val invite = "DECK1" + "YCUACZN2YMAACAQDAQCQMBYIBH77777774"

    @Test
    fun leOConviteComOuSemEspacos() {
        val expected = Invite("192.168.1.101", 47811, "00010203040506070809", "ffffffffff")
        assertEquals(expected, parseInvite(invite))
        assertEquals(expected, parseInvite(invite.lowercase().chunked(5).joinToString(" ")))
    }

    @Test
    fun recusaConviteQueNaoENosso() {
        for (bad in listOf("", "https://exemplo.com", invite.dropLast(1), invite.replace("DECK1", "DECK2"), invite.dropLast(1) + "1"))
            assertNull(bad, parseInvite(bad))
    }

    @Test
    fun leOPerfil() {
        val p = parseProfile(JSONObject("""{"id":"p","name":"P","home":"g","pages":[{"id":"g","name":"G","cols":2,"rows":1,"exit":true,"items":[
            {"id":"a","x":0,"y":0,"w":1,"h":1,"label":"A","icon":"play","icons":["img:ab","mic"],"color":"#ff8a4c","type":"button","hold":true},
            {"id":"b","x":1,"y":0,"w":1,"h":1,"label":"B","icon":"","color":"#000000","type":"folder","page":"g"},
            {"id":"c","x":0,"y":0,"w":1,"h":1,"label":"","icon":"","color":"#000000","type":"widget","show":"nowPlaying","minutes":5}]}],
            "dials":[{"id":"d","x":0,"y":0,"w":1,"h":1,"label":"V","icon":"","color":"#2a45f0","type":"knob"}]}"""))
        assertEquals(Kind.Knob, p.dials.single().kind)
        assertEquals(Show.NowPlaying, p.pages[0].items[2].show)
        val (a, b) = p.pages[0].items
        assertEquals(0xFFFF8A4C.toInt(), a.color)
        assertTrue(a.hold)
        assertEquals(listOf("play", "img:ab", "mic"), a.icons)
        val live = parseLive(JSONObject("""{"on":true,"icon":"pause","off":false,"run":false}"""), 0)
        assertEquals(listOf("pause", "img:ab", "mic"), a.iconsNow(live))
        assertEquals(a.icons, a.iconsNow(null))
        assertTrue(b.icons.isEmpty() && p.pages[0].exit)
        assertEquals("g", b.page)
        assertFalse(b.hold)
    }

    @Test
    fun leOEstadoEContaOTempo() {
        val s = parseLive(JSONObject("""{"left":5000,"run":true,"off":false,"on":false}"""), 1000)
        assertEquals(6000L, s.ends)
        assertNull(s.value)
        assertEquals("0:05", countdown(4001))
        assertEquals("0:00", countdown(0))
        assertEquals("1:01:01", countdown(3_661_000))
    }

    @Test
    fun oCronometroGuardaOComeco() {
        val s = parseLive(JSONObject("""{"left":5000,"run":true,"up":true}"""), 9000)
        assertEquals(4000L, s.ends)
        assertTrue(s.up)
    }

    @Test
    fun oTextoContrastaComACor() {
        for (dark in listOf(0xFF7A5BD6, 0xFF2A45F0, 0xFF17181B, 0xFF3AA878)) assertEquals(-1, ink(dark.toInt()))
        for (light in listOf(0xFFF4F4F5, 0xFFF5C542)) assertEquals(0xFF111214.toInt(), ink(light.toInt()))
    }

    @Test
    fun aLuzEnfraqueceComADistancia() {
        fun item(id: String, x: Int) = Item(id, x, 0, 1, 1, "", "", 0, Kind.Button, false, null)
        val a = item("a", 0)
        val near = spill(a, item("b", 1))!!
        val far = spill(a, item("c", 2))!!
        assertTrue(near.power > far.power && near.delay < far.delay && near.x < 0)
        assertNull(spill(a, item("d", 9)))
        assertNull(spill(a, a))
    }

    @Test
    fun atualizacaoSoAceitaVersaoNovaDoProjeto() {
        val base = "https://github.com/LucianoBarral/Stream-Deck-Virtual/releases/download/v9/a.apk"
        fun json(code: Int, url: String = base, sha: String = "AB".repeat(32)) = """{"versionCode":$code,"version":"9.0.0","url":"$url","sha256":"$sha"}"""
        assertEquals(Release(9, "9.0.0", base, "ab".repeat(32)), parseRelease(json(9), 5))
        assertEquals(null, parseRelease(json(5), 5))
        assertEquals(null, parseRelease(json(4), 5))
        assertEquals(true, runCatching { parseRelease(json(9, "https://exemplo.com/a.apk"), 5) }.isFailure)
        assertEquals(true, runCatching { parseRelease(json(9, sha = "12"), 5) }.isFailure)
    }
}
