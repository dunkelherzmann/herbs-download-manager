package com.herbertcisneros.herbsdownloadmanager

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import com.herbertcisneros.herbsdownloadmanager.browser.Browser
import com.herbertcisneros.herbsdownloadmanager.browser.Gecko
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.json.JSONObject

/**
 * Debug builds only: what the open page is made of, written to the log as HDMPROBE lines, for finding why a site's
 * pictures or videos aren't found without touching the page. Read only. From the Mac (`fx`, `fy`: a point as parts of
 * the page's width and height, for what's under it):
 * `adb shell am broadcast -a com.herbertcisneros.herbsdownloadmanager.PROBE -p com.herbertcisneros.herbsdownloadmanager --ef fx 0.5 --ef fy 0.5`
 */
class ProbeReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val tab = Browser.shown?.tabId
        if (tab == null) {
            Log.w(TAG, "no page open")
            return
        }
        val done = goAsync()
        CoroutineScope(Dispatchers.Main).launch {
            val ask = JSONObject().put("type", "hdm-probe").put("tabId", tab)
                .put("fx", intent.getFloatExtra("fx", -1f).toDouble()).put("fy", intent.getFloatExtra("fy", -1f).toDouble())
            val answer = Gecko.ask(ask, 20)?.toString() ?: "no answer"
            answer.chunked(3000).forEachIndexed { i, part -> Log.i(TAG, "$i $part") }
            done.finish()
        }
    }

    private companion object { const val TAG = "HDMPROBE" }
}
