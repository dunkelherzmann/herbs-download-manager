#!/usr/bin/env python3
"""Checks an Edge Add-ons package (scripts/edge-store-package.sh makes it) before dunkelherzmann uploads it.

    edge-store-check.py PACKAGE.zip [--against-store]

The manifest parses and is at the zip's root; `key` and `background.scripts`, which the store refused (2026-11-25),
and `update_url` are gone; every file the manifest names is in the zip; its icons are PNGs whose pixels match the size
they're listed under; nothing hidden (.DS_Store, .git) is packed. With --against-store it asks Edge Add-ons which
version is live (the store's public product details) and fails unless the package's version is higher.
Prints one line per check and exits 1 on the first failure.
"""
import json
import posixpath
import re
import struct
import sys
import urllib.request
import zipfile

STORE_ID = "claljmehooppmcegokpkiffgknfdknao"  # the listing's CRX id (docs/edge-add-ons.md)


def fail(why):
    print(f"edge-store-check: FAIL: {why}")
    sys.exit(1)


def png_size(data):
    if data[:8] != b"\x89PNG\r\n\x1a\n" or data[12:16] != b"IHDR":
        return None
    return struct.unpack(">II", data[16:24])


def packed_path(page, ref):
    """The zip's name for what a page loads (`./x.js?v=1` beside `a/page.html` is `a/x.js`), or None for a web
    address, a data: or javascript: link, or an anchor in the page."""
    ref = ref.split("#")[0].split("?")[0].strip()
    if not ref or re.match(r"^[a-zA-Z][a-zA-Z0-9+.-]*:", ref) or ref.startswith("//"):
        return None
    base = "" if ref.startswith("/") else posixpath.dirname(page.lstrip("/"))
    return posixpath.normpath(posixpath.join(base, ref.lstrip("/")))


def version_key(v):
    """1.43 and 1.43.0 are the same version."""
    parts = [int(p) for p in v.split(".")]
    return tuple(parts + [0] * (4 - len(parts)))


def main():
    args = sys.argv[1:]
    if not args or args[0].startswith("-"):
        print(__doc__)
        sys.exit(1)
    package, against_store = args[0], "--against-store" in args[1:]
    z = zipfile.ZipFile(package)
    names = set(z.namelist())
    if "manifest.json" not in names:
        fail("manifest.json isn't at the zip's root")
    try:
        m = json.loads(z.read("manifest.json"))
    except ValueError as e:
        fail(f"manifest.json doesn't parse: {e}")
    print(f"edge-store-check: manifest parses, version {m.get('version')}, manifest_version {m.get('manifest_version')}")
    if m.get("manifest_version") != 3:
        fail("manifest_version isn't 3")
    version = str(m.get("version", ""))
    parts = version.split(".")
    if not (1 <= len(parts) <= 4 and all(p.isdigit() and int(p) <= 65535 and (p == "0" or not p.startswith("0")) for p in parts)):
        fail(f"version {version!r} isn't 1 to 4 dot-separated numbers")
    for field in ("key", "update_url"):
        if field in m:
            fail(f"the manifest still has {field!r}, which the store refuses")
    if "scripts" in m.get("background", {}):
        fail("the manifest still has background.scripts, which the store refuses")
    hidden = sorted(n for n in names if any(p.startswith(".") or p == "__MACOSX" for p in n.split("/") if p))
    if hidden:
        fail(f"hidden files packed: {hidden}")

    wanted = []
    bg = m.get("background", {})
    if "service_worker" in bg:
        wanted.append(bg["service_worker"])
    for cs in m.get("content_scripts", []):
        wanted += cs.get("js", []) + cs.get("css", [])
    for war in m.get("web_accessible_resources", []):
        wanted += war.get("resources", [])
    action = m.get("action", {})
    pages = [action.get("default_popup"), m.get("options_ui", {}).get("page"), m.get("options_page"),
             m.get("side_panel", {}).get("default_path")]
    wanted += [p.split("?")[0].split("#")[0] for p in pages if p]
    icons = dict(m.get("icons", {}))
    icons.update({f"action {k}": v for k, v in action.get("default_icon", {}).items()} if isinstance(action.get("default_icon"), dict) else {})
    wanted += list(icons.values())
    missing = sorted({w for w in wanted if w.lstrip("/") not in names})
    if missing:
        fail(f"files the manifest names aren't in the zip: {missing}")
    print(f"edge-store-check: all {len(set(wanted))} files the manifest names are in the zip ({len(names)} files)")
    # Each page the manifest names loads its scripts and styles from the zip too.
    for page in [p for p in set(wanted) if p.endswith(".html")]:
        text = z.read(page.lstrip("/")).decode("utf-8", "replace")
        for ref in re.findall(r'(?:src|href)\s*=\s*["\']([^"\']+)["\']', text):
            path = packed_path(page, ref)
            if path is not None and path not in names:
                fail(f"{page} loads {ref}, which isn't in the zip")
    for label, path in icons.items():
        size = png_size(z.read(path.lstrip("/")))
        if size is None:
            fail(f"icon {path} isn't a PNG")
        want = int(label.split()[-1])
        if size != (want, want):
            fail(f"icon {path} is {size[0]}x{size[1]}, listed as {want}")
    for need in ("16", "32", "48", "128"):
        if need not in m.get("icons", {}):
            fail(f"no {need} px icon in the manifest's icons")
    print(f"edge-store-check: icons are PNGs of their listed sizes ({', '.join(sorted(m['icons'], key=int))} px; toolbar {', '.join(action.get('default_icon', {}))} px)")

    if against_store:
        url = f"https://microsoftedge.microsoft.com/addons/getproductdetailsbycrxid/{STORE_ID}"
        try:
            live = json.load(urllib.request.urlopen(url, timeout=20)).get("version", "")
        except Exception as e:  # noqa: BLE001 - any failure means the comparison wasn't made
            fail(f"couldn't ask Edge Add-ons for the live version: {e}")
        if not live:
            fail("Edge Add-ons answered without a version")
        if version_key(version) <= version_key(live):
            fail(f"version {version} isn't higher than the store's live {live}")
        print(f"edge-store-check: version {version} is higher than the store's live {live}")
    print(f"edge-store-check: passed {package}")


main()
