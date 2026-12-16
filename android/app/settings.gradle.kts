// Herb's Download Manager for Android: one module, at this folder's root. The Rust core is built by
// ../scripts/build-core.sh (run before every build) into build/core.
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement {
    repositories { google(); mavenCentral(); maven("https://maven.mozilla.org/maven2/") }
}
rootProject.name = "herbs-download-manager"
