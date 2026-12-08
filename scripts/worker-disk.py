#!/usr/bin/env python3
"""Keeps a worker's disk from filling before scripts/check.sh or scripts/mutants.sh builds there.

    worker-disk.py --machine NAME --need-gb N [--on PATH]
                   [--target DIR --cap-gb C [--locks BASE [--keep-locks A,B] [--max-locks M] [--warn-gb W]]]
                   [--sweep DIR --prefix P [--keep A,B] [--dead C,D] [--stale-hours H]]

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
