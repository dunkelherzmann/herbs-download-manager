#!/usr/bin/env python3
"""Clippy's warning ratchet: a new warning fails the check, the ones there today don't.

    python3 scripts/clippy-baseline.py [--update] [--os mac|linux|windows] CLIPPY_ARGS...
    e.g. python3 scripts/clippy-baseline.py --workspace --all-targets

Runs `cargo clippy --message-format=json CLIPPY_ARGS`, prints each warning and error once, and counts the warnings
by crate and lint (rustc's own lints too). The counts are compared with this system's baseline,
scripts/clippy-baseline/<os>.json (one per system: some code builds on one only). It fails (exit 1) when a crate's
count for a lint is above the baseline; moving or renaming code changes no count. A count below it passes and says how
to lower the baseline: --update writes the counts of the crates this run linted whole (every crate counted for
--workspace, the -p ones otherwise; a -p crate's workspace dependencies are linted without their tests, so they are
checked for rises only). Clippy's own deny-level lints still fail as before, with clippy's exit status.

A baseline names the clippy version it was counted with: a newer clippy brings new lints, so under another version a
rise is only reported (and the baseline should be counted again with --update), never failed: dunkelherzmann's machines
update Rust on their own. A missing baseline, or one that names no clippy version, is an error (exit 2). The
baseline also names that Rust ("toolchain"), which GitHub's jobs install first (.github/workflows/build.yml), so there
a rise always fails.
"""
import json
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SYSTEMS = {"darwin": "mac", "linux": "linux", "win32": "windows"}


def usage(msg):
    sys.stderr.write("clippy-baseline.py: %s\n" % msg)
    sys.exit(2)


def parse(argv):
    update, system, rest = False, SYSTEMS.get(sys.platform), []
    i = 0
    while i < len(argv):
        a = argv[i]
        if a == "--update":
            update = True
        elif a == "--os":
            if i + 1 >= len(argv) or argv[i + 1] not in SYSTEMS.values():
                usage("--os takes mac, linux or windows")
            system = argv[i + 1]
            i += 1
        else:
            rest.append(a)
        i += 1
    if not system:
        usage("unknown system %s: name it with --os mac|linux|windows" % sys.platform)
    return update, system, rest


def packages():
    """The workspace's packages: id -> name, and the members' names."""
    out = subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"], cwd=ROOT,
                         capture_output=True, text=True)
    if out.returncode != 0:
        sys.stderr.write(out.stderr)
        sys.exit(out.returncode)
    meta = json.loads(out.stdout)
    return {p["id"]: p["name"] for p in meta["packages"]}


def linted(args, names):
    """The crates this run lints whole: the -p ones, or every member. A -p crate's workspace dependencies are linted
    too, but as libraries only, without their tests, so their counts are compared for rises alone."""
    picked, i = [], 0
    while i < len(args):
        a = args[i]
        if a in ("-p", "--package") and i + 1 < len(args):
            picked.append(args[i + 1])
            i += 1
        elif a.startswith("--package="):
            picked.append(a.split("=", 1)[1])
        elif a.startswith("-p") and len(a) > 2:
            picked.append(a[2:])
        i += 1
    return sorted(set(picked)) if picked else sorted(set(names.values()))


def package_name(pid):
    """A package's name from its id, for one outside the workspace members (a path dependency such as
    third-party/fdk-aac, whose rustc warnings cargo shows too): "path+file:///x/fdk-aac#0.1.0", "...#name@0.1.0"
    or the older "name 0.1.0 (path+file:///x)"."""
    if "#" in pid:
        frag = pid.rsplit("#", 1)[1]
        return frag.split("@")[0] if "@" in frag else pid.rsplit("#", 1)[0].rstrip("/").rsplit("/", 1)[-1]
    return pid.split(" ")[0]


def picked(args):
    return any(a in ("-p", "--package") or a.startswith(("--package=", "-p")) and a != "-p" for a in args)


def toolchain():
    """The Rust version the baseline was counted with, which GitHub's jobs install (build.yml)."""
    out = subprocess.run(["rustc", "--version"], cwd=ROOT, capture_output=True, text=True)
    parts = out.stdout.split()
    return parts[1] if out.returncode == 0 and len(parts) > 1 else "unknown"


def clippy_version():
    out = subprocess.run(["cargo", "clippy", "--version"], cwd=ROOT, capture_output=True, text=True)
    return out.stdout.strip() if out.returncode == 0 else "unknown"


def run(args, names):
    """Clippy's exit status, its warnings counted {crate: {lint: n}}, and the rendered text of each, by key."""
    proc = subprocess.Popen(["cargo", "clippy", "--message-format=json"] + args, cwd=ROOT,
                            stdout=subprocess.PIPE, text=True, encoding="utf-8", errors="replace")
    seen, counts, texts = set(), {}, {}
    for line in proc.stdout:
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if msg.get("reason") != "compiler-message":
            continue
        m = msg.get("message") or {}
        spans = [s for s in m.get("spans") or [] if s.get("is_primary")]
        if not spans:  # "N warnings emitted" and other summaries
            continue
        crate = names.get(msg.get("package_id")) or package_name(msg.get("package_id") or "?")
        lint = (m.get("code") or {}).get("code") or "(no lint name)"
        s = spans[0]
        # The same warning comes once per target that builds the file (the lib, and the lib's tests under
        # --all-targets): counted once.
        key = (crate, lint, s.get("file_name"), s.get("line_start"), s.get("column_start"), m.get("message"))
        if key in seen:
            continue
        seen.add(key)
        rendered = m.get("rendered") or m.get("message", "")
        sys.stdout.write(rendered if rendered.endswith("\n") else rendered + "\n")
        if m.get("level") == "warning":
            counts.setdefault(crate, {})
            counts[crate][lint] = counts[crate].get(lint, 0) + 1
            texts.setdefault((crate, lint), []).append(rendered)
    return proc.wait(), counts, texts


def baseline(path, update):
    """This system's baseline. Without the file or its clippy version no rise could be judged: exit 2 before clippy
    runs, except for --update, which writes both."""
    base = {}
    if os.path.exists(path):
        with open(path, encoding="utf-8") as f:
            base = json.load(f)
    if not base.get("clippy") and not update:
        usage("%s: baseline missing or has no clippy version: run --update" % os.path.relpath(path, ROOT))
    base.setdefault("warnings", {})
    return base


def main(argv):
    # Windows' stdout through a pipe (ssh, a GitHub step) is cp1252, which can't write every warning's text.
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    update, system, args = parse(argv)
    path = os.path.join(ROOT, "scripts", "clippy-baseline", system + ".json")
    base = baseline(path, update)
    names = packages()
    scope = linted(args, names)
    version = clippy_version()
    status, counts, texts = run(args, names)
    total = sum(n for lints in counts.values() for n in lints.values())
    if status != 0:
        print("clippy: FAILED (exit %d), a deny-level lint or a build error (above)" % status)
        return status
    # Every crate counted is compared for a rise (a dependency built as a library only can't count more than the
    # baseline); a fall, and --update, only for the crates linted whole: the -p ones, or with --workspace every
    # crate counted, path dependencies outside the members (third-party/) included.
    whole = sorted(set(scope) | (set(counts) if not picked(args) else set()))
    if update:
        for crate in whole:
            if counts.get(crate):
                base["warnings"][crate] = dict(sorted(counts[crate].items()))
            else:
                base["warnings"].pop(crate, None)
        base["warnings"] = dict(sorted(base["warnings"].items()))
        base["clippy"] = version
        base["toolchain"] = toolchain()
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            json.dump(base, f, indent=2)
            f.write("\n")
        print("clippy: baseline %s written: %d warnings in %s (%s)" % (os.path.relpath(path, ROOT), total,
                                                                          ", ".join(whole), version))
        return 0
    known = base["warnings"]
    rises, falls = [], []
    for crate in sorted(set(whole) | set(counts)):
        have, had = counts.get(crate, {}), known.get(crate, {})
        for lint in sorted(set(have) | set(had)):
            n, b = have.get(lint, 0), had.get(lint, 0)
            if n > b:
                rises.append((crate, lint, n, b))
            elif n < b and crate in whole:
                falls.append((crate, lint, n, b))
    same = base.get("clippy") == version
    base_total = sum(n for c in whole for n in known.get(c, {}).values())
    have_total = sum(n for c in whole for n in counts.get(c, {}).values())
    print("clippy: %d warnings, baseline %d (%s, %s)" % (have_total, base_total, system, version))
    py = "python" if system == "windows" else "python3"
    cmd = py + " scripts/clippy-baseline.py --update " + " ".join(args)
    if rises:
        lead = "clippy: FAILED, more warnings than the baseline" if same else \
            "clippy: more warnings than the baseline, not failed: it was counted with %s, this is %s; count it " \
            "again on this system with: %s" % (base.get("clippy"), version, cmd)
        print(lead)
        for crate, lint, n, b in rises:
            print("    %s %s: %d, baseline %d" % (crate, lint, n, b))
        if same:
            print("  Fix the new ones (each is printed above; the last of each lint again below). A warning that "
                  "should stay is allowed in the code with #[allow(...)] and a reason, not by raising the baseline.")
            for crate, lint, n, b in rises:
                sys.stdout.write("--- %s %s ---\n%s" % (crate, lint, texts[(crate, lint)][-1]))
            return 1
    if falls:
        print("clippy: fewer warnings than the baseline; lower it in this PR (run on %s): %s" % (system, cmd))
        for crate, lint, n, b in falls:
            print("    %s %s: %d, baseline %d" % (crate, lint, n, b))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
