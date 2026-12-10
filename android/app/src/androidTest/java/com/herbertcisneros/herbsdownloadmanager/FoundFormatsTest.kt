package com.herbertcisneros.herbsdownloadmanager

import com.herbertcisneros.herbsdownloadmanager.ui.wholeMp4
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

/** Which found videos are whole MP4 files, so their Format picker offers MP3 too (FoundSheet.kt). */
class FoundFormatsTest {
    private fun video(url: String, mime: String = "") = JSONObject().put("kind", "video").put("url", url).put("mime", mime)

    @Test fun aWholeMp4IsKnownByItsNameEvenWithASpaceInIt() {
        assertEquals(true, wholeMp4(video("https://example.com/films/my clip.mp4?x=1#t=2")))
        assertEquals(true, wholeMp4(video("https://example.com/films/my%20clip.M4V")))
        // A raw space made the name unreadable, and the type's default (MP4) offered other formats for a WebM (2026-12-04).
        assertEquals(false, wholeMp4(video("https://example.com/films/my clip.webm")))
        assertEquals(false, wholeMp4(video("https://example.com/films/my clip.mov")))
        // No name's ending: the type decides.
        assertEquals(true, wholeMp4(video("https://example.com/play?id=7", "video/mp4")))
        assertEquals(false, wholeMp4(video("https://example.com/play?id=7", "video/webm")))
        // A page's own copy, or not a video: as it is.
        assertEquals(false, wholeMp4(video("https://example.com/a.mp4").put("pageFile", true)))
        assertEquals(false, wholeMp4(video("blob:https://example.com/1234")))
        assertEquals(false, wholeMp4(JSONObject().put("kind", "audio").put("url", "https://example.com/a.mp4")))
    }
}
