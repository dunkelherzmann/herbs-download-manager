// Herb's Download Manager for Android: Jetpack Compose over hd-core (UniFFI Kotlin bindings).
buildscript { dependencies { classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.4.21") } }

plugins {
    id("com.android.application") version "9.5.3"
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21"
}

// The version comes from scripts/version.sh, as on the desktop: "0.1.157" (or "0.1.157+branch.2") for versionName,
// its numbers for versionCode: major, then minor and patch in five digits each (0.1.157 is 100157, 1.2.3 is
// 10200003). A patch of 100000 or more would collide with the next minor, so the build stops instead.
fun versionOf(vararg args: String): String =
    providers.exec { commandLine(listOf("sh", "../../scripts/version.sh") + args) }.standardOutput.asText.get().trim()
val appVersion = versionOf()
val appNumber = versionOf("--number").split(".").map { it.toInt() }
val appCode = run {
    val (major, minor, patch) = appNumber
    check(patch < 100_000 && minor < 100 && major < 200) { "version $appVersion doesn't fit versionCode" }
    major * 10_000_000 + minor * 100_000 + patch
}

val buildCore by tasks.registering(Exec::class) {
    description = "Builds hd-core for the ABI and its Kotlin bindings (android/scripts/build-core.sh)."
    commandLine("sh", "../scripts/build-core.sh")
}
val testAssets by tasks.registering(Sync::class) {
    description = "Copies tests/features.scenario for the app's FeaturesTest, and the core's test torrent for TorrentTest."
    from("../../tests/features.scenario")
    from("../../core/tests/fixtures/torrent/test.torrent")
    into("build/test-assets")
}
// The in-app browser's add-ons (layout.md, In-app browser): uBlock Origin's Mozilla-signed .xpi (fetch-ubo.sh fetches it
// and checks its SHA-256) and the desktop browser extension (extension/, unchanged) with Android's bridge
// (src/main/browser) under a manifest made for GeckoView: background scripts with the bridge first, native messaging,
// and the desktop-only parts (side panel, right-click menu, the browser's downloads) left out.
val fetchUbo by tasks.registering(Exec::class) {
    description = "Fetches uBlock Origin's signed .xpi (android/scripts/fetch-ubo.sh)."
    commandLine("sh", "../scripts/fetch-ubo.sh")
}
val browserAssets by tasks.registering {
    description = "Puts uBlock Origin and the browser extension in the app's assets for GeckoView."
    val extension = file("../../extension")
    val bridge = file("src/main/browser")
    val out = file("build/browser/assets")
    inputs.dir(extension)
    inputs.dir(bridge)
    inputs.file("build/browser/ubo.xpi")
    outputs.dir(out)
    dependsOn(fetchUbo)
    doLast {
        out.deleteRecursively()
        val hdm = File(out, "hdm")
        extension.copyRecursively(hdm)
        bridge.copyRecursively(hdm, overwrite = true)
        file("build/browser/ubo.xpi").copyTo(File(out, "ubo.xpi"))
        @Suppress("UNCHECKED_CAST")
        val m = groovy.json.JsonSlurper().parse(File(extension, "manifest.json")) as MutableMap<String, Any?>
        listOf("key", "side_panel", "commands").forEach { m.remove(it) }
        m["background"] = mapOf("scripts" to listOf("android.js", "naming.js", "background.js"))
        val gone = setOf("sidePanel", "downloads", "downloads.ui", "contextMenus")
        m["permissions"] = (m["permissions"] as List<*>).filter { it !in gone } + listOf("geckoViewAddons", "nativeMessagingFromContent")
        m["content_scripts"] = (m["content_scripts"] as List<*>) +
            listOf(mapOf("matches" to listOf("<all_urls>"), "js" to listOf("android-tab.js"), "run_at" to "document_start"))
        File(hdm, "manifest.json").writeText(groovy.json.JsonOutput.prettyPrint(groovy.json.JsonOutput.toJson(m)))
    }
}
// About's Licence (enhancements.md, the "as is" notice): the repository's LICENSE, word for word. With it, the notices
// of the third-party code built into the app: FDK AAC's licence asks for its full text with every binary.
val appAssets by tasks.registering(Sync::class) {
    description = "Copies LICENSE and THIRD-PARTY-NOTICES.md into the app's assets."
    from("../../LICENSE", "../../THIRD-PARTY-NOTICES.md")
    into("build/app-assets")
}
tasks.named("preBuild") { dependsOn(buildCore, testAssets, browserAssets, appAssets) }

android {
    namespace = "com.dnklhrzmnn.herbsdownloadmanager"
    compileSdk { version = release(37) { minorApiLevel = 2 } }
    defaultConfig {
        applicationId = "com.dnklhrzmnn.herbsdownloadmanager"
        minSdk = 26
        targetSdk = 36
        versionCode = appCode
        versionName = appVersion
        // arm64 phones; the Linux worker's x86_64 emulator gets x86_64 (android/scripts/env.sh's HDM_ABI).
        ndk { abiFilters += listOf(providers.environmentVariable("HDM_ABI").orElse("arm64-v8a").get()) }
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        // The tests check the APK's and the core's versions against scripts/version.sh's answer. The core's reaches
        // the app on a path of its own (version.txt, compiled into the Rust library), so the two can disagree.
        testInstrumentationRunnerArguments["expectedVersion"] = appVersion
    }
    // The published APK's key (2026-12-09) is on dunkelherzmann's Mac only, never in git: android-release.jks with its
    // password in android-release.password beside it (HDM_ANDROID_KEYSTORE names another .jks). Every update must
    // carry this key, or phones refuse it. Without the file (the workers, GitHub) a build takes the debug key and
    // is for trying only; scripts/release.sh checks the APK's certificate before it publishes one. Where the file
    // is, debug builds carry the key too, so a test run on dunkelherzmann's phone installs over his copy and keeps its data.
    val releaseKey = File(providers.environmentVariable("HDM_ANDROID_KEYSTORE")
        .orElse(System.getProperty("user.home") + "/.config/herbs-download-manager/android-release.jks").get())
    signingConfigs {
        if (releaseKey.isFile) create("release") {
            storeFile = releaseKey
            val password = File(releaseKey.path.removeSuffix(".jks") + ".password")
            check(password.isFile) { "the release key $releaseKey has no password file beside it ($password)" }
            storePassword = password.readText().trim()
            keyAlias = "hdm"
            keyPassword = storePassword
        }
    }
    buildTypes {
        // Not minified: R8 was never turned on, and the phone's copy has always been this build.
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
        debug { signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug") }
    }
    buildFeatures { compose = true; buildConfig = true }
    // A previous build can leave bindings for another app ID in the generated tree.
    sourceSets["main"].kotlin.directories += "build/core/kotlin/com/dnklhrzmnn/herbsdownloadmanager/core"
    sourceSets["main"].jniLibs.directories += "build/core/jniLibs"
    sourceSets["main"].assets.directories += "build/browser/assets"
    sourceSets["main"].assets.directories += "build/app-assets"
    // The feature tests every app runs (tests/features.scenario), for FeaturesTest.
    sourceSets["androidTest"].assets.directories += "build/test-assets"
    packaging { jniLibs { useLegacyPackaging = true } }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    testOptions { animationsDisabled = true }
}

dependencies {
    val bom = platform("androidx.compose:compose-bom:2026.11.01")
    implementation(bom)
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.core:core-ktx:1.17.0")
    implementation("net.java.dev.jna:jna:5.19.1@aar")
    // The in-app browser's engine (approved 2026-12-02 after a spike, removed once the app had the browser).
    implementation("org.mozilla.geckoview:geckoview:161.0.20261118180411")
    debugImplementation("androidx.compose.ui:ui-test-manifest")
    androidTestImplementation(bom)
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.7.0")
    androidTestImplementation("androidx.test.uiautomator:uiautomator:2.3.0")
}
