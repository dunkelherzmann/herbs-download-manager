#!/usr/bin/env python3
"""Rough phone mockups of the misterdownloadmanager features approved on 2026-12-07, Android only:
  round 1: Android's Open with panel listing Herb's DM, then New download for a file link handed over; Settings ▸
           Scheduler's "Start on time: not allowed" row with Allow…; Settings ▸ Network's Secure DNS;
  round 2: New download for a torrent (and a magnet link's wait), a torrent's screen ▸ Files, Settings ▸ Files'
           unpack rows.

Draws with ../phone/mockups.py's helpers, greys and sizes (the approved phone redraw), light (NAME.svg) and dark
(NAME-dark.svg). Orange "P" pills are the rows of README.md here; orange numbers in circles are the Elements of
../phone/README.md.
Usage: python3 mockups.py OUTDIR
"""
import importlib.util
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("phone", os.path.join(os.path.dirname(HERE), "phone", "mockups.py"))
ph = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ph)

LIGHT, DARK, PW, PH, SB, TITLE, PY = ph.LIGHT, ph.DARK, ph.PW, ph.PH, ph.SB, ph.TITLE, ph.PY
tw, wrap = ph.tw, ph.wrap


def pb(p, x, y, label):
    """An orange pill: a row of README.md here. Drawn over everything."""
    o, p.o = p.o, p.late
    w = max(20, tw(label, 10.5) * 1.1 + 10)
    p.r(x - w / 2, y - 9, w, 18, p.c["badge"], rx=9)
    p.t(x, y + 4, label, 10.5, "#ffffff", "middle", bold=True)
    p.o = o


MAGNET = ("magnet:?xt=urn:btih:9f3c41d2a07be5c0e81f44a9b3d6c2e7a5f01b88&dn=Blender+Open+Movies"
          "&tr=udp%3A%2F%2Ftracker.example.org%3A1337%2Fannounce&tr=https%3A%2F%2Ftracker.example.net%2Fannounce"
          "&tr=udp%3A%2F%2Fold.example.com%3A80%2Fannounce")
ISO = "https://releases.example.org/24.04/ubuntu-24.04.2-desktop-amd64.iso"


def char_lines(s, size, width):
    """A link has no spaces: it wraps at the field's edge, character by character, never cut with …"""
    out, cur = [], ""
    for ch in s:
        if tw(cur + ch, size) * 1.08 > width and cur:
            out.append(cur)
            cur = ch
        else:
            cur += ch
    return out + [cur]


def link_field(p, x, y, w, label, text, trailing="paste", size=14):
    """The approved outlined field, growing a line at a time so the whole link stays inside. Returns its height."""
    c = p.c
    lines = char_lines(text, size, w - 64)
    h = 22 + 19 * len(lines)
    p.r(x, y, w, h, c["field"], c["line"], rx=8)
    p.r(x + 10, y - 7, tw(label, 11.5) + 8, 12, c["sheet"])
    p.t(x + 14, y + 3, label, 11.5, c["dim"])
    for i, ln in enumerate(lines):
        p.t(x + 14, y + 26 + 19 * i, ln, size)
    if trailing:
        p.g(trailing, x + w - 26, y + 26, c["text"], 0.9)
    return h


def add_body(p, X, ys, link):
    """../phone's add_sheet_body, with the Link field wrapped (it grows) instead of cut."""
    c = p.c
    x, w = X + 20, PW - 40
    y = ys + 8
    y += link_field(p, x, y, w, "Link", link) + 18
    p.t(x + 2, y + 18, "Mirrors", 14.5)
    p.t(x + 2, y + 37, "none · other servers with the same file", 12, c["dim"])
    ph.button(p, X + PW - 20 - 84, y + 4, "+ Add", "outlined", w=84, h=36)
    y += 60
    ph.field(p, x, y, w, "Name", "ubuntu-24.04.2-desktop-amd64.iso")
    y += 70
    ph.field(p, x, y, w, "Save to", "Download", trailing="folder")
    y += 70
    p.t(x + 2, y + 24, "Connections", 14.5)
    sx = X + PW - 20 - 132
    p.r(sx, y + 2, 132, 36, stroke=c["line"], rx=18, sw=1.2)
    p.g("minus", sx + 22, y + 20, c["text"], 0.8)
    p.t(sx + 66, y + 25, "32", 15, anchor="middle", bold=True)
    p.g("plus", sx + 110, y + 20, c["text"], 0.7)
    y += 52
    p.t(x + 2, y + 18, "4.0 GB, resumable", 12.5, c["dim"])
    y += 34
    p.l(X, y, X + PW, y, c["line"])
    y += 12
    ph.button(p, X + 12, y, "Cancel", "text", w=80)
    ph.button(p, X + PW - 20 - 110 - 8 - 124, y, "Add to queue", "outlined", w=124)
    ph.button(p, X + PW - 20 - 110, y, "Download", "filled", w=110)
    return y + 40


def switch(p, X, y, on):
    c = p.c
    p.r(X + PW - 64, y, 44, 24, c["acc"] if on else c["btn"], rx=12)
    p.circ(X + PW - 32 if on else X + PW - 52, y + 12, 9, "#ffffff")


def set_rows(p, X, y, rows):
    """Settings rows as ../phone's Settings draws them: a group's name in the accent, a row's label over its value, a
    switch at the right. rows: (label, value) with value None (a group), "sw0"/"sw1", (on, line) or a string.
    Returns the y of each label and the end."""
    c = p.c
    ys = {}
    for lab, val in rows:
        ys[lab] = y
        if val is None:
            p.t(X + 16, y + 26, lab, 13, c["acc"], bold=True)
            y += 36
        elif isinstance(val, tuple):
            on, desc = val
            lines = wrap(desc, 12, PW - 96)
            p.t(X + 16, y + 28, lab, 15)
            for i, ln in enumerate(lines):
                p.t(X + 16, y + 47 + 16 * i, ln, 12, c["dim"])
            switch(p, X, y + 20, on)
            y += 46 + 16 * len(lines)
        elif val in ("sw0", "sw1"):
            p.t(X + 16, y + 30, lab, 15)
            switch(p, X, y + 12, val == "sw1")
            y += 48
        else:
            p.t(X + 16, y + 24, lab, 15)
            p.t(X + 16, y + 43, val, 12.5, c["dim"])
            y += 53
    return ys, y


def settings_screen(p, X, Y, rows):
    y0 = Y + SB + TITLE + 4
    ys, y = set_rows(p, X, y0, rows)
    ph.status_bar(p, X, Y)
    ph.title_row(p, X, Y, "Settings")
    ph.gesture_bar(p, X, Y)
    return ys, y


# ---------------------------------------------------------------- Open with, then New download

def open_with(c):
    p = ph.new_pic(c, 2)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "1. A browser's Open with: Android's panel"))
    ph.browser_page(p, X, Y)
    ph.scrim(p, X, Y)
    sh = 64 + 56 + 104 + 16 + 56
    ys = ph.sheet_top(p, X, Y + PH - ph.INSET - sh)
    p.t(X + 20, ys - 20, "Open with", 17, bold=True)
    for i, ln in enumerate(char_lines(ISO, 12, PW - 40)):
        p.t(X + 20, ys + 2 + 16 * i, ln, 12, c["dim"])
    y = ys + 46
    for i, lab in enumerate(["Herb's DM", "Browser", "Files", "Other app"]):
        cx = X + 52 + i * 86
        if i == 0:
            ph.app_icon(p, cx, y + 30, 52)
            p.circ(cx, y + 30, 31, stroke=c["acc"], sw=2.5)
        else:
            p.circ(cx, y + 30, 26, c["surf"], c["line"])
        p.t(cx, y + 76, lab, 12.5, c["text"], "middle", bold=i == 0)
    pb(p, X + 90, y + 4, "P1")
    y += 104 + 16
    ph.button(p, X + PW - 20 - 96 - 8 - 112, y, "Just once", "filled", w=112)
    ph.button(p, X + PW - 20 - 96, y, "Always", "text", w=96)
    ph.gesture_bar(p, X, Y)

    X = ph.px(1)
    ph.phone(p, X, Y, ph.cap(c, "2. …a file: New download over Downloads"))
    ph.downloads_tab(p, X, Y, badges=False)
    ph.scrim(p, X, Y)
    top = Y + ph.ADD_TOP - 19
    ys = ph.sheet_top(p, X, top, "New download")
    add_body(p, X, ys, ISO)
    pb(p, X + 200, top + 40, "P2")
    ph.gesture_bar(p, X, Y)
    ph.save(p, "open-with")


# ---------------------------------------------------------------- Scheduler: start on time

SCHED = [("Scheduler", None), ("Start the queue at", "01:00"), ("Stop the queue at", "Off"), ("Days", "Every day")]
AFTER = [("Logins and servers", None), ("Site logins", "4 saved, encrypted"),
         ("Server limits", "1 server limits connections"), ("Network", None), ("Only on Wi-Fi", "sw0"),
         ("Secure DNS", "Off")]
BEFORE = [("Streams", None), ("Video quality", "Highest"), ("Audio language", "The stream's own"),
          ("Subtitles", "None")]


def exact_row(p, X, y):
    """The row under the times while Android doesn't let the app start on time: what's wrong, why it matters, Allow…"""
    c = p.c
    p.r(X, y, PW, 1, c["line"])
    p.g("bell", X + 28, y + 26, c["red"], 0.9)
    p.t(X + 52, y + 30, "Start on time: not allowed", 15)
    lines = wrap("Without it, Android may start the queue up to an hour late, or only when you next open the app", 12,
                 PW - 52 - 110)
    for i, ln in enumerate(lines):
        p.t(X + 52, y + 49 + 16 * i, ln, 12, c["dim"])
    ph.button(p, X + PW - 16 - 90, y + 16, "Allow…", "tonal", w=90, h=36)
    h = 56 + 16 * len(lines)
    p.l(X, y + h, X + PW, y + h, c["line"], 0.8)
    return y + h


def settings_scheduler(c):
    p = ph.new_pic(c, 3)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "1. A start time on, the permission missing"))
    ys, y = set_rows(p, X, Y + SB + TITLE + 4, BEFORE + SCHED)
    y = exact_row(p, X, y)
    pb(p, X + PW - 60, ys["Days"] + 66, "P3")
    set_rows(p, X, y, AFTER[:3])
    ph.status_bar(p, X, Y)
    ph.title_row(p, X, Y, "Settings")
    ph.gesture_bar(p, X, Y)

    X = ph.px(1)
    ph.phone(p, X, Y, ph.cap(c, "2. Allow… opens Android's own page"))
    ph.status_bar(p, X, Y)
    ph.title_row(p, X, Y, "Alarms & reminders")
    y = Y + SB + TITLE + 20
    ph.app_icon(p, X + PW / 2, y + 30, 56)
    p.t(X + PW / 2, y + 84, "Herb's DM", 17, anchor="middle", bold=True)
    y += 110
    p.r(X + 16, y, PW - 32, 64, c["surf"], rx=20)
    p.t(X + 36, y + 37, "Allow setting alarms and reminders", 15)
    p.r(X + PW - 80, y + 20, 44, 24, c["btn"], rx=12)
    p.circ(X + PW - 68, y + 32, 9, "#ffffff")
    y += 90
    p.t(X + 20, y, "(Android's own explanation of the permission)", 12.5, c["faint"], italic=True)
    pb(p, X + PW - 40, Y + SB + TITLE + 140, "P4")
    ph.gesture_bar(p, X, Y)

    X = ph.px(2)
    ph.phone(p, X, Y, ph.cap(c, "3. Back, once allowed: the row is gone"))
    settings_screen(p, X, Y, BEFORE + SCHED + AFTER)
    ph.save(p, "settings-scheduler")


# ---------------------------------------------------------------- Network: Secure DNS

NET = AFTER + [("Browser", None), ("Search engine", "Google"), ("Text size", "100%, as the phone's")]
DNS_OFF = ("Names are looked up by Android, as other apps do (encrypted when Android's Private DNS is on, which "
           "covers every app). The others ask that provider over HTTPS")


def settings_network(c):
    """Secure DNS, off by default, in the Network group; its choices as the approved single-choice dialog."""
    p = ph.new_pic(c, 3)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "1. Settings ▸ Network: Secure DNS"))
    ys, _ = settings_screen(p, X, Y, NET)
    pb(p, X + PW - 40, ys["Secure DNS"] + 20, "P5")

    X = ph.px(1)
    ph.phone(p, X, Y, ph.cap(c, "2. Tapped: the choices"))
    settings_screen(p, X, Y, NET)
    ph.scrim(p, X, Y)
    ph.dialog(p, X, Y, "Secure DNS", options=[
        ("Off", DNS_OFF, True), ("Cloudflare (1.1.1.1)", "", False), ("Google (8.8.8.8)", "", False),
        ("Quad9 (9.9.9.9)", "", False), ("Custom…", "", False)], buttons=[("Cancel", "text")])
    pb(p, X + PW - 48, Y + SB + 56 + 32, "P5")
    ph.gesture_bar(p, X, Y)

    X = ph.px(2)
    ph.phone(p, X, Y, ph.cap(c, "3. Custom…: an address that can't be reached"))
    settings_screen(p, X, Y, NET)
    ph.scrim(p, X, Y)
    dx, dw, dy = X + 24, PW - 48, Y + SB + 56 + 20
    addr = ["https://dns.example.com/", "dns-query"]     # a long address wraps after a slash, never cut
    err = wrap("Couldn't reach dns.example.com: it stays Off", 12, dw - 48)
    fh = 22 + 20 * len(addr)
    h = 70 + fh + 12 + 16 * len(err) + 20 + 40 + 20
    p.r(dx, dy, dw, h, c["sheet"], rx=24)
    p.t(dx + 24, dy + 44, "Custom secure DNS", 18, bold=True)
    p.r(dx + 20, dy + 70, dw - 40, fh, c["field"], c["red"], rx=8, sw=2)
    p.r(dx + 30, dy + 63, tw("Address", 11.5) + 8, 12, c["sheet"])
    p.t(dx + 34, dy + 73, "Address", 11.5, c["red"])
    for i, ln in enumerate(addr):
        p.t(dx + 34, dy + 96 + 20 * i, ln, 14)
    y = dy + 70 + fh + 12
    for i, ln in enumerate(err):
        p.t(dx + 34, y + 12 + 16 * i, ln, 12, c["red"])
    y += 16 * len(err) + 20
    ph.button(p, dx + dw - 20 - 80, y, "OK", "filled", w=80)
    ph.button(p, dx + dw - 20 - 80 - 8 - 96, y, "Cancel", "text", w=96)
    pb(p, dx + dw - 16, dy + 70, "P6")
    ph.gesture_bar(p, X, Y)
    ph.save(p, "settings-network")


# ---------------------------------------------------------------- torrents

TREE = [  # depth, kind, name, size, ticked, open, progress
    (0, "dir", "Sprite Fright", "1.9 GB", True, True, .62),
    (1, "MP4", "sprite-fright-4k.mp4", "1.8 GB", True, None, .6),
    (1, "SRT", "sprite-fright.srt", "48 KB", True, None, 1),
    (0, "dir", "Charge", "1.7 GB", "some", True, .3),
    (1, "MP4", "charge-1080p.mp4", "0.9 GB", True, None, .3),
    (1, "MP4", "charge-4k.mp4", "0.8 GB", False, None, 0),
    (0, "dir", "Wing It! · 5 files", "1.0 GB", True, False, .05),
    (0, "TXT", "README.txt", "2 KB", False, None, 0),
]


def tick(p, x, y, on):
    c = p.c
    if on == "some":
        p.r(x, y, 20, 20, c["acc"], rx=4)
        p.l(x + 5, y + 10, x + 15, y + 10, "#ffffff", 2.2, "round")
    else:
        ph.checkbox(p, x, y, on, "")


def tree_rows(p, X, y, progress=False, row_h=48):
    c = p.c
    for d, kind, name, size, on, op, frac in TREE:
        ix = X + 12 + d * 24
        if kind == "dir":
            p.g("down" if op else "chev", ix + 8, y + row_h / 2, c["dim"], 0.8)
        tick(p, ix + 22, y + row_h / 2 - 10, on)
        if kind == "dir":
            p.g("folder", ix + 64, y + row_h / 2, c["dim"], 0.9)
        else:
            p.ftile(ix + 64, y + row_h / 2, kind)
        nx = ix + 84
        col = c["text"] if on else c["dim"]
        if progress:
            p.t(nx, y + 20, name, 14, col, maxw=X + PW - 16 - nx)
            if on:
                ph.segbar(p, nx, y + 28, X + PW - 16 - nx, 3, [(frac, "ok" if frac >= 1 else "acc"), (1 - frac, "gap")])
                p.t(nx, y + 46, f"{size} · {round(frac * 100)}%", 12, c["dim"])
            else:
                p.t(nx, y + 42, f"{size} · Skipped", 12, c["faint"])
        else:
            p.t(nx, y + row_h / 2 - 2, name, 14, col, maxw=X + PW - 16 - nx)
            p.t(nx, y + row_h / 2 + 15, size, 12, c["dim"])
        y += row_h
        p.l(nx, y, X + PW, y, c["line"], 0.6)
    return y


def torrent_sheet(c):
    p = ph.new_pic(c, 2)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "1. A magnet link: details from peers"))
    ph.downloads_tab(p, X, Y, badges=False)
    ph.scrim(p, X, Y)
    top = Y + PH - ph.INSET - 480
    ys = ph.sheet_top(p, X, top, "New download")
    cy = ys + 8 + link_field(p, X + 20, ys + 8, PW - 40, "Link", MAGNET) + 60
    p.circ(X + PW / 2, cy, 12, stroke=c["line"], sw=3)
    p.path(f"M{X + PW / 2},{cy - 12} A12 12 0 0 1 {X + PW / 2 + 12},{cy}", stroke=c["acc"], sw=3)
    p.t(X + PW / 2, cy + 40, "Getting the torrent's details from peers…", 14, anchor="middle")
    p.t(X + PW / 2, cy + 60, "Up to a minute", 12.5, c["dim"], "middle")
    pb(p, X + PW - 40, top + 40, "P7")
    by = Y + PH - ph.INSET - 52
    p.l(X, by - 12, X + PW, by - 12, c["line"])
    ph.button(p, X + 12, by, "Cancel", "text", w=80)
    ph.button(p, X + PW - 20 - 110 - 8 - 124, by, "Add to queue", "outlined", w=124, dim=True)
    ph.button(p, X + PW - 20 - 110, by, "Download", "outlined", w=110, dim=True)
    ph.gesture_bar(p, X, Y)

    X = ph.px(1)
    ph.phone(p, X, Y, ph.cap(c, "2. The torrent's files, ticked"))
    ph.downloads_tab(p, X, Y, badges=False)
    ph.scrim(p, X, Y)
    top = Y + SB + 40
    ys = ph.sheet_top(p, X, top, "New download")
    y = ys - 6
    p.t(X + 20, y + 14, "Blender Open Movies", 15, bold=True)
    p.t(X + 20, y + 33, "4.6 GB · 14 files", 12.5, c["dim"])
    y += 44
    p.l(X, y, X + PW, y, c["line"], 0.8)
    y = tree_rows(p, X, y)
    p.t(X + 20, y + 22, "12 of 14 files · 3.8 GB", 13, c["dim"])
    pb(p, X + PW - 40, ys - 30, "P7")
    y += 40
    ph.field(p, X + 20, y, PW - 40, "Save to", "Download/Blender Open Movies", trailing="folder")
    by = Y + PH - ph.INSET - 52
    p.l(X, by - 12, X + PW, by - 12, c["line"])
    ph.button(p, X + 12, by, "Cancel", "text", w=80)
    ph.button(p, X + PW - 20 - 110 - 8 - 124, by, "Add to queue", "outlined", w=124)
    ph.button(p, X + PW - 20 - 110, by, "Download", "filled", w=110)
    ph.gesture_bar(p, X, Y)
    ph.save(p, "torrent-sheet")


TTABS = ["Info", "Files", "Peers", "Trackers", "Options"]


def torrent_top(p, X, Y, sel):
    c = p.c
    ph.status_bar(p, X, Y, notif=True)
    ph.title_row(p, X, Y, "Blender Open Movies", sub="Downloading")
    y = Y + SB + TITLE + 16
    parts = [(0.05, "ok"), (0.03, "gap"), (0.06, "ok"), (0.02, "acc"), (0.07, "gap"), (0.08, "ok"), (0.1, "gap"),
             (0.05, "ok"), (0.02, "acc"), (0.12, "gap"), (0.1, "ok"), (0.3, "gap")]
    ph.segbar(p, X + 16, y, PW - 32, 16, parts, rx=4)
    y += 52
    p.t(X + 16, y, "38%", 26, bold=True)
    p.t(X + 84, y - 4, "1.4 GB of 3.8 GB · 11 min left", 14.5)
    p.t(X + 84, y + 15, "↓ 2.1 MB/s · ↑ 180 KB/s · 14 peers", 13, c["dim"])
    y += 30
    p.l(X, y, X + PW, y, c["line"], 0.8)
    # five tabs: the row scrolls sideways when they don't fit
    ws = [tw(n, 14) * 1.1 + 22 for n in TTABS]      # each tab as wide as its name: all five fit 360 dp
    gap = (PW - sum(ws)) / len(TTABS)
    tx = X + gap / 2
    for i, (n, wn) in enumerate(zip(TTABS, ws)):
        cx = tx + wn / 2
        p.t(cx, y + 26, n, 14, c["text"] if i == sel else c["dim"], "middle", bold=(i == sel))
        if i == sel:
            p.r(cx - tw(n, 14) / 2 - 4, y + 40, tw(n, 14) + 8, 3, c["text"], rx=1.5)
        tx += wn + gap
    p.l(X, y + 43, X + PW, y + 43, c["line"])
    y += 44
    return y


def torrent_files(c):
    p = ph.new_pic(c, 1)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "A torrent's screen ▸ Files"))
    y = torrent_top(p, X, Y, 1)
    pb(p, X + PW - 24, y - 54, "P8")
    tree_rows(p, X, y, progress=True, row_h=56)
    ph.action_bottom(p, X, Y, ph.DETAIL_ACTIONS, tabs=ph.TABS_N + 1)
    ph.gesture_bar(p, X, Y)

    ph.save(p, "torrent-files")


def torrent_options(c):
    p = ph.new_pic(c, 1)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "A torrent's screen ▸ Options: no checksum"))
    y = torrent_top(p, X, Y, 4)
    y += 10
    p.t(X + 16, y + 26, "Speed limit", 15)
    p.r(X + PW - 64, y + 12, 44, 24, c["btn"], rx=12)
    p.circ(X + PW - 52, y + 24, 9, "#ffffff")
    y += 46
    ph.field(p, X + 16, y, 150, "Limit to", "10", dim_value=True, bg=c["bg"])
    ph.field(p, X + 178, y, PW - 194, "Unit", "MB/s", trailing="down", dim_value=True, bg=c["bg"])
    y += 76
    for i, ln in enumerate(wrap("No checksum to set: every piece is checked against the torrent's hash as it arrives.",
                                12.5, PW - 32)):
        p.t(X + 16, y + 18 * i, ln, 12.5, c["dim"])
    pb(p, X + PW - 24, y - 140, "P10")
    ph.action_bottom(p, X, Y, ph.DETAIL_ACTIONS, tabs=ph.TABS_N + 1)
    ph.gesture_bar(p, X, Y)
    ph.save(p, "torrent-options")


# ---------------------------------------------------------------- an archive's password

# the list behind: the finished archive asking is the Photos.zip row below the dialog
ARCH_ROWS = [("ZIP", "Photos.zip", "2.2 GB · Finished 09:14", "done", None, None) if r[1].startswith("photos-backup")
             else r for r in ph.ROWS if r[3] != "run"][:6]


def archive_password(c):
    """The approved dialog (near the top, Cancel-style text button and a filled default), with a password field;
    the keyboard open under it."""
    p = ph.new_pic(c, 2)
    Y = PY
    for i, wrong in enumerate((False, True)):
        X = ph.px(i)
        ph.phone(p, X, Y, ph.cap(c, ("1. A finished archive asks for its password",
                                     "2. A wrong one: asked again")[i]))
        ph.status_bar(p, X, Y, notif=True)
        ph.downloads_title(p, X, Y)
        ph.main_list(p, X, Y, rows=ARCH_ROWS, badges=False)
        ph.downloads_tab_bottom(p, X, Y)
        ph.scrim(p, X, Y)
        ph.keyboard(p, X, Y)
        dx, dw, dy = X + 24, PW - 48, Y + SB + 56 + 20
        lines = wrap("Type it to unpack the archive. Skip leaves it packed.", 14, dw - 48)
        h = 196 + 20 * len(lines) + (22 if wrong else 0)
        p.r(dx, dy, dw, h, c["sheet"], rx=24)
        p.t(dx + 24, dy + 44, "Photos.zip needs a password", 18, bold=True)
        y = dy + 60
        for ln in lines:
            p.t(dx + 24, y + 16, ln, 14, c["dim"])
            y += 20
        y += 16
        p.r(dx + 20, y, dw - 40, 52, c["field"], c["red"] if wrong else c["acc"], rx=8, sw=2)
        p.r(dx + 30, y - 7, tw("Password", 11.5) + 8, 12, c["sheet"])
        p.t(dx + 34, y + 3, "Password", 11.5, c["red"] if wrong else c["acc"])
        p.t(dx + 34, y + 32, "•••••••" if wrong else "••••", 16)
        p.g("eye", dx + dw - 46, y + 26, c["dim"], 0.9)
        y += 52
        if wrong:
            p.t(dx + 34, y + 18, "Wrong password: 2 tries left", 12, c["red"])
            y += 22
        y += 20
        ph.button(p, dx + dw - 20 - 96, y, "Unpack", "filled", w=96)
        ph.button(p, dx + dw - 20 - 96 - 8 - 80, y, "Skip", "text", w=80)
        pb(p, dx + dw - 16, dy + 10, "P11")
        ph.gesture_bar(p, X, Y)
    ph.save(p, "archive-password")


# ---------------------------------------------------------------- Files: unpacking

FILES = [("Retries per source", "5"), ("When a file exists", "Ask"), ("Files", None), ("Look for checksum files", "sw1"),
         ("Keep the server's date", "sw0"), ("Show thumbnails", "sw1"),
         ("Unpack archives when they finish", (True, "Zip, 7z, rar and tar files, into a folder beside them with "
                                               "their name")), ("Then the archive", "Stays"),
         ("Notifications", None), ("When a download finishes", "sw1")]


def settings_files(c):
    p = ph.new_pic(c, 2)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "1. Settings ▸ Files: unpacking archives"))
    ys, _ = settings_screen(p, X, Y, FILES)
    pb(p, X + PW - 40, ys["Unpack archives when they finish"] + 8, "P9")

    X = ph.px(1)
    ph.phone(p, X, Y, ph.cap(c, "2. Then the archive, tapped"))
    settings_screen(p, X, Y, FILES)
    ph.scrim(p, X, Y)
    ph.dialog(p, X, Y, "Then the archive", options=[
        ("Stays", "Beside the folder it was unpacked into", True),
        ("Goes to the trash", "Herb's DM's own trash, so it can be put back. A failed unpack always keeps it",
         False)], buttons=[("Cancel", "text")])
    ph.gesture_bar(p, X, Y)
    ph.save(p, "settings-files")


def main():
    os.makedirs(ph.OUT, exist_ok=True)
    for c in (LIGHT, DARK):
        for f in (open_with, settings_scheduler, settings_network, torrent_sheet, torrent_files, torrent_options, archive_password,
                  settings_files):
            f(c)


if __name__ == "__main__":
    main()
