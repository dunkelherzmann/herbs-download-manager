// Spike (2026-12-02): GeckoView with uBlock Origin and a scanning extension of our own, to prove the in-app browser.
plugins { id("com.android.application") }
android {
    namespace = "org.herbsdownloadmanager.spike"
    compileSdk { version = release(37) { minorApiLevel = 2 } }
    defaultConfig { applicationId = "org.herbsdownloadmanager.spike"; minSdk = 26; targetSdk = 36; versionCode = 1; versionName = "0.1"
        ndk { abiFilters += listOf("arm64-v8a") } }
    buildTypes { release { isMinifyEnabled = false; signingConfig = signingConfigs.getByName("debug") } }
    packaging { jniLibs { useLegacyPackaging = true } }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
}
dependencies { implementation("org.mozilla.geckoview:geckoview:161.0.20261118180411") }
