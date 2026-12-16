#!/usr/bin/env python3
"""docs-only.py: exit 0 when every path on stdin (one per line, at least one) is a doc; 1 when one isn't, or on any
doubt. Run from the repository's root, at the commit that holds the files.

Run manually to check a local diff, for example
    git diff --name-only origin/main...HEAD | python3 scripts/docs-only.py
This helper never skips checks in land.sh or changes a GitHub workflow.

A doc is bugs.md, enhancements.md or one of their fragments (bugs.d/*.md, enhancements.d/*.md), or a .md file at the
root or under docs/ or design/ that no build reads: not a notice or licence (they ship in the app), and its name is in
no file other than Markdown outside a comment line or a web link (`include_str!("../HELP.md")`, `cat docs/x.md`).
Standard library only.
"""
import re
import subprocess
import sys

TRACKER = re.compile(r"^(bugs|enhancements)(\.md|\.d/[^/]+\.md)$")
DOC_DIRS = ("docs/", "design/")
SHIPPED = re.compile(r"(NOTICE|LICEN[CS]E|COPYING)", re.I)
COMMENT = re.compile(r"^\s*(#|//|/\*|\*(\s|$)|;|--|<!--|rem\b|::)", re.I)
PASCAL = re.compile(r"^\s*(\{|\(\*)")  # comments only in Inno Setup and Pascal files
URL = re.compile(r"https?://\S+")


def read_by_code(name):
    word = re.compile(r"(^|[^A-Za-z0-9_.-])" + re.escape(name) + r"($|[^A-Za-z0-9_-])")
    r = subprocess.run(["git", "grep", "-F", "-e", name, "HEAD", "--", ":!*.md", ":!*.MD"], capture_output=True, text=True)
    if r.returncode not in (0, 1):  # 1: no line has it
        raise RuntimeError(r.stderr.strip())
    for hit in r.stdout.splitlines():
        _, path, line = hit.split(":", 2)  # HEAD:path:line
        comment = COMMENT.match(line) or path.lower().endswith((".iss", ".pas")) and PASCAL.match(line)
        if word.search(URL.sub("", line)) and not comment:
            return True
    return False


def is_doc(path):
    if TRACKER.match(path):
        return True
    name = path.rsplit("/", 1)[-1]
    if not name.lower().endswith(".md") or SHIPPED.search(name):
        return False
    if "/" in path and not path.startswith(DOC_DIRS):
        return False
    return not read_by_code(name)


def main():
    paths = [p for p in sys.stdin.read().splitlines() if p.strip()]
    try:
        code = [p for p in paths if not is_doc(p)]
    except Exception as e:  # git missing, not a repository: not sure, so not docs-only
        print(f"docs-only.py: {e}", file=sys.stderr)
        return 1
    if not paths or code:
        print("not docs-only: " + (", ".join(code[:5]) if code else "no file changed"), file=sys.stderr)
        return 1
    print(f"docs only ({len(paths)} files)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
