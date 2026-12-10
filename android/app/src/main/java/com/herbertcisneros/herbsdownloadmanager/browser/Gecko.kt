package com.herbertcisneros.herbsdownloadmanager.browser

import android.content.Context
import android.util.Log
import com.herbertcisneros.herbsdownloadmanager.AppModel
import com.herbertcisneros.herbsdownloadmanager.SiteCookies
import com.herbertcisneros.herbsdownloadmanager.t
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONObject
import org.json.JSONTokener
import org.mozilla.geckoview.GeckoResult
import org.mozilla.geckoview.GeckoRuntime
import org.mozilla.geckoview.GeckoRuntimeSettings
import org.mozilla.geckoview.WebExtension
import org.mozilla.geckoview.WebExtensionController
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

/**
 * The in-app browser's engine (layout.md, In-app browser; approved 2026-12-02): one GeckoRuntime for the app, with
 * uBlock Origin (its Mozilla-signed .xpi) and the desktop browser extension (extension/, unchanged) linked to the app
 * by android.js. The extension's `hdm` requests are answered by the core here (`browser_message`), and the app asks
 * the extension what the desktop list asks (`ask`).
 */
object Gecko {
    const val TAG = "HDMBROWSE"
    private const val HDM_ID = "hdm@herbsdownloadmanager.org"
    const val UBO_ID = "uBlock0@raymondhill.net"
    private const val HOST = "org.herbsdownloadmanager.hdm"

    /**
     * Find in Page's marks (layout.md [67], find-reader.svg): every match pale yellow, the current one orange, each the
     * mockup's colour at 55% over the page, with the page's text colour on it; light pages and dark ones. Gecko marks
     * the other matches in its "highlight" colour and the current one in its "attention" colour (its own were magenta
     * and green, the current one no stronger than the rest).
     */
    private val FIND_MARKS = listOf(
        "ui.textHighlightBackground" to "#f8e7ae", "ui.textHighlightForeground" to "#1f1f1f",
        "ui.textSelectAttentionBackground" to "#eeb673", "ui.textSelectAttentionForeground" to "#1f1f1f",
        "ui.textHighlightBackground.dark" to "#615529", "ui.textHighlightForeground.dark" to "#eeeeee",
        "ui.textSelectAttentionBackground.dark" to "#a16a26", "ui.textSelectAttentionForeground.dark" to "#eeeeee",
    )

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private var started = false
    lateinit var runtime: GeckoRuntime
        private set
    private lateinit var appContext: Context

    /** The extension and uBlock Origin once installed (each a new object after it's enabled or disabled again). */
    val hdm = MutableStateFlow<WebExtension?>(null)
    val ubo = MutableStateFlow<WebExtension?>(null)
    /** True once both add-ons run and the extension's background answers the app. */
    val ready = MutableStateFlow(false)
    /** Why the browser can't run, if it can't. */
    val problem = MutableStateFlow<String?>(null)

    private var uiPort: WebExtension.Port? = null
    private val portOpen = CompletableDeferred<Unit>()
    private val waiting = ConcurrentHashMap<Int, CompletableDeferred<Any?>>()
    private val nextId = AtomicInteger()

    /** Starts the engine and installs the add-ons (once per process); call on the main thread. */
    fun start(ctx: Context) {
        if (started) return
        started = true
        appContext = ctx.applicationContext
        val settings = GeckoRuntimeSettings.Builder()
            .consoleOutput(true)
            .aboutConfigEnabled(false)
        // The app's own Gecko preferences (FIND_MARKS), and in debug builds those the instrumented tests write before the
        // first Browse (BrowseTest). GeckoView reads them from a config file it is given, in release builds too.
        val prefs = StringBuilder("prefs:\n")
        for ((name, colour) in FIND_MARKS) prefs.append("  $name: \"$colour\"\n")
        // Gecko's login code watches sign-ins only with this on: without it a page's sign-in never reached Android's
        // autofill as a commit, so the phone's password manager (Bitwarden, Google's…) never offered to save it
        // (bugs.d/P1-android-password-managers.md). Nothing is kept by the app: it has no login store
        // (autocompleteStorageDelegate) and answers no login prompt (PageFeatures' PromptDelegate leaves onLoginSave out).
        prefs.append("  signon.rememberSignons: true\n")
        // The test file's prefs join the app's; its other sections (env:, args:) are kept as they are.
        val rest = StringBuilder()
        val testConfig = java.io.File(appContext.filesDir, "geckoview-config.yaml")
        if (com.herbertcisneros.herbsdownloadmanager.BuildConfig.DEBUG && testConfig.exists()) {
            var section = ""
            for (line in testConfig.readLines()) {
                if (line.isNotBlank() && !line.startsWith(" ")) section = line.trim()
                when {
                    section == "prefs:" -> if (line.startsWith(" ")) prefs.append(line).append('\n')
                    section.isNotEmpty() -> rest.append(line).append('\n')
                }
            }
        }
        val config = java.io.File(appContext.filesDir, "gecko-prefs.yaml")
        // A file that can't be written (a full disk) only loses the colours: Gecko still starts.
        if (runCatching { config.writeText(prefs.toString() + rest) }.isSuccess) settings.configFilePath(config.path)
        // Text size (Settings ▸ Browser [88]): the app's own, not the phone's font scale on top of it.
        settings.automaticFontSizeAdjustment(false).fontSizeFactor(BrowserSettings.textSize(appContext) / 100f)
        runtime = GeckoRuntime.create(appContext, settings.build())
        // Passwords on pages: no store of the app's own (no autocompleteStorageDelegate). GeckoView hands sign-in fields to
        // Android's autofill service, so the phone's password manager (Google, Bitwarden, Edge…) fills and saves them.
        val controller = runtime.webExtensionController
        controller.promptDelegate = object : WebExtensionController.PromptDelegate {
            override fun onInstallPromptRequest(ext: WebExtension, permissions: Array<String>, origins: Array<String>, data: Array<String>) =
                GeckoResult.fromValue(WebExtension.PermissionPromptResponse(true, false, false))
            override fun onUpdatePrompt(ext: WebExtension, p: Array<String>, o: Array<String>, d: Array<String>) =
                GeckoResult.allow()
            override fun onOptionalPrompt(ext: WebExtension, p: Array<String>, o: Array<String>, d: Array<String>) =
                GeckoResult.allow()
        }
        controller.ensureBuiltIn("resource://android/assets/hdm/", HDM_ID).accept({ installed ->
            installed ?: return@accept
            allowIncognito(installed).accept({ ext ->
                ext ?: return@accept
                Log.i(TAG, "extension ready: ${ext.metaData.version}, in incognito ${ext.metaData.allowedInPrivateBrowsing}")
                ext.setMessageDelegate(hdmMessages, HOST)
                ext.setMessageDelegate(uiMessages, "hdm_ui")
                hdm.value = ext
                installUbo(controller)
            }, { e -> fail(t("gecko.extensionIncognito"), e) })
        }, { e -> fail(t("gecko.extension"), e) })
    }

    private fun fail(what: String, e: Throwable?) {
        Log.e(TAG, what, e)
        problem.value = t("gecko.failed", "what" to what, "reason" to (e?.message ?: t("gecko.noReason")))
    }

    /**
     * uBlock Origin from the app's assets: installed once, and again when the app brings a newer version. Just
     * installed, it is given eight seconds to load its lists (as in the spike) before Browse loads a page, or the first
     * page would go unfiltered; at later starts it holds pages back itself until it's ready.
     */
    private fun installUbo(controller: WebExtensionController) {
        controller.list().accept({ all ->
            val have = all?.firstOrNull { it.id == UBO_ID }
            if (have != null && have.metaData.version == UBO_VERSION) {
                allowIncognito(have).accept({ ext ->
                    ubo.value = ext
                    Log.i(TAG, "uBlock Origin ${ext?.metaData?.version}, enabled ${ext?.metaData?.enabled}, in incognito ${ext?.metaData?.allowedInPrivateBrowsing}")
                }, { e -> fail(t("gecko.uboIncognito"), e) })
                return@accept
            }
            controller.install("resource://android/assets/ubo.xpi").then({ ext -> ext?.let { allowIncognito(it) } ?: GeckoResult.fromValue(null) }).accept({ ext ->
                Log.i(TAG, "uBlock Origin installed: ${ext?.metaData?.version}")
                scope.launch {
                    delay(8_000)
                    ubo.value = ext
                }
            }, { e -> fail(t("gecko.uboInstall"), e) })
        }, { e -> fail(t("gecko.addons"), e) })
    }

    /**
     * Lets an add-on run in incognito pages too (GeckoView keeps an add-on out of private sessions until allowed): the
     * extension keeps finding media there and uBlock Origin keeps blocking (layout.md [52]). Kept across launches.
     */
    private fun allowIncognito(ext: WebExtension): GeckoResult<WebExtension> =
        if (ext.metaData.allowedInPrivateBrowsing) GeckoResult.fromValue(ext)
        else runtime.webExtensionController.setAllowedInPrivateBrowsing(ext, true)

    /** Text size [88], at once for every page. */
    fun applyTextSize(percent: Int) {
        if (started) runtime.settings.fontSizeFactor = percent / 100f
    }

    /** Leave Incognito, once its page has closed: deletes every cookie left in the private store (through android.js). */
    fun forgetIncognito() {
        scope.launch { ask(JSONObject().put("type", "hdm-forget-private"), 10) }
    }

    /** Turns uBlock Origin on or off (a site whose ads are let through: the app has one page at a time). */
    fun setAdBlocker(on: Boolean): GeckoResult<WebExtension> {
        val ext = ubo.value ?: return GeckoResult.fromValue(null)
        if (ext.metaData.enabled == on) return GeckoResult.fromValue(ext)
        val controller = runtime.webExtensionController
        val changed = if (on) controller.enable(ext, WebExtensionController.EnableSource.USER)
        else controller.disable(ext, WebExtensionController.EnableSource.USER)
        return changed.map { e -> e?.also { ubo.value = it } }
    }

    /** The extension's requests for the app, as `hdm` gets them on the desktop: add, scan, feed, preview. */
    private val hdmMessages = object : WebExtension.MessageDelegate {
        override fun onMessage(app: String, message: Any, sender: WebExtension.MessageSender): GeckoResult<Any> {
            val result = GeckoResult<Any>()
            scope.launch {
                // android.js sends the request as JSON text, and takes the answer so (GeckoView's messages can't hold
                // arrays of arrays).
                val answer = withContext(Dispatchers.IO) {
                    // A list let go meanwhile (a test's new list), or the core's own error, answers as a refusal rather
                    // than ending the app (an uncaught core error closed it as the Found sheet opened, bugs.md 2026-12-02).
                    try {
                        val model = AppModel.get(appContext)
                        val request = (message as? JSONObject)?.optString("json") ?: message.toString()
                        val text = model.core.browserMessage(request, model.saveFolder())
                        if (sender.session?.settings?.usePrivateMode != true) keepCookies(model, request)
                        if (text.startsWith("{\"ok\":false")) Log.w(TAG, "the extension's request was refused: ${text.take(300)}")
                        model.refresh()
                        added(model, request, text)
                        text
                    } catch (e: IllegalStateException) {
                        JSONObject().put("ok", false).put("error", t("gecko.listClosed")).toString()
                    } catch (e: Exception) {
                        Log.e(TAG, "the extension's request failed in the core", e)
                        JSONObject().put("ok", false).put("error", t("gecko.cantDo", "reason" to (e.message ?: e.javaClass.simpleName))).toString()
                    }
                }
                result.complete(answer)
            }
            return result
        }
    }

    /** A normal page's add, scan or feed brings its cookies for downloads: kept between sessions ([SiteCookies]). */
    private fun keepCookies(model: AppModel, request: String) = runCatching {
        val r = JSONObject(request)
        if (r.optString("command") !in setOf("add", "scan", "feed")) return@runCatching
        val urls = r.optJSONArray("urls") ?: return@runCatching
        SiteCookies.keep(model, (0 until urls.length()).map { urls.getString(it) }, r.optString("cookies"), r.optString("referer"))
    }

    /**
     * A download the browser added (the helper's button, Found on this page, a page's own download) says so: a bubble
     * naming it, as the buttons' tooltips look, over the browser and the Found sheet (AddedBubble), and a tick of the phone (Herbert, 2026-12-03: "there's no visual
     * or audible cue letting me know that the download has been added").
     */
    private fun added(model: AppModel, request: String, answer: String) {
        val asked = runCatching { JSONObject(request) }.getOrNull() ?: return
        if (asked.optString("command") != "add" || runCatching { !JSONObject(answer).optBoolean("ok") }.getOrDefault(true)) return
        // (A name sent as null is no name: optString would make it "null".) Else the download just added.
        val given = if (asked.isNull("name")) "" else asked.optString("name")
        val name = given.ifEmpty { model.rows.value.maxByOrNull { it.added }?.name.orEmpty() }
        val what = if (name.isEmpty()) "" else " “$name”"
        model.showAdded(if (asked.optBoolean("queue")) t("gecko.addedQueue", "what" to what) else t("gecko.downloading", "what" to what))
        val vibrator = appContext.getSystemService(android.os.Vibrator::class.java) ?: return
        val tick = if (android.os.Build.VERSION.SDK_INT >= 29) android.os.VibrationEffect.createPredefined(android.os.VibrationEffect.EFFECT_TICK)
        else android.os.VibrationEffect.createOneShot(20, android.os.VibrationEffect.DEFAULT_AMPLITUDE)
        runCatching { vibrator.vibrate(tick) }
    }

    /** android.js's port for the app's questions. */
    private val uiMessages = object : WebExtension.MessageDelegate {
        override fun onConnect(port: WebExtension.Port) {
            Log.i(TAG, "extension's background connected")
            uiPort = port
            port.setDelegate(object : WebExtension.PortDelegate {
                override fun onPortMessage(message: Any, port: WebExtension.Port) {
                    val m = message as? JSONObject ?: return
                    val answer = runCatching { JSONTokener(m.optString("json", "null")).nextValue() }.getOrNull()
                    waiting.remove(m.optInt("id"))?.complete(if (answer == JSONObject.NULL) null else answer)
                }
                override fun onDisconnect(port: WebExtension.Port) {
                    if (uiPort === port) uiPort = null
                }
            })
            portOpen.complete(Unit)
            ready.value = true
        }
    }

    /**
     * Asks the extension's background what the desktop list asks (popup.js: state, add, scan, preview, set-min-size,
     * look-again), or android.js's own questions (hdm-cookies). Null when it doesn't answer in `seconds`.
     */
    suspend fun ask(message: JSONObject, seconds: Long = 60): Any? {
        withTimeoutOrNull(seconds * 1000) { portOpen.await() } ?: return null
        val id = nextId.incrementAndGet()
        val answer = CompletableDeferred<Any?>()
        waiting[id] = answer
        withContext(Dispatchers.Main) { uiPort?.postMessage(JSONObject().put("id", id).put("json", message.toString())) }
        return withTimeoutOrNull(seconds * 1000) { answer.await() }.also {
            waiting.remove(id)
            if (it == null) Log.w(TAG, "no answer to ${message.optString("type")}")
        }
    }

    /** The cookies the browser would send with a link, as a Cookie header ("" when it has none); an incognito page's own. */
    suspend fun cookiesFor(url: String, incognito: Boolean = false): String =
        (ask(JSONObject().put("type", "hdm-cookies").put("url", url).put("private", incognito), 10) as? JSONObject)?.optString("cookies").orEmpty()

    /** uBlock Origin's version in the app's assets (android/scripts/fetch-ubo.sh). */
    private const val UBO_VERSION = "1.77.4"
}
