# Sourced by the Android scripts: the one SDK on the Mac (Homebrew's cmdline-tools look in a folder of their own, so
# the tools inside the SDK are the ones used) and the JDK and NDK it was set up with.
export JAVA_HOME=/opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home
export ANDROID_HOME="$HOME/Library/Android/sdk"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/28.2.13676358"
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"
# The test emulator hdm-test, when it runs, is the device adb and Gradle use (hdm-play may run beside it).
if [ -z "${ANDROID_SERIAL:-}" ]; then
    for d in $(adb devices 2>/dev/null | awk 'NR > 1 && $2 == "device" { print $1 }'); do
        if [ "$(adb -s "$d" emu avd name 2>/dev/null | head -1 | tr -d '\r')" = hdm-test ]; then export ANDROID_SERIAL="$d"; fi
    done
fi
