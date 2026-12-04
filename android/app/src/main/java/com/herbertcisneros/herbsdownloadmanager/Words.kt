package com.herbertcisneros.herbsdownloadmanager

import android.content.Context
import android.os.LocaleList
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.herbertcisneros.herbsdownloadmanager.core.languageChoose
import com.herbertcisneros.herbsdownloadmanager.core.languageSet
import com.herbertcisneros.herbsdownloadmanager.core.languageTable

/**
 * Every word the app shows, from the core's language file (`core/languages/en.json`, `es.json` and imported ones):
 * `t("settings.title")`. The table is read once per language, and Compose redraws every text that read it when the
 * language changes. Settings ▸ Language keeps its choice in the app's preferences ("" or none follows the phone).
 */
object Words {
    var table: Map<String, String> by mutableStateOf(languageTable())
        private set
    /** The language in use ("en", "es", an imported one's code). */
    var code: String by mutableStateOf("en")
        private set

    private fun prefs(ctx: Context) = ctx.getSharedPreferences("hdm", Context.MODE_PRIVATE)

    /** What Settings ▸ Language picked, or null to follow the phone (kept as state: a change redraws the page). */
    var pickedCode: String? by mutableStateOf(null)
        private set

    /** What Settings ▸ Language picked, or null to follow the phone. */
    fun picked(ctx: Context): String? = prefs(ctx).getString("language", null)?.takeIf { it.isNotEmpty() }.also { pickedCode = it }

    /** Picks a language (null follows the phone) and uses it at once. */
    fun pick(ctx: Context, dataDir: String, code: String?) {
        prefs(ctx).edit().putString("language", code ?: "").apply()
        use(ctx, dataDir)
    }

    /** Uses the language picked, else the phone's: at start, when the phone's language changes, after an import. */
    fun use(ctx: Context, dataDir: String) {
        val system = LocaleList.getDefault().let { list -> (0 until list.size()).map { list[it].toLanguageTag() } }
        val chosen = languageChoose(dataDir, picked(ctx), system)
        languageSet(dataDir, chosen)
        code = chosen
        table = languageTable()
    }
}

/** A text in the language in use, with its `{name}` places filled in: `t("languages.imported.some", "count" to a, "total" to b)`. */
fun t(key: String, vararg values: Pair<String, Any?>): String = fill(Words.table[key] ?: key, values)

/** `key.one` for 1, `key.other` for any other number, `{n}` filled with the number. */
fun tn(key: String, n: Number, vararg values: Pair<String, Any?>): String =
    fill(Words.table["$key.${if (n.toLong() == 1L) "one" else "other"}"] ?: key, arrayOf("n" to n, *values))

/** The core's `fill`: each `{name}` replaced by its value once; a value is never filled in again. */
fun fill(template: String, values: Array<out Pair<String, Any?>>): String {
    if (values.isEmpty()) return template
    val out = StringBuilder(template.length + 16)
    var i = 0
    while (i < template.length) {
        val open = template.indexOf('{', i)
        if (open < 0) break
        out.append(template, i, open)
        val close = template.indexOf('}', open + 1)
        val value = if (close > open) values.firstOrNull { it.first == template.substring(open + 1, close) } else null
        if (value != null) {
            out.append(value.second.toString())
            i = close + 1
        } else {
            out.append('{')
            i = open + 1
        }
    }
    out.append(template, i, template.length)
    return out.toString()
}
