package com.herbertcisneros.herbsdownloadmanager

import android.app.Application

/** The app process: it holds the one download list (AppModel) for every screen and the background service. */
class HdmApp : Application() {
    override fun onCreate() {
        super.onCreate()
        instance = this
    }

    companion object {
        lateinit var instance: HdmApp
            private set
    }
}
