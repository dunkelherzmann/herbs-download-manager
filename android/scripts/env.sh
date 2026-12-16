# Sourced by the Android scripts: the SDK, JDK 21 and NDK of the machine, the ABI the app and core tests are built for,
# the test emulator's name and the folder for the emulator's lock.
# On the Mac: the one SDK in ~/Library (Homebrew's cmdline-tools look in a folder of their own, so the tools inside the
# SDK are the ones used), arm64 (the emulator runs arm64 images natively, as the phones do).
# On the Linux worker (`test-app.sh --on linux`, docs/agents/android.md): ~/Android/Sdk, Ubuntu's JDK 21, x86_64 (the
# emulator runs x86_64 images with KVM), ~/.cache. Its emulator draws on the host's GPU (HDM_EMU_ARGS, the Iris Xe
# through Mesa): on the default renderer (lavapipe, which draws on the CPU) BrowseTest's full-screen test timed out
# with a load average of 13-16; on the GPU it passed, at 3-5, in 17 minutes instead of 37 (2026-12-07).
# The test emulator is hdm-test on both, a Pixel 8 (emulator.sh makes it): the tests are written for a phone's screen,
# and the crew's 320x640 crew-test left text out of sight (2026-12-06).
# On the Windows worker (`--on windows`), in Git's sh: the SDK in %LOCALAPPDATA%, the JDK 21 that JAVA_HOME names,
# x86_64 (WHPX), the crew's crew-test there, a Pixel 7-sized phone, ~/.cache; and python for python3, which on
# Windows is the Microsoft Store's stand-in. Its emulator draws on the host's GPU with 4 GB (HDM_EMU_ARGS): with
# 2 GB the phone swapped and pages didn't load, and software drawing (swiftshader_indirect, swangle) hung the phone's
# renderer within half an hour; with both changed, BrowseTest ran 62 tests in 34 minutes, 61 passed (2026-12-08).
# (The host's GPU had stopped answering a minute after boot on 2026-12-06, with 2 GB.)
case "$(uname -s)" in
Linux)
    export JAVA_HOME=/usr/lib/jvm/java-21-openjdk-amd64
    export ANDROID_HOME="$HOME/Android/Sdk"
    export HDM_ABI="${HDM_ABI:-x86_64}" HDM_AVD="${HDM_AVD:-hdm-test}" HDM_CACHE="${XDG_CACHE_HOME:-$HOME/.cache}"
    export HDM_EMU_ARGS="${HDM_EMU_ARGS:--gpu host}"
    export PATH="$HOME/.cargo/bin:$PATH"
    ;;
MINGW*|MSYS*)
    sdk="$(cygpath -u "$LOCALAPPDATA" 2>/dev/null || printf '%s' "$LOCALAPPDATA")"
    export ANDROID_HOME="$sdk/Android/Sdk" JAVA_HOME
    export HDM_ABI="${HDM_ABI:-x86_64}" HDM_AVD="${HDM_AVD:-crew-test}" HDM_CACHE="$HOME/.cache" HDM_EMU_ARGS="-gpu host -memory 4096"
    export PATH="$HOME/.cargo/bin:$PATH"
    python3() { python "$@"; }
    ;;
*)
    export JAVA_HOME=/opt/homebrew/opt/openjdk@21/libexec/openjdk.jdk/Contents/Home
    export ANDROID_HOME="$HOME/Library/Android/sdk"
    # Locks and the emulator's arguments are state, not cache: a cleaner app emptied ~/Library/Caches three times
    # (2026-12-07, 12-08, 12-11), and a lock that vanishes mid-run lets a second run onto the emulator.
    export HDM_ABI="${HDM_ABI:-arm64-v8a}" HDM_AVD="${HDM_AVD:-hdm-test}" HDM_CACHE="$HOME/Library/Application Support/hdm-android"
    ;;
esac
mkdir -p "$HDM_CACHE"
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/28.2.13676358"
export PATH="$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"
# Runs a command for at most LIMIT seconds (hdm_limit LIMIT COMMAND…), returning 124 when it was stopped: timeout, or
# perl's alarm where there is none (GitHub's macOS runner).
hdm_limit() {
    if command -v timeout >/dev/null 2>&1; then timeout "$@"; return; fi
    _lim=$1; shift
    perl -e 'alarm shift; exec @ARGV or exit 127' "$_lim" "$@" && return 0 || _lim=$?
    [ "$_lim" != 142 ] || _lim=124
    return "$_lim"
}
# Every adb call has a time limit: hdm_adb LIMIT ARGS…, and plain adb gives `adb shell` 700 s (past the 600 s a core
# test may run on the phone) and the rest (pushes of a few MB, getprop, reverse) 120 s. On Windows idle adb clients piled
# up and hung test-core.sh after its build for 25 minutes (2026-12-07); on the Mac the hdm-test emulator hung after
# 20 hours, `adb emu avd name` and `adb shell` never answered, and a run sat 3 hours in emulator.sh holding the
# emulator's slot (2026-12-13). A call stopped at its limit returns 124 with a line saying so.
hdm_adb() {
    _adb_t=$1; shift
    # Git's sh on Windows rewrites an argument that looks like a path for a Windows program: adb's /data/local/tmp/x
    # became C:/Program Files/Git/data/local/tmp/x, and pushing core/tests/media there ran 24 minutes, then adb died of
    # bad_alloc (2026-12-06). adb gets the phone's paths as written. && || keeps set -e (test-core.sh, emulator.sh)
    # from leaving before the line below says why.
    (export MSYS_NO_PATHCONV=1; hdm_limit "$_adb_t" adb "$@") && _adb_s=0 || _adb_s=$?
    _what=$1; [ "$_what" != -s ] || _what="${3:-} on $2"
    [ "$_adb_s" != 124 ] || echo "adb $_what: no answer in $_adb_t s, stopped" >&2
    return "$_adb_s"
}
adb() { case " $* " in *" shell "*) hdm_adb 700 "$@" ;; *) hdm_adb 120 "$@" ;; esac; }
# The device adb and Gradle use (ANDROID_SERIAL): the test emulator $HDM_AVD when it runs (hdm-play may run beside it
# on the Mac), never another device by itself; HDM_DEVICE=phone takes the one phone attached by USB (or adb over Wi-Fi)
# and HDM_DEVICE=SERIAL that device. With dunkelherzmann's Pixel plugged into the Mac, plain adb refused ("more than one
# device") or, with the emulator stopped, would have run the tests on his phone (2026-12-08). Since trial T22 that
# phone is the default lane, but only through slot.py's phone slot (slot-lane.sh): slot.py sets ANDROID_SERIAL to it
# and SLOT_LANE=phone; HDM_DEVICE=emulator asks for the emulator. A script that is about to
# use the device calls hdm_device, which stops the run, saying why, when there is none: env.sh is also sourced by
# emulator.sh before the emulator runs, so it can't stop there itself.
hdm_pick() {
    # A serial named in HDM_DEVICE wins over the one slot.py's phone lane set (the configured phone).
    case "${HDM_DEVICE:-}" in ''|emulator|phone) [ -z "${ANDROID_SERIAL:-}" ] || return 0 ;; esac
    case "${HDM_DEVICE:-}" in
    ''|emulator)
        # A device that doesn't answer in 20 s (HDM_ADB_PROBE, which the tests shorten) is taken as none, said so, and
        # named in HDM_HUNG (emulator.sh then kills a hung emulator of its AVD rather than wait on it).
        HDM_HUNG=
        # adb's server itself may hang: its list then fails, said so, and no device is taken.
        _list=$(hdm_adb "${HDM_ADB_PROBE:-20}" devices 2>/dev/null) && _s=0 || _s=$?
        [ "$_s" != 124 ] || echo "android: adb devices didn't answer in ${HDM_ADB_PROBE:-20} s: taken as no device" >&2
        for d in $(printf '%s\n' "$_list" | awk 'NR > 1 && $2 == "device" { print $1 }'); do
            _name=$(hdm_adb "${HDM_ADB_PROBE:-20}" -s "$d" emu avd name 2>/dev/null) && _s=0 || _s=$?
            if [ "$_s" = 124 ]; then
                echo "android: $d didn't answer adb emu avd name in ${HDM_ADB_PROBE:-20} s: taken as no device" >&2
                HDM_HUNG=$d
            elif [ "$(printf '%s\n' "$_name" | head -1 | tr -d '\r')" = "$HDM_AVD" ]; then export ANDROID_SERIAL="$d"; fi
        done ;;
    phone)
        _phones=$(hdm_adb 20 devices 2>/dev/null | awk 'NR > 1 && $2 == "device" && $1 !~ /^emulator-/ { print $1 }')
        [ "$(printf '%s' "$_phones" | grep -c .)" != 1 ] || export ANDROID_SERIAL="$_phones" ;;
    *) export ANDROID_SERIAL="$HDM_DEVICE" ;;
    esac
}
hdm_pick
# True when this run is on a phone: the phone slot, or HDM_DEVICE naming one. Then no emulator is started.
hdm_on_phone() { [ "${SLOT_LANE:-}" = phone ] || { [ -n "${HDM_DEVICE:-}" ] && [ "$HDM_DEVICE" != emulator ]; }; }
hdm_device() {
    hdm_pick
    [ -z "${ANDROID_SERIAL:-}" ] || return 0
    if [ "${HDM_DEVICE:-}" = phone ]; then
        echo "android: HDM_DEVICE=phone needs exactly one phone attached; adb lists: $(hdm_adb 20 devices 2>/dev/null | awk 'NR > 1 && $2 == "device" && $1 !~ /^emulator-/ { printf "%s ", $1 }')(set HDM_DEVICE=SERIAL)" >&2
    else
        echo "android: the test emulator $HDM_AVD isn't running: start it with android/scripts/emulator.sh, or set HDM_DEVICE=phone (or a device's serial) to use a phone" >&2
    fi
    exit 2
}
