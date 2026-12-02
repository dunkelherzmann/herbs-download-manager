package com.herbertcisneros.herbsdownloadmanager

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.concurrent.thread

/**
 * The in-app list's previews made by the core on the phone (`browser_message` "preview"): its temp files can be written
 * (the app's cache, TMPDIR), and two made at once each get their own picture.
 */
class PreviewTest : Base() {
    private fun preview(request: JSONObject): String {
        val answer = JSONObject(model.core.browserMessage(request.put("command", "preview").toString(), dl.path))
        assertTrue("$answer", answer.optBoolean("ok"))
        return answer.getJSONObject("preview").getString("mp4")
    }

    @Test fun previewsAreMadeOnThePhoneAndTwoAtOnceDontMix() {
        val stream = { JSONObject().put("urls", org.json.JSONArray().put("$L/clip/index.m3u8")) }
        // A page's own manifest (as a feed carries it), pointing at the reel on the test server.
        val mpd = java.net.URL("$L/reel/manifest.mpd").readText().lines().filter { "missing-low" !in it }.joinToString("\n")
            .replace("<BaseURL>", "<BaseURL>$L/reel/")
        val reel = { JSONObject().put("manifest", mpd) }
        val alone = preview(stream()) to preview(reel())
        assertTrue(alone.first != alone.second)
        repeat(3) {
            var a = ""
            var b = ""
            val t1 = thread { a = preview(stream()) }
            val t2 = thread { b = preview(reel()) }
            t1.join()
            t2.join()
            assertEquals("the stream's own picture", alone.first, a)
            assertEquals("the manifest's own picture", alone.second, b)
        }
    }
}
