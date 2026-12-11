#!/bin/sh
# Proof (2026-12-02): uBlock Origin in the app's GeckoView fetches newer filter lists. Gecko's HTTP log on (debug config
# file), the app's Browse opened, then the log searched for the lists' servers.
set -u
SLOT="$HOME/.agents/library/herberts-preferences/scripts/slot.py"
if [ -z "${SLOT_HELD:-}" ] && [ -f "$SLOT" ]; then
    SLOT_HELD=1 exec python3 "$SLOT" run emulator --gb 6 --who "prove-filter-updates.sh" -- sh "$0" "$@"
fi
cd "$(dirname "$0")/../app"
. ../scripts/env.sh
hdm_device
lock="${HDM_CACHE:?env.sh sets it}/hdm-test-emulator.lock"
until mkdir "$lock" 2>/dev/null; do
    if [ -f "$lock/pid" ] && ! kill -0 "$(cat "$lock/pid")" 2>/dev/null; then rm -rf "$lock"; continue; fi
    sleep 5
done
echo $$ > "$lock/pid"
trap 'rm -rf "$lock"' EXIT
pkg=com.herbertcisneros.herbsdownloadmanager
./gradlew -q installDebug || exit 1
adb shell run-as $pkg sh -c "'mkdir -p files; printf \"env:\\n  MOZ_LOG: nsHttp:5\\n\" > files/geckoview-config.yaml; cat files/geckoview-config.yaml'"
adb logcat -c
adb shell am start -W -n $pkg/.MainActivity >/dev/null
sleep 4
adb shell uiautomator dump /sdcard/ui.xml >/dev/null
b=$(adb shell cat /sdcard/ui.xml | tr '>' '\n' | grep 'text="Browse"' | grep -o 'bounds="[^"]*"' | head -1 | tr -dc '0-9,[]' )
x=$(echo "$b" | sed 's/\[\([0-9]*\),\([0-9]*\)\]\[\([0-9]*\),\([0-9]*\)\]/\1 \3/' | awk '{print int(($1+$2)/2)}')
y=$(echo "$b" | sed 's/\[\([0-9]*\),\([0-9]*\)\]\[\([0-9]*\),\([0-9]*\)\]/\2 \4/' | awk '{print int(($1+$2)/2)}')
echo "Browse at $x,$y"
adb shell input tap "$x" "$y"
sleep 150
adb logcat -d > "$1"
adb shell run-as $pkg rm -f files/geckoview-config.yaml
adb shell am force-stop $pkg
grep -oE "https://[a-z0-9.-]*(ublockorigin|easylist|filterlists|jsdelivr|githubusercontent|pgl.yoyo|malware-filter|urlhaus|publicsuffix)[^ \"]*" "$1" | sort | uniq -c | sort -rn | head -30
