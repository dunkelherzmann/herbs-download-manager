#!/bin/sh
# The net under scripts/test-firewall-guard.ps1: while the run with pid OWNER lives, presses Permitir on a Windows
# firewall prompt ("Seguridad de Windows") on MACHINE, at once. Herbert's standing answer is Permitir ("you can click on
# 'permitir' for such requests, I allow it without you having to ask me", 2026-12-11). Master Control lists the prompt
# by its title but its UI Automation can't reach the button, so the press goes to Permitir's place on the centred
# dialog. Prints what it pressed and whether the prompt went.
#   scripts/firewall-prompt-net.sh MACHINE OWNER &
m=$1 owner=$2
MCTL="${MCTL:-$HOME/.local/opt/master-control/mctl}"
[ -x "$MCTL" ] || exit 0
prompt() { "$MCTL" call "$m" windows '{}' 2>/dev/null | grep -q '"title":"Seguridad de Windows"'; }
while kill -0 "$owner" 2>/dev/null; do
    if prompt; then
        # Permitir sits 154 px left of and 214 px below the screen's centre (2560x1600, 2026-12-11).
        at="$("$MCTL" call "$m" windows '{}' 2>/dev/null | python3 -c 'import json, sys
s = json.load(sys.stdin)["screen"]
print(s["x"] + s["width"] // 2 - 154, s["y"] + s["height"] // 2 + 214)')"
        x="${at% *}" y="${at#* }"
        "$MCTL" call "$m" click "{\"x\":$x,\"y\":$y}" >/dev/null 2>&1
        sleep 2
        if prompt; then echo "firewall prompt on $m: pressed Permitir at $x,$y, but the prompt is still there"
        else echo "firewall prompt on $m: pressed Permitir"; fi
    fi
    sleep 3
done
