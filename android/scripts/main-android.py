#!/usr/bin/env python3
"""The app's Android tests on main after each merge that can change them (trial T47, 2026-12-11). check.sh has no
Android phase, so four tests stayed red on main for about 21 hours with nothing noticing (12-10 22:41 to 12-11).

    main-android.py queue SHA   (scripts/after-merge.sh, which the setup's land.sh runs after a landing)
        Does nothing unless main changed android/, core/, ffi/, extension/ or tests/features.scenario since the last
        landing looked at (main-android-NAME.seen; never SHA^1, which is the branch's own side when land.sh merged
        main into it, and only its last commit when it didn't). With no such record it counts as changed. Otherwise
        one run waits in slot.py's android-any as --bg, behind every branch's own run. At most one waits: while one does,
        a newer merge adds none, since the waiting run tests whatever main is newest when its slot comes.
    main-android.py run         (what slot.py runs once the slot is granted)
        Moves the locked worktree ~/Projects/wt-hdm-android-main (MAIN_ANDROID_WT) to origin/main and runs
        test-app.sh there; a run on the emulator lane uses wt-hdm-android-main-emulator. The phone and the emulator
        can each hold a run at once, and in one worktree the second run's checkout and build replaced the first's
        mid-run, so a run labelled with the new main ran the old one's tests (12-12 00:43, daa375c and 3ada7a8).
        A result from an older main that ends after a newer one's is not recorded. The result goes into the agent queue's main-android.json under this repo's name:
        {sha, result: passed | failed | error, fails, time}. The setup's health.py shows a failed one in red until a
        later main passes; error (no test ran: a refused install, no device) shows amber. The run's log is
        main-android-herbs-download-manager.log beside it.
    main-android.py --test
"""
import json, os, re, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
NAME = "herbs-download-manager"
# What the Android tests build and run: the app, the core and its bindings, the extension, the test server, the
# workspace's crates and the version; the scenario file is the one exact name.
PATHS = ("android/", "core/", "ffi/", "extension/", "tools/hd-mock/", "vendor/", "Cargo.toml", "Cargo.lock",
         "scripts/version.sh", "VERSION", "tests/features.scenario")
QUEUE = os.environ.get("QUEUE_DIR", os.path.expanduser("~/Library/Application Support/agent-queue"))
SLOT = os.environ.get("SLOT_PY", os.path.expanduser("~/.agents/library/owner-preferences/scripts/slot.py"))
WT = os.environ.get("MAIN_ANDROID_WT", os.path.expanduser("~/Projects/wt-hdm-android-main"))


def git(*args, cwd=REPO):
    return subprocess.run(["git", "-C", cwd, *args], capture_output=True, text=True)


def touches(files):
    return [f for f in files if f.startswith(tuple(p for p in PATHS if p.endswith("/"))) or f in PATHS]


def alive(pid):
    try:
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False
    except PermissionError:
        return True


def claim_wait(path):
    """True once this process owns the waiter file; False while a live waiter holds it."""
    for _ in range(2):
        try:
            fd = os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY)
            os.write(fd, str(os.getpid()).encode())
            os.close(fd)
            return True
        except FileExistsError:
            try:
                pid = int(open(path).read().strip() or 0)
            except (OSError, ValueError):
                pid = 0
            if pid and alive(pid):
                return False
            os.unlink(path)   # its waiter died before its slot came
    return False


def wait_file():
    return os.path.join(QUEUE, f"main-android-{NAME}.wait")


def landed_changes(sha, seen, repo=REPO):
    """The paths main changed since the landing named in the file SEEN, which SHA then replaces. None: no such landing
    is known. An older landing looked at after a newer one changes nothing: the newer look covered it."""
    g = lambda *a: subprocess.run(["git", "-C", repo, *a], capture_output=True, text=True)
    last = open(seen).read().strip() if os.path.exists(seen) else ""
    if last and g("merge-base", "--is-ancestor", sha, last).returncode == 0:
        return []
    r = g("diff", "--name-only", "--no-renames", last, sha) if last else None
    with open(seen, "w") as f:
        f.write(sha + "\n")
    return r.stdout.splitlines() if r and r.returncode == 0 else None


def queue(sha):
    git("fetch", "-q", "origin", "main")   # the landed commit, when this checkout's main is behind
    r = git("rev-parse", "--verify", "-q", sha + "^{commit}")
    if r.returncode:
        print(f"main-android: no commit {sha} here", file=sys.stderr)
        return 1
    sha = r.stdout.strip()
    os.makedirs(QUEUE, exist_ok=True)
    seen = os.path.join(QUEUE, f"main-android-{NAME}.seen")
    paths = landed_changes(sha, seen)
    hit = ["no earlier landing known"] if paths is None else touches(paths)
    if not hit:
        print(f"main-android: {sha[:7]} changes nothing the Android tests cover: no run")
        return 0
    if not claim_wait(wait_file()):
        print("main-android: a run already waits; it tests the newest main when its slot comes")
        return 0
    lane = subprocess.run(["sh", os.path.join(HERE, "slot-lane.sh")], capture_output=True, text=True).stdout.strip()
    try:
        log = open(os.path.join(QUEUE, f"main-android-{NAME}.log"), "a")   # a run going writes here too
        p = subprocess.Popen([sys.executable, SLOT, "run", lane or "android-any", "--bg", "--gb", "6",
                              "--who", "main-android.py (main)", "--", sys.executable, os.path.abspath(__file__), "run"],
                             cwd=REPO, stdout=log, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                             start_new_session=True)
    except OSError:
        os.remove(seen)   # no run started: the next landing queues one, whatever it changes
        raise
    open(wait_file(), "w").write(str(p.pid))
    print(f"main-android: one run queued on {lane or 'android-any'} (--bg, pid {p.pid}) for {', '.join(hit[:3])}")
    return 0


def parse(out, rc):
    fails = re.findall(r"^FAIL (\S+)", out, re.M)
    if rc == 0:
        return "passed", []
    return ("failed", fails) if fails else ("error", [])


def is_older(sha, other):
    """True when `sha` is an earlier main than `other` (its ancestor, not the same commit)."""
    return sha != other and git("merge-base", "--is-ancestor", sha, other).returncode == 0


def worktree_for(lane):
    """The worktree a run on `lane` uses: the phone's (and a lane-less run's) is WT, any other lane's is WT-lane."""
    return WT if lane in ("", "phone") else f"{WT}-{lane}"


def record(sha, result, fails, path=None, older=is_older):
    path = path or os.path.join(QUEUE, "main-android.json")
    try:
        data = json.load(open(path))
    except (OSError, ValueError):
        data = {}
    last = (data.get(NAME) or {}).get("sha")
    if last and older(sha, last):
        print(f"main-android: {sha[:7]} is older than the recorded {last[:7]}: its result is not recorded")
        return
    if result == "error" and (data.get(NAME) or {}).get("result") == "failed":
        return   # a run that tested nothing proves nothing: the failure stays until a pass
    data[NAME] = {"sha": sha, "result": result, "fails": fails, "time": time.strftime("%Y-%m-%d %H:%M:%S")}
    fd, tmp = tempfile.mkstemp(dir=os.path.dirname(path))
    with os.fdopen(fd, "w") as fh:
        json.dump(data, fh, indent=1)
    os.replace(tmp, path)


def run():
    wt = worktree_for(os.environ.get("SLOT_LANE", ""))
    try:
        os.unlink(wait_file())   # running now: a later merge may queue the next run
    except FileNotFoundError:
        pass
    if git("fetch", "-q", "origin", "main").returncode:
        print("main-android: fetch failed; testing the last fetched main", file=sys.stderr)
    if not os.path.isdir(wt):
        if git("worktree", "add", "-q", "--detach", wt, "origin/main").returncode:
            print(f"main-android: can't add {wt}", file=sys.stderr)
            record(git("rev-parse", "origin/main").stdout.strip(), "error", [])
            return 1
        git("worktree", "lock", "--reason", "main-android.py: main's Android runs (keep)", wt)
    elif git("checkout", "-q", "--force", "--detach", "origin/main", cwd=wt).returncode:
        print(f"main-android: can't move {wt} to origin/main", file=sys.stderr)
        record(git("rev-parse", "origin/main").stdout.strip(), "error", [])
        return 1
    sha = git("rev-parse", "HEAD", cwd=wt).stdout.strip()
    print(f"main-android: testing main {sha[:7]} in {wt}", flush=True)
    tests = os.environ.get("MAIN_ANDROID_TESTS") or os.path.join(wt, "android/scripts/test-app.sh")  # tests: a stand-in
    p = subprocess.run(["sh", os.path.join(wt, "android/scripts/slot-lane.sh"), "run", "sh", tests], cwd=wt,
                       capture_output=True, text=True, env={**os.environ, "SLOT_HELD": "1"})
    print(p.stdout + p.stderr)
    result, fails = parse(p.stdout + p.stderr, p.returncode)
    record(sha, result, fails)
    print(f"main-android: {result} at {sha[:7]}{': ' + ', '.join(fails) if fails else ''}")
    return 0 if result == "passed" else 1


def test():
    bad = 0

    def ok(cond, what):
        nonlocal bad
        if not cond:
            bad += 1
            print("FAIL", what)

    ok(touches(["android/app/x.kt", "docs/a.md"]) == ["android/app/x.kt"], "android/ counts")
    ok(touches(["tests/features.scenario", "tests/guard/a.mjs"]) == ["tests/features.scenario"], "the scenario only")
    ok(touches(["core/src/a.rs", "ffi/x", "extension/m.json"]) == ["core/src/a.rs", "ffi/x", "extension/m.json"], "core, ffi, extension")
    ok(touches(["app/src/main.rs", "coredump.txt", "docs/agents/android.md", "scripts/check.sh"]) == [], "other paths don't")
    ok(touches(["tools/hd-mock/src/main.rs", "Cargo.lock", "VERSION"]) == ["tools/hd-mock/src/main.rs", "Cargo.lock", "VERSION"],
       "the test server, the crates and the version count")
    ok(parse("FAIL AboutTest.shows\n  x\n3 tests, 1 failed", 1) == ("failed", ["AboutTest.shows"]), "a failed test")
    ok(parse("12 tests, 0 failed", 0) == ("passed", []), "a pass")
    ok(parse("test-app: no test ran (0 tests): failed", 1) == ("error", []), "no test ran is an error")
    with tempfile.TemporaryDirectory() as d:
        w = os.path.join(d, "w")
        ok(claim_wait(w), "a free waiter file is claimed")
        ok(not claim_wait(w), "a live waiter keeps it")
        open(w, "w").write("999999")
        ok(claim_wait(w), "a dead waiter's file is taken over")
        p = os.path.join(d, "m.json")
        json.dump({"other": {"result": "passed"}}, open(p, "w"))
        record("abc", "failed", ["A.b"], p)
        data = json.load(open(p))
        ok(data["other"] == {"result": "passed"} and data[NAME]["result"] == "failed", "the record keeps other repos")
        record("ghi", "error", [], p)
        ok(json.load(open(p))[NAME]["sha"] == "abc", "an error keeps an earlier failure")
        record("def", "passed", [], p)
        ok(json.load(open(p))[NAME]["sha"] == "def", "a later run replaces it")
        record("abc", "failed", ["A.b"], p, older=lambda a, b: (a, b) == ("abc", "def"))
        ok(json.load(open(p))[NAME]["sha"] == "def", "an older main finishing later keeps the newer main's result")
    with tempfile.TemporaryDirectory() as d:
        r, seen = os.path.join(d, "r"), os.path.join(d, "seen")
        g = lambda *a: subprocess.run(["git", "-C", r, "-c", "user.name=t", "-c", "user.email=t@t", *a],
                                      check=True, capture_output=True, text=True).stdout.strip()
        def commit(path):
            os.makedirs(os.path.dirname(os.path.join(r, path)), exist_ok=True)
            open(os.path.join(r, path), "w").write("x")
            g("add", "-A")
            g("commit", "-q", "-m", path)
            return g("rev-parse", "HEAD")
        subprocess.run(["git", "init", "-q", "-b", "main", r], check=True)
        base = commit("docs/a.md")
        ok(landed_changes(base, seen, r) is None, "no earlier landing known")
        g("checkout", "-q", "-b", "fix")
        commit("core/a.rs")
        commit("docs/b.md")
        g("checkout", "-q", "main")
        other = commit("docs/c.md")
        ok(landed_changes(other, seen, r) == ["docs/c.md"], "another branch's landing")
        g("checkout", "-q", "fix")
        g("merge", "-q", "--no-edit", "main")
        head = g("rev-parse", "HEAD")   # as land.sh lands it: main merged into the branch, ^1 is the branch
        ok(landed_changes(head, seen, r) == ["core/a.rs", "docs/b.md"], "the branch's own commits, all of them")
        ok(landed_changes(other, seen, r) == [] and open(seen).read().strip() == head, "an older landing after a newer")
        open(seen, "w").write("0" * 40)
        ok(landed_changes(head, seen, r) is None, "a record git can't read counts as none")
    ok(worktree_for("phone") == WT and worktree_for("") == WT, "the phone keeps the first worktree")
    ok(worktree_for("emulator") == WT + "-emulator", "the emulator runs in a worktree of its own")
    print("main-android.py: all tests passed" if not bad else f"main-android.py: {bad} failed")
    return 1 if bad else 0


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["--test"]:
        sys.exit(test())
    if a[:1] == ["queue"] and len(a) == 2:
        sys.exit(queue(a[1]))
    if a[:1] == ["run"]:
        sys.exit(run())
    print(__doc__, file=sys.stderr)
    sys.exit(2)
