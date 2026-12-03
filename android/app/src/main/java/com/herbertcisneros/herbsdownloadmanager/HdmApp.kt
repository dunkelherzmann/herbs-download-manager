package com.herbertcisneros.herbsdownloadmanager

import android.app.Application

/** The app process: it holds the one download list (AppModel) for every screen and the background service. */
class HdmApp : Application() {
    override fun onCreate() {
        super.onCreate()
        instance = this
        // The core's temp files (a stream's preview) in the app's cache: Rust looks at TMPDIR, and without it uses
        // /data/local/tmp, which an app can't write to.
        runCatching { android.system.Os.setenv("TMPDIR", cacheDir.path, true) }
    }

    companion object {
        lateinit var instance: HdmApp
            private set
    }
}
