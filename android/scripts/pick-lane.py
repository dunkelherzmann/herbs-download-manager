#!/usr/bin/env python3
"""Picks the lane (dunkelherzmann's Pixel first, trial T22, then an emulator) for `test-app.sh --on any` and `test-core.sh --on any` (on-worker.sh any) and prints the
slot.py resource to wait in.

slot.py's emulator-any takes the fastest free lane by measured speed, and a worker's lane also takes that machine's
build slot. At 01:42 on 2026-12-08 it took emulator-linux, and with it the linux slot, while three check.sh runs
(#269, #274, #275) waited there 30+ minutes and the Mac's emulator sat free. So, from `slot.py status --json`:

1. The Mac's emulator, when its slot is free (no holder, nobody waiting): `emulator`.
2. Otherwise the fastest worker lane whose emulator slot and build slot (linux, windows) are both free, nobody
   waiting in either, and whose machine isn't down: `emulator-linux+linux` or `emulator-windows+windows` (slot.py takes
   both together, as emulator-any would). A worker whose build slot has a check.sh waiting is skipped.
3. No lane free: `emulator-any`, which waits for the fastest lane as before.

A lane can be taken between this look and the run's ticket: the run then waits in that lane, as any run would.
Without slot.py, or when its status can't be read, it prints `emulator-any`.

    android/scripts/pick-lane.py          print the resource
    android/scripts/pick-lane.py --test
"""
import importlib.util
import json
import os
import subprocess
import sys

SLOT = os.path.expanduser("~/.agents/library/owner-preferences/scripts/slot.py")
TIE = {"emulator-linux": "linux", "emulator-windows": "windows"}
FALLBACK = "emulator-any"


def is_free(slots, name):
    """A slot with no holder and nobody waiting; one slot.py has never made a lock for is free."""
    s = slots.get(name) or {}
    return not s.get("holder") and not s.get("waiting")


def pick(slots, ranked, down=lambda name: False, phone_ready=False):
    """The resource to wait in, given `slot.py status --json`'s slots, the worker lanes fastest first, a test for a
    lane or machine marked down, and whether dunkelherzmann's Pixel is on USB and not hot (slot.py's phone_state)."""
    phone_ready = phone_ready and not down("phone")
    if phone_ready and is_free(slots, "phone"):
        return "phone"
    if is_free(slots, "emulator") and not down("emulator"):
        return "emulator"
    for lane in ranked:
        base = TIE.get(lane)
        if base and is_free(slots, lane) and is_free(slots, base) and not down(lane) and not down(base):
            return f"{lane}+{base}"
    # The phone and the Mac's emulator both busy: wait for whichever of the two frees first (trial T22).
    return "android-any" if phone_ready else FALLBACK


def load_slot():
    spec = importlib.util.spec_from_file_location("slot", SLOT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def main():
    try:
        slot = load_slot()
        out = subprocess.run([sys.executable, SLOT, "status", "--json"], capture_output=True, text=True, timeout=60)
        slots = json.loads(out.stdout)["slots"]
        ranked = [lane for lane in slot.ranked("emulator") if lane in TIE]
    except Exception:
        print(FALLBACK)
        return 0
    try:
        ready = bool(slot.phone_state().get("ready"))
    except Exception:
        ready = False
    print(pick(slots, ranked, slot.down, ready))
    return 0


def selftest():
    held = {"holder": {"who": "x"}, "waiting": []}
    queued = {"holder": None, "waiting": [{"who": "check.sh fix/a"}]}
    free = {"holder": None, "waiting": []}
    fast = ["emulator-linux", "emulator-windows"]
    # 01:42, 2026-12-08: the Mac's emulator free, emulator-linux measured fastest and free, three check.sh waiting for
    # linux. emulator-any took emulator-linux; the free Mac emulator wins.
    s = {"emulator": free, "emulator-linux": free, "emulator-windows": held, "linux": queued, "windows": free}
    assert pick(s, fast) == "emulator", pick(s, fast)
    # A slot nobody has used yet (no lock file) is free.
    assert pick({}, fast) == "emulator"
    # The Mac's emulator busy (held, or someone waiting): a worker whose build slot has a check.sh waiting is skipped
    # for one that is free.
    for mac in (held, queued):
        s = {"emulator": mac, "emulator-linux": free, "emulator-windows": free, "linux": queued, "windows": free}
        assert pick(s, fast) == "emulator-windows+windows", pick(s, fast)
    # Both workers free: the faster one, with its build slot.
    s = {"emulator": held, "emulator-linux": free, "emulator-windows": free, "linux": free, "windows": free}
    assert pick(s, fast) == "emulator-linux+linux"
    assert pick(s, list(reversed(fast))) == "emulator-windows+windows"
    # A worker whose build slot is held, or whose emulator slot is busy, isn't free.
    s = {"emulator": held, "emulator-linux": free, "emulator-windows": queued, "linux": held, "windows": free}
    assert pick(s, fast) == FALLBACK
    # Down machines are skipped, the Mac's emulator too.
    s = {"emulator": free, "emulator-linux": free, "emulator-windows": free, "linux": free, "windows": free}
    assert pick(s, fast, lambda n: n in ("emulator", "linux")) == "emulator-windows+windows"
    assert pick(s, fast, lambda n: True) == FALLBACK
    # Nothing free: emulator-any waits for the fastest lane, as before.
    s = {"emulator": queued, "emulator-linux": held, "emulator-windows": held, "linux": queued, "windows": held}
    assert pick(s, fast) == FALLBACK
    # Trial T22: dunkelherzmann's Pixel first when it is ready and free; busy, the Mac's emulator; both busy, android-any.
    s = {"phone": free, "emulator": free}
    assert pick(s, fast, phone_ready=True) == "phone"
    assert pick({"phone": held, "emulator": free}, fast, phone_ready=True) == "emulator"
    s = {"phone": held, "emulator": queued, "emulator-linux": held, "emulator-windows": held}
    assert pick(s, fast, phone_ready=True) == "android-any"
    # Not ready (off USB, hot) or marked down: as before.
    assert pick({"phone": free, "emulator": free}, fast) == "emulator"
    s = {"phone": free, "emulator": held, "emulator-linux": held, "emulator-windows": held}
    assert pick(s, fast, lambda n: n == "phone", True) == FALLBACK
    # Without slot.py the script still prints a resource.
    global SLOT
    old, SLOT = SLOT, "/nonexistent/slot.py"
    try:
        from io import StringIO
        buf, sys.stdout = sys.stdout, StringIO()
        try:
            main()
            got = sys.stdout.getvalue().strip()
        finally:
            sys.stdout = buf
        assert got == FALLBACK, got
    finally:
        SLOT = old
    print("pick-lane.py: all tests passed")
    return 0


if __name__ == "__main__":
    sys.exit(selftest() if sys.argv[1:] == ["--test"] else main())
