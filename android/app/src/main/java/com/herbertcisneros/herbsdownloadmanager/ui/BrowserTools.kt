package com.herbertcisneros.herbsdownloadmanager.ui

import com.herbertcisneros.herbsdownloadmanager.t

import android.content.Context
import android.content.Intent
import android.print.PrintAttributes
import android.print.PrintManager
import com.herbertcisneros.herbsdownloadmanager.browser.Page
import org.mozilla.geckoview.GeckoResult
import org.mozilla.geckoview.GeckoViewPrintDocumentAdapter
import org.mozilla.geckoview.TranslationsController

/** ☰ ▸ Share [69]: Android's Sharesheet with the page's title and address. */
fun sharePage(ctx: Context, page: Page) {
    val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, page.url).putExtra(Intent.EXTRA_SUBJECT, page.title)
    ctx.startActivity(Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
}

/**
 * ☰ ▸ Save as PDF and Print [72]: Android's own print sheet with the page (Gecko makes the PDF); Save as PDF is its
 * "Save as PDF" printer, so Android asks where to keep the file.
 */
fun printPage(ctx: Context, page: Page, pdf: Boolean) {
    page.session.saveAsPdf().accept({ stream ->
        stream ?: return@accept
        val name = page.title.ifEmpty { t("browse.tools.pageName") }
        val printer = ctx.getSystemService(PrintManager::class.java)
        printer.print(name, GeckoViewPrintDocumentAdapter(stream, ctx), PrintAttributes.Builder().build())
    }, { e -> android.util.Log.w("HDMBROWSE", "the page couldn't be made into a PDF (${if (pdf) "Save as PDF" else "Print"})", e) })
}

/**
 * Delete Browsing Data's sizes [95]: what Gecko's disk cache holds (its `cache2` folders, in the app's cache and its
 * profile), in bytes. Off the main thread: it walks the folders.
 */
fun browserCacheSize(ctx: Context): Long =
    listOf(ctx.cacheDir, java.io.File(ctx.filesDir, "mozilla")).sumOf { root ->
        root.walkTopDown().maxDepth(4).filter { it.isDirectory && it.name == "cache2" }.sumOf { dir ->
            dir.walkTopDown().filter { it.isFile }.sumOf { it.length() }
        }
    }

/** The translation languages kept on the phone [95], each with its size in bytes. */
fun keptLanguages(): GeckoResult<List<TranslationsController.RuntimeTranslation.LanguageModel>> =
    TranslationsController.RuntimeTranslation.listModelDownloadStates().map { all ->
        all.orEmpty().filter { it.isDownloaded == true && it.size > 0 }
    }
