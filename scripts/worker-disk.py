#!/usr/bin/env python3
"""Keeps a worker's disk from filling before scripts/check.sh or scripts/mutants.sh builds there.

    worker-disk.py --machine NAME --need-gb N [--on PATH]
                   [--target DIR --cap-gb C [--locks BASE [--keep-locks A,B] [--max-locks M] [--warn-gb W]]]
                   [--sweep DIR --prefix P [--keep A,B] [--dead C,D] [--stale-hours H]]
                   [--cache DIR] [--stale-target-hours H] [--hand-cap-gb G]

In this order:
- --target: a build folder over C GB is removed whole, so the next build starts cold. check.sh's shared
  CARGO_TARGET_DIR grew to 65 GB one branch after another and filled the Linux disk (2026-12-06).
- --locks: check.sh builds a branch whose Cargo.lock differs from main's in BASE-<lock>, a folder of its own, since
  switching the shared folder between lock files recompiled most crates each time (Linux runs of 385-399 s against
  about 225, 2026-12-08). A BASE-<lock> folder whose lock no branch on origin has any more (--keep-locks, the Mac's
  list) is removed; without --keep-locks none is. With --max-locks, at most M BASE-<lock> folders stay, this run's own
  counted, the others least recently used first (each run marks its own folder as used): one per open branch held
  three variants, 50 GB, on the Linux disk (2026-12-08). A worker's slot runs one check build at a time, so no other
  build is using them.
- --sweep: removes DIR's entries named P<name>, P<name>.out, .diff or .tmp that a mutants run left behind: at once
  for the names in --dead (their run on the Mac has gone), never for those in --keep (their run is going), and
  others once nothing in them has changed for H hours (24), as check.sh does with its own folders.
- Other build folders beside --target (the folder holding it, ~/.cache, or --cache DIR): a cargo target there
  (CACHEDIR.TAG beside a debug/ or release/ folder) at a folder's top or one level down, other than --target,
  --locks or a lock folder, is a hand-made target, such as a worker's picture-run folder; a nested one goes alone,
  never the folder around it. One is removed once nothing in it has changed for --stale-target-hours (12) and no
  process has a file, its working folder, its program or a mapped library in it; then, while the hand-made targets
  together pass --hand-cap-gb (30), the least recently used idle one goes, never one changed in the last hour.
  Three debug trees of the same workspace took 58 GB on the Linux disk and left it 33 GB free (2026-12-11). Whether
  a process uses one is read from /proc (a process the worker's user can't inspect is not seen, so the hour and
  12 h floors are the guard against it); a folder changed in the last hour counts as in use, with /proc or without.
- Then, while the disk holding --on (or --target, or the current folder) has less than W GB free (--warn-gb, the
  Overlord's warn line) or N, removes the other BASE-<lock> folders, least recently used first, and fails with
  "disk low on NAME" (exit 3) unless N GB are free, so the run stops with the cause named and not with a build's
  "No space left on device".

Links and Windows junctions are removed as links: removing through one would reach the folder it points at (a
worktree's skill junctions lead to the skills library). Python 3.8 or later, on Linux, Windows and the Mac.
"""
import argparse
import os
import re
import shutil
import stat
import sys
import time

GB = 1024 ** 3
REPARSE_POINT = 0x400  # FILE_ATTRIBUTE_REPARSE_POINT: junctions and symbolic links on Windows


def is_link(st):
    return stat.S_ISLNK(st.st_mode) or bool(getattr(st, "st_file_attributes", 0) & REPARSE_POINT)


def walk(path):
    """Yields (path, lstat) for path and everything under it, never through a link."""
    try:
        st = os.lstat(path)
    except OSError:
        return
    yield path, st
    if stat.S_ISDIR(st.st_mode) and not is_link(st):
        try:
            names = os.listdir(path)
        except OSError:
            return
        for name in names:
            yield from walk(os.path.join(path, name))


def size(path):
    return sum(st.st_size for _, st in walk(path) if stat.S_ISREG(st.st_mode))


def newest(path):
    return max((st.st_mtime for _, st in walk(path)), default=0)


def remove(path):
    """Removes path and what it holds, links as links; returns how many entries couldn't be removed."""
    try:
        st = os.lstat(path)
    except OSError:
        return 0
    failed = 0
    if stat.S_ISDIR(st.st_mode) and not is_link(st):
        try:
            names = os.listdir(path)
        except OSError:
            names = []
        for name in names:
            failed += remove(os.path.join(path, name))
    for attempt in range(2):
        try:
            if is_link(st):
                try:
                    os.unlink(path)
                except OSError:
                    os.rmdir(path)  # a junction or a link to a folder on Windows
            elif stat.S_ISDIR(st.st_mode):
                os.rmdir(path)
            else:
                os.unlink(path)
            return failed
        except FileNotFoundError:
            return failed
        except OSError:
            if attempt == 0:
                try:
                    os.chmod(path, stat.S_IWRITE | stat.S_IREAD | (stat.S_IEXEC if stat.S_ISDIR(st.st_mode) else 0))
                except OSError:
                    pass
    return failed + 1


def lock_folders(base, target):
    """[(lock, path)] of the BASE-<lock> folders beside BASE, its own (target) and BASE itself left out."""
    if not base:
        return []
    base = base.rstrip("/\\")
    parent, stem = os.path.dirname(base) or ".", os.path.basename(base) + "-"
    own = os.path.normcase(os.path.abspath(target)) if target else None
    out = []
    for entry in sorted(os.listdir(parent)) if os.path.isdir(parent) else []:
        lock = entry[len(stem):]
        path = os.path.join(parent, entry)
        if (entry.startswith(stem) and re.fullmatch(r"[0-9a-f]{7,40}", lock) and os.path.isdir(path)
                and os.path.normcase(os.path.abspath(path)) != own):
            out.append((lock, path))
    return out


def is_lock_folder(base, path):
    """Whether path is a BASE-<lock> folder, made yet or not."""
    if not base or not path:
        return False
    base = os.path.normcase(os.path.abspath(base.rstrip("/\\")))
    path = os.path.normcase(os.path.abspath(path.rstrip("/\\")))
    return (os.path.dirname(path) == os.path.dirname(base)
            and re.fullmatch(re.escape(os.path.basename(base)) + r"-[0-9a-f]{7,40}", os.path.basename(path)) is not None)


def last_used(path):
    """When a lock folder was last built in: its own time, which each run sets on its folder (a walk of 20 GB is slow)."""
    try:
        return os.stat(path).st_mtime
    except OSError:
        return 0


def recent(path, depth=3):
    """The newest time of path and the folders and files up to DEPTH levels under it: cargo adds files to
    debug/deps and debug/.fingerprint at every build, so their folders' times move, without a walk of 20 GB."""
    best = 0
    level = [path]
    for _ in range(depth + 1):
        nxt = []
        for p in level:
            try:
                st = os.lstat(p)
            except OSError:
                continue
            best = max(best, st.st_mtime)
            if stat.S_ISDIR(st.st_mode) and not is_link(st):
                try:
                    nxt += [os.path.join(p, n) for n in os.listdir(p)]
                except OSError:
                    pass
        level = nxt
    return best


def users(paths, proc="/proc"):
    """{path: True when a process has a file open, its working folder, its program or a mapped library under it};
    None without /proc."""
    if not os.path.isdir(proc):
        return None
    roots = {os.path.realpath(p): p for p in paths}
    found = set()
    for pid in os.listdir(proc):
        if not pid.isdigit():
            continue
        links = [os.path.join(proc, pid, "cwd"), os.path.join(proc, pid, "exe")]
        try:
            with open(os.path.join(proc, pid, "maps")) as maps:   # a program's libraries, mapped from the folder
                for line in maps:
                    to = line.split(None, 5)[5].strip() if len(line.split(None, 5)) == 6 else ""
                    for root, p in roots.items():
                        if to.startswith(root + os.sep):
                            found.add(p)
        except (OSError, ValueError):
            pass
        try:
            links += [os.path.join(proc, pid, "fd", fd) for fd in os.listdir(os.path.join(proc, pid, "fd"))]
        except OSError:
            pass
        for link in links:
            try:
                to = os.readlink(link)
            except OSError:
                continue
            for root, p in roots.items():
                if to == root or to.startswith(root + os.sep):
                    found.add(p)
    return {p: p in found for p in paths}


def is_link_path(path):
    try:
        return is_link(os.lstat(path))
    except OSError:
        return True


def cargo_target(path):
    """Whether path is a cargo target folder: cargo's CACHEDIR.TAG beside a debug/ or release/ folder (other tools,
    such as uv, tag their caches too)."""
    return os.path.isfile(os.path.join(path, "CACHEDIR.TAG")) and any(
        os.path.isdir(os.path.join(path, n)) for n in ("debug", "release"))


def hand_targets(cache, target, base):
    """The cargo targets in CACHE: its folders that are one, or the ones a level down inside them (that inner folder
    alone), TARGET, BASE and BASE's lock folders
    left out."""
    if not cache or not os.path.isdir(cache):
        return []
    skip = {os.path.normcase(os.path.abspath(p.rstrip("/\\"))) for p in (target, base) if p}
    out = []
    for entry in sorted(os.listdir(cache)):
        path = os.path.join(cache, entry)
        try:
            st = os.lstat(path)
        except OSError:
            continue
        if (not stat.S_ISDIR(st.st_mode) or is_link(st) or os.path.normcase(os.path.abspath(path)) in skip
                or is_lock_folder(base, path)):
            continue
        if cargo_target(path):
            out.append(path)
            continue
        try:
            inner = sorted(os.listdir(path))
        except OSError:
            continue
        # Only the target goes, never the folder around it: a checkout, sources or results may sit beside it.
        out += [os.path.join(path, n) for n in inner if not is_link_path(os.path.join(path, n))
                and cargo_target(os.path.join(path, n))]
    return out


def prune_hand_targets(machine, cache, target, base, stale_hours, cap_gb, now=None, proc="/proc"):
    """Removes idle hand-made targets that are stale, then the least recently used idle ones over CAP_GB in all."""
    now = now or time.time()
    folders = hand_targets(cache, target, base)
    if not folders:
        return
    busy = users(folders, proc)
    seen = {p: recent(p) for p in folders}
    # Changed in the last hour counts as in use either way: between a build and the run of what it built nothing is
    # open in the folder, and the worker's next step needs it (the Reviewer's case for the cap, HDM #386).
    idle = lambda p: now - seen[p] > 3600 and (busy is None or not busy[p])
    for p in list(folders):
        if idle(p) and now - seen[p] > stale_hours * 3600:
            used = size(p)
            left = remove(p)
            folders.remove(p)
            print("worker-disk: %s removed %s (%s), a build folder unchanged for %d h and in no process's use%s" % (
                machine, p, gb(used), (now - seen[p]) // 3600, "; %d entries couldn't be removed" % left if left else ""))
    sizes = {p: size(p) for p in folders}
    total = sum(sizes.values())
    for p in sorted(folders, key=lambda p: seen[p]):
        if total <= cap_gb * GB:
            break
        if not idle(p):
            continue
        left = remove(p)
        total -= sizes[p]
        print("worker-disk: %s removed %s (%s), the least recently used idle build folder, while the hand-made ones "
              "passed their %g GB cap%s" % (machine, p, gb(sizes[p]), cap_gb,
                                            "; %d entries couldn't be removed" % left if left else ""))


def names(text):
    return {n for n in (text or "").split(",") if n}


def gb(n):
    return "%.1f GB" % (n / GB)


def main():
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--machine", required=True)
    p.add_argument("--need-gb", type=float, required=True)
    p.add_argument("--on")
    p.add_argument("--target")
    p.add_argument("--cap-gb", type=float)
    p.add_argument("--locks")
    p.add_argument("--keep-locks")
    p.add_argument("--max-locks", type=int)
    p.add_argument("--warn-gb", type=float, default=0)
    p.add_argument("--sweep")
    p.add_argument("--prefix")
    p.add_argument("--keep")
    p.add_argument("--dead")
    p.add_argument("--stale-hours", type=float, default=24)
    p.add_argument("--cache")
    p.add_argument("--stale-target-hours", type=float, default=12)
    p.add_argument("--hand-cap-gb", type=float, default=30)
    p.add_argument("--proc", default="/proc", help=argparse.SUPPRESS)  # tests stand in a fake /proc
    a = p.parse_args()
    if (a.target is None) != (a.cap_gb is None):
        p.error("--target and --cap-gb go together")
    if (a.sweep is None) != (a.prefix is None):
        p.error("--sweep and --prefix go together")

    if a.target and os.path.isdir(a.target):
        used = size(a.target)
        if used > a.cap_gb * GB:
            left = remove(a.target)
            print("worker-disk: %s removed %s (%s, over its %g GB cap)%s" % (
                a.machine, a.target, gb(used), a.cap_gb, "; %d entries couldn't be removed" % left if left else ""))

    if a.target and os.path.isdir(a.target):
        os.utime(a.target)  # used now: the least recently used lock folders go first
    locks = lock_folders(a.locks, a.target)
    if a.keep_locks is not None:
        keep = names(a.keep_locks)
        for lock, path in list(locks):
            if lock not in keep:
                left = remove(path)
                locks.remove((lock, path))
                print("worker-disk: %s removed %s, no open branch's Cargo.lock%s" % (
                    a.machine, path, "; %d entries couldn't be removed" % left if left else ""))

    if a.max_locks is not None and a.locks:
        own = is_lock_folder(a.locks, a.target)   # by name: a branch's first run hasn't made its folder yet
        room = max(a.max_locks - (1 if own else 0), 0)
        locks.sort(key=lambda lp: last_used(lp[1]), reverse=True)
        for lock, path in reversed(locks[room:]):
            left = remove(path)
            print("worker-disk: %s removed %s, over the %d lock folders kept (least recently used first)%s" % (
                a.machine, path, a.max_locks, "; %d entries couldn't be removed" % left if left else ""))
        del locks[room:]

    cache = a.cache or (os.path.dirname(os.path.abspath(a.target.rstrip("/\\"))) if a.target else None)
    prune_hand_targets(a.machine, cache, a.target, a.locks, a.stale_target_hours, a.hand_cap_gb, proc=a.proc)

    if a.sweep and os.path.isdir(a.sweep):
        keep, dead = names(a.keep), names(a.dead)
        stale = time.time() - a.stale_hours * 3600
        for entry in sorted(os.listdir(a.sweep)):
            if not entry.startswith(a.prefix):
                continue
            name = entry[len(a.prefix):]
            for suffix in (".out", ".diff", ".tmp"):
                if name.endswith(suffix):
                    name = name[: -len(suffix)]
                    break
            if not name or name in keep:
                continue
            path = os.path.join(a.sweep, entry)
            if name in dead or newest(path) < stale:
                remove(path)
                print("worker-disk: %s removed %s, left by a mutants run that has gone" % (a.machine, path))

    on = a.on or a.target or "."
    while not os.path.exists(on):
        on = os.path.dirname(os.path.abspath(on))
    free = shutil.disk_usage(on).free
    want = max(a.need_gb, a.warn_gb) * GB
    for lock, path in sorted(locks, key=lambda lp: last_used(lp[1])):
        if free >= want:
            break
        remove(path)
        print("worker-disk: %s removed %s, the least recently used other lock folder, for room (%s free, under the %g GB "
              "warn line or the %g GB a build needs)" % (a.machine, path, gb(free), a.warn_gb, a.need_gb))
        free = shutil.disk_usage(on).free
    if free < a.need_gb * GB:
        print("disk low on %s: %s free on %s, a build here needs %g GB; free some space there" % (
            a.machine, gb(free), os.path.abspath(on), a.need_gb), file=sys.stderr)
        return 3
    return 0


if __name__ == "__main__":
    sys.exit(main())
