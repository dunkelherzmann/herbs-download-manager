#!/usr/bin/env python3
"""Rough phone mockups of the Ghost-Downloader-3 features approved on 2026-12-07 (enhancements.md, "All six") that
name Android, and the parts of unpacking (Part I §20) that ../mdm-features doesn't draw:
  unpack-command: Unpack in a finished archive's long-press menu and on its screen's Info tab; the password asked from
                  Unpack; the screen while it unpacks;
  unpack-rows:    the rows while unpacking, waiting for parts and unpacked; a failed unpack on its row and in the
                  notification;
  categories:     the Category chip at the head of Downloads' chips, its sheet, the list filtered to one category;
  settings-categories: Settings ▸ Files ▸ Categories, the Categories screen, a category's screen, a clash;
  zip-sheet, zip-states: New download for a zip on a server that sends parts: Files inside, the picker, reading the
                  list, a server that sends only the whole zip;
  proxy:          a download's screen ▸ Options ▸ Proxy, its choices, a manual proxy that can't be reached, a change
                  while it runs.

Draws with ../phone/mockups.py's helpers, greys and sizes (the approved phone redraw), light (NAME.svg) and dark
(NAME-dark.svg). Orange "P" pills are the rows of README.md here; orange numbers in circles are the Elements of
../phone/README.md. Ghost-Downloader-3 is GPL-3.0: ideas only, nothing of its code or look.
Usage: python3 mockups.py OUTDIR
"""
import importlib.util
import os

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("phone", os.path.join(os.path.dirname(HERE), "phone", "mockups.py"))
ph = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ph)

LIGHT, DARK, PW, PH, SB, TITLE, PY = ph.LIGHT, ph.DARK, ph.PW, ph.PH, ph.SB, ph.TITLE, ph.PY
NAV, EROW, INSET = ph.NAV, ph.EROW, ph.INSET
tw, wrap = ph.tw, ph.wrap


# ---------------------------------------------------------------- small helpers (as ../mdm-features draws them)

def hide_badges(p, mark):
    """Under a scrim the screen's own element numbers would float over the dialog: drop those drawn since mark."""
    del p.late[mark:]


def pb(p, x, y, label):
    """An orange pill: a row of README.md here. Drawn over everything."""
    o, p.o = p.o, p.late
    w = max(20, tw(label, 10.5) * 1.1 + 10)
    p.r(x - w / 2, y - 9, w, 18, p.c["badge"], rx=9)
    p.t(x, y + 4, label, 10.5, "#ffffff", "middle", bold=True)
    p.o = o


def glyph(p, kind, cx, cy, col, s=0.85):
    """../phone's glyphs, plus Unpack: a box with its lid and an arrow out of it (Material's unarchive idea)."""
    if kind != "unpack":
        return p.g(kind, cx, cy, col, s)
    k = s * 1.1
    p.path(f"M{cx-9*k},{cy-3*k} L{cx-9*k},{cy+9*k} L{cx+9*k},{cy+9*k} L{cx+9*k},{cy-3*k}", stroke=col, sw=1.8)
    p.r(cx - 10.5 * k, cy - 9 * k, 21 * k, 6 * k, stroke=col, rx=1.5, sw=1.8)
    p.l(cx, cy + 6 * k, cx, cy, col, 1.8, "round")
    p.path(f"M{cx-3.5*k},{cy+3*k} L{cx},{cy-0.5*k} L{cx+3.5*k},{cy+3*k}", stroke=col, sw=1.8)


def spinner(p, cx, cy, r=12, sw=3):
    c = p.c
    p.circ(cx, cy, r, stroke=c["line"], sw=sw)
    p.path(f"M{cx},{cy - r} A{r} {r} 0 0 1 {cx + r},{cy}", stroke=c["acc"], sw=sw)


def switch(p, X, y, on):
    c = p.c
    p.r(X + PW - 64, y, 44, 24, c["acc"] if on else c["btn"], rx=12)
    p.circ(X + PW - 32 if on else X + PW - 52, y + 12, 9, "#ffffff")


def set_rows(p, X, y, rows):
    """Settings rows as ../phone's Settings draws them: a group's name in the accent, a row's label over its value, a
    switch at the right. rows: (label, value) with value None (a group), "sw0"/"sw1", (on, line) or a string."""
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
            p.t(X + 16, y + 43, val, 12.5, c["dim"], maxw=PW - 32)
            y += 53
    return ys, y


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


def wfield(p, x, y, w, label, text, red=False, placeholder=False, bg=None, trailing=None):
    """An outlined field whose text wraps inside it (convention 14): it grows a line at a time. Returns its height."""
    c = p.c
    edge = c["red"] if red else c["line"]
    lines = wrap(text, 14.5, w - (60 if trailing else 28))
    h = max(52, 32 + 20 * len(lines))
    p.r(x, y, w, h, c["field"], edge, rx=8, sw=2 if red else 1)
    p.r(x + 10, y - 7, tw(label, 11.5) + 8, 12, bg or c["sheet"])
    p.t(x + 14, y + 3, label, 11.5, c["red"] if red else c["dim"])
    for i, ln in enumerate(lines):
        p.t(x + 14, y + 32 + 20 * i, ln, 14.5, c["faint"] if placeholder else c["text"])
    if trailing:
        p.g(trailing, x + w - 26, y + h / 2, c["text"], 0.9)
    return h


def hint(p, x, y, s, w, col=None, size=12):
    """A line (or lines) under a field; returns the y under it."""
    for i, ln in enumerate(wrap(s, size, w)):
        p.t(x, y + 14 + 16 * i, ln, size, col or p.c["dim"])
    return y + 6 + 16 * len(wrap(s, size, w))


def tick(p, x, y, on):
    c = p.c
    if on == "some":
        p.r(x, y, 20, 20, c["acc"], rx=4)
        p.l(x + 5, y + 10, x + 15, y + 10, "#ffffff", 2.2, "round")
    else:
        ph.checkbox(p, x, y, on, "")


# ---------------------------------------------------------------- the Downloads list, with a Category chip

def norm(rows):
    """A finished download whose unpack failed still counts as Finished in the chips."""
    return [(r[0], r[1], r[2], "done" if r[3] == "unpackfail" else r[3], r[4], r[5]) for r in rows]


def chip_row(p, X, y, items, sel=0, cat=None):
    """Downloads' chips: the Category chip first (a chip with ▾ that opens a sheet, as Google Drive's Type chip; tinted
    and named once a category is picked), then the approved status chips with their counts. The row scrolls."""
    c = p.c
    x = X + 12
    lab = cat or "Category"
    w = tw(lab, 13) * (1.1 if cat else 1) + 44
    p.r(x, y, w, 32, c["chipsel"] if cat else c["chip"], c["line"], rx=8)
    p.t(x + 14, y + 21, lab, 13, bold=bool(cat))
    p.g("down", x + w - 17, y + 16, c["text"], 0.6)
    x += w + 8
    for i, (label, n) in enumerate(items):
        s = f"{label}  {n}"
        w = tw(s, 13) + 28 + (12 if i == sel else 0)
        p.r(x, y, w, 32, c["chipsel"] if i == sel else c["chip"], c["line"], rx=8)
        if i == sel:
            p.g("check", x + 14, y + 16, c["text"], 0.8)
            p.t(x + 26, y + 21, s, 13, bold=True)
        else:
            p.t(x + 14, y + 21, s, 13)
        x += w + 8
        if x > X + PW:
            break
    p.r(X + PW - 24, y - 2, 24, 36, c["bg"], op=0.75)


def dl_list(p, X, Y, rows, cat=None, checked=None, above=56, select_all=None):
    """The Downloads home's middle (../phone's main_list) with the Category chip; a failed unpack's line in red."""
    c = p.c
    y = Y + SB + TITLE
    p.r(X, y, PW, 48, c["bg"])
    chip_row(p, X, y + 8, ph.counts(norm(rows)), 0, cat)
    y += 50
    p.l(X, y, X + PW, y, c["line"], 0.8)
    if select_all:
        y = ph.select_all_row(p, X, y, select_all)
    bottom = Y + PH - NAV - (0 if ph.MODE == "pushed" else EROW) - above
    for i, (ft, name, l2, st, prog, ctrl) in enumerate(rows):
        if y >= bottom:
            break
        chk = None if checked is None else (i in checked)
        y += ph.row(p, X, y, ft, name, l2, st, prog, None if checked is not None else ctrl, chk,
                    c["red"] if st in ("failed", "unpackfail") else None)
    return y


def home(p, X, Y, rows, status=ph.FOOTER, cat=None, idle=False):
    ph.status_bar(p, X, Y, notif=not idle)
    ph.downloads_title(p, X, Y, "Nothing downloading · Queue stopped" if idle else status, "qstart" if idle else "qstop")
    dl_list(p, X, Y, rows, cat=cat)
    return ph.downloads_tab_bottom(p, X, Y)


# ---------------------------------------------------------------- a finished archive: Unpack

R = {r[1]: r for r in ph.ROWS}
PHOTOS = ("ZIP", "Photos.zip", "2.2 GB · Finished 09:14", "done", None, None)
LP_ROWS = [R["blender-4.3-linux-x64.tar.xz"], R["podcast-episode-212.mp3"], R["annual-report-2026.pdf"],
           R["release-notes.txt"], R["ubuntu-22.04.5-live-server-amd64.iso"], PHOTOS, R["fonts-collection.7z"],
           R["linux-6.12.tar.xz"]]
FIN_ACTIONS = [("play", "Resume", True), ("retry", "Restart", False), ("share", "Share", False),
               ("listremove", "Remove", False), ("trash", "Trash", False), ("emptytrash", "Delete", False)]


def zip_top(p, X, Y, sub="Finished", frac=None):
    """Photos.zip's own screen: its title row, the bar (whole once finished) and the figures, then the tabs on Info."""
    c = p.c
    ph.status_bar(p, X, Y, notif=frac is not None)
    ph.title_row(p, X, Y, "Photos.zip", sub=sub)
    y = Y + SB + TITLE + 16
    ph.segbar(p, X + 16, y, PW - 32, 16, [(1.0, "ok")], rx=4)
    y += 52
    p.t(X + 16, y, "100%", 26, bold=True)
    p.t(X + 100, y - 4, "2.2 GB", 14.5)
    p.t(X + 100, y + 15, "Finished today 09:14", 13.5, c["dim"])
    y += 30
    p.l(X, y, X + PW, y, c["line"], 0.8)
    return ph.tabs(p, X, y, ph.TABS, 0)


def zip_info(p, X, Y, state="packed"):
    """The Info tab with the Archive row: "Not unpacked" and Unpack (a tonal button, as Copy link sits beside the
    link), or "Unpacking 45%" with its bar while it runs."""
    c = p.c
    y = zip_top(p, X, Y, sub="Unpacking 45%" if state == "busy" else "Finished", frac=.45 if state == "busy" else None)
    rows = [("Link", "https://photos.example.org/export/Photos.zip"), ("Folder", "Download"),
            ("Size", "2.2 GB, resumable"), ("Added · Finished", "Today 09:02 · 09:14")]
    for lab, val in rows:
        p.t(X + 16, y + 24, lab, 12.5, c["dim"])
        p.t(X + 16, y + 44, val, 14.5, maxw=PW - (72 if lab == "Link" else 32))
        if lab == "Link":
            p.g("copy", X + PW - 32, y + 34, c["text"], 0.9)
        y += 52
    p.l(X + 16, y + 2, X + PW - 16, y + 2)
    p.t(X + 16, y + 26, "Archive", 12.5, c["dim"])
    if state == "busy":
        p.t(X + 16, y + 46, "Unpacking 45% · into Photos", 14.5)
        ph.segbar(p, X + 16, y + 56, PW - 32, 4, [(0.45, "acc"), (0.55, "gap")])
    else:
        p.t(X + 16, y + 46, "Zip · not unpacked", 14.5)
        ph.button(p, X + PW - 16 - 100, y + 14, "Unpack", "tonal", w=100, h=36)
    at = y
    ph.action_bottom(p, X, Y, FIN_ACTIONS, tabs=ph.TABS_N + 1)
    return at


def password(p, X, Y, wrong=False):
    """The archive's password, asked from Unpack: the approved dialog (../mdm-features, archive-password) with Cancel
    in Skip's place, since he asked for it by hand."""
    c = p.c
    ph.scrim(p, X, Y)
    ph.keyboard(p, X, Y)
    dx, dw, dy = X + 24, PW - 48, Y + SB + 56 + 20
    lines = wrap("Type it to unpack the archive.", 14, dw - 48)
    h = 196 + 20 * len(lines) + (22 if wrong else 0)
    p.r(dx, dy, dw, h, c["sheet"], rx=24)
    p.t(dx + 24, dy + 44, "Photos.zip needs a password", 18, bold=True)
    y = dy + 60
    for ln in lines:
        p.t(dx + 24, y + 16, ln, 14, c["dim"])
        y += 20
    y += 16
    col = c["red"] if wrong else c["acc"]
    p.r(dx + 20, y, dw - 40, 52, c["field"], col, rx=8, sw=2)
    p.r(dx + 30, y - 7, tw("Password", 11.5) + 8, 12, c["sheet"])
    p.t(dx + 34, y + 3, "Password", 11.5, col)
    p.t(dx + 34, y + 32, "••••••", 16)
    p.g("eye", dx + dw - 46, y + 26, c["dim"], 0.9)
    y += 52 + 20
    ph.button(p, dx + dw - 20 - 96, y, "Unpack", "filled", w=96)
    ph.button(p, dx + dw - 20 - 96 - 8 - 96, y, "Cancel", "text", w=96)
    return dx + dw, dy


def unpack_command(c):
    p = ph.new_pic(c, 4)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "1. Long press a finished archive"))
    ph.status_bar(p, X, Y, c["chipsel"], notif=True)
    ph.title_row(p, X, Y, "1 selected", lead="close", fill=c["chipsel"])
    dl_list(p, X, Y, LP_ROWS, checked={5}, above=58, select_all="some")
    ph.action_bottom(p, X, Y, ph.SEL_ITEMS_FIN, fill=c["chipsel"], mid="new")
    tops = ph.rows_top(LP_ROWS, checked=True)
    ry = Y + SB + TITLE + 50 + ph.SELALL + tops[5]
    w, items = 214, [("open", "Open file"), ("unpack", "Unpack"), ("share", "Share file"), ("link", "Share link"),
                     None, ("listremove", "Remove…"), ("trash", "Move to trash…"), ("emptytrash", "Delete…")]
    h = 8 + sum(9 if it is None else 40 for it in items) + 8
    mx, my = X + 60, ry - h - 4
    p.r(mx + 2, my + 3, w, h, "#00000022", rx=10)
    p.r(mx, my, w, h, c["sheet"], c["line"], rx=10, sw=0.8)
    y = my + 8
    for it in items:
        if it is None:
            p.l(mx, y + 4, mx + w, y + 4, c["line"])
            y += 9
            continue
        if it[0] == "unpack":
            p.r(mx, y, w, 40, c["chipsel"])
        glyph(p, it[0], mx + 26, y + 20, c["text"])
        p.t(mx + 52, y + 25, it[1], 15, bold=it[0] == "unpack")
        y += 40
    pb(p, mx + w - 20, my + 8 + 40 + 20, "P1")
    ph.gesture_bar(p, X, Y)

    X = ph.px(1)
    ph.phone(p, X, Y, ph.cap(c, "2. Its screen ▸ Info: Unpack"))
    at = zip_info(p, X, Y)
    pb(p, X + PW - 66, at + 10, "P2")
    ph.gesture_bar(p, X, Y)

    X = ph.px(2)
    ph.phone(p, X, Y, ph.cap(c, "3. A locked one: its password"))
    mark = len(p.late)
    zip_info(p, X, Y)
    hide_badges(p, mark)
    rx_, dy = password(p, X, Y)
    pb(p, rx_ - 16, dy + 10, "P3")
    ph.gesture_bar(p, X, Y)

    X = ph.px(3)
    ph.phone(p, X, Y, ph.cap(c, "4. Unpacking"))
    at = zip_info(p, X, Y, "busy")
    pb(p, X + PW - 40, at + 20, "P4")
    ph.gesture_bar(p, X, Y)
    ph.save(p, "unpack-command")


# ---------------------------------------------------------------- the rows while unpacking, and a failure

U_RUN = [("7Z", "trip-videos.7z.004", "120 MB / 500 MB · 3.1 MB/s · 2 min left", "run",
          [(0.24, "acc"), (0.76, "gap")], "pause"),
         ("7Z", "trip-videos.7z.003", "Waiting · 500 MB", "wait", [(1.0, "gap")], "play"),
         ("7Z", "trip-videos.7z.002", "500 MB · Finished 09:20", "done", None, None),
         ("7Z", "trip-videos.7z.001", "500 MB · Waiting for parts 3 and 4", "done", None, None),
         ("ZIP", "Photos.zip", "2.2 GB · Unpacking 45%", "done", [(0.45, "acc"), (0.55, "gap")], None),
         ("ZIP", "Scans.zip", "310 MB · Finished · unpacked into Scans", "done", None, None),
         R["release-notes.txt"], R["ubuntu-22.04.5-live-server-amd64.iso"]]
U_DONE = [("7Z", "trip-videos.7z.004", "500 MB · Finished 09:31", "done", None, None),
          ("7Z", "trip-videos.7z.003", "500 MB · Finished 09:29", "done", None, None),
          ("7Z", "trip-videos.7z.002", "500 MB · Finished 09:20", "done", None, None),
          ("7Z", "trip-videos.7z.001", "500 MB · Finished · unpacked into trip-videos", "done", None, None),
          ("ZIP", "Photos.zip", "Not enough space to unpack", "unpackfail", None, None),
          ("ZIP", "Scans.zip", "310 MB · Finished · unpacked into Scans", "done", None, None),
          R["release-notes.txt"], R["ubuntu-22.04.5-live-server-amd64.iso"]]


def unpack_rows(c):
    p = ph.new_pic(c, 3)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "1. Unpacking, waiting for parts, unpacked"))
    home(p, X, Y, U_RUN, status="1 active · 3.1 MB/s · 1 waiting")
    tops = ph.rows_top(U_RUN)
    y0 = Y + SB + TITLE + 50
    for i in (3, 4, 5):
        pb(p, X + PW - 26, y0 + tops[i] + 16, "P5")
    ph.gesture_bar(p, X, Y)

    X = ph.px(1)
    ph.phone(p, X, Y, ph.cap(c, "2. An unpack that failed: its row"))
    home(p, X, Y, U_DONE, idle=True)
    tops = ph.rows_top(U_DONE)
    pb(p, X + PW - 26, y0 + tops[4] + 16, "P6")
    ph.gesture_bar(p, X, Y)

    X = ph.px(2)
    ph.phone(p, X, Y, ph.cap(c, "3. …and its notification"))
    y = ph.shade(p, X, Y)
    ph.notif_card(p, X, y, "Finished: Photos.zip", "Not enough space to unpack Photos.zip", "Herb's DM · 09:14",
                  actions=("Open",))
    pb(p, X + PW - 30, y + 14, "P6")
    ph.gesture_bar(p, X, Y)
    ph.save(p, "unpack-rows")


# ---------------------------------------------------------------- categories on Downloads

CATS = [("Music", "Download/Music", "mp3 m4a aac flac ogg opus wav", ""),
        ("Videos", "Download/Videos", "mp4 mkv webm mov avi m4v ts", ""),
        ("Pictures", "Download/Pictures", "jpg jpeg png gif webp heic svg", ""),
        ("Documents", "Download/Documents", "pdf txt doc docx xls xlsx ppt pptx odt epub", ""),
        ("Programs", "Download/Programs", "apk xapk exe msi dmg deb rpm iso", ""),
        ("Archives", "Download/Archives", "zip 7z rar tar gz bz2 xz zst", ""),
        ("Lectures", "Download/Lectures", "", "lectures.example.edu")]
COUNTS = {"All categories": 12, "Music": 1, "Videos": 1, "Pictures": 0, "Documents": 2, "Programs": 3,
          "Archives": 4, "Lectures": 1, "Other": 0}   # the built-in six, then his own (A to Z), then Other
ARCH = {"TXZ", "ZIP", "7Z"}


def categories(c):
    p = ph.new_pic(c, 3)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "1. Downloads: the Category chip first"))
    home(p, X, Y, ph.ROWS)
    pb(p, X + 62, Y + SB + TITLE + 4, "P7")
    ph.gesture_bar(p, X, Y)

    X = ph.px(1)
    ph.phone(p, X, Y, ph.cap(c, "2. Tapped: the categories, with counts"))
    home(p, X, Y, ph.ROWS)
    ph.scrim(p, X, Y)
    n = len(COUNTS)
    top = Y + PH - INSET - 64 - 48 * n - 64
    ys = ph.sheet_top(p, X, top, "Category")
    y = ys - 8
    for i, (name, k) in enumerate(COUNTS.items()):
        on = name == "All categories"
        col = c["off"] if k == 0 else c["text"]
        p.circ(X + 34, y + 24, 9, stroke=c["acc"] if on else c["dim"], sw=2)
        if on:
            p.circ(X + 34, y + 24, 5, c["acc"])
        p.t(X + 60, y + 29, name, 15, col, bold=on)
        p.t(X + PW - 24, y + 29, str(k), 14, c["off"] if k == 0 else c["dim"], "end")
        y += 48
    p.l(X, y + 4, X + PW, y + 4, c["line"], 0.8)
    ph.button(p, X + 12, y + 14, "Edit categories…", "text", w=150)
    pb(p, X + PW - 40, top + 40, "P8")
    ph.gesture_bar(p, X, Y)

    X = ph.px(2)
    ph.phone(p, X, Y, ph.cap(c, "3. Archives picked: only its downloads"))
    home(p, X, Y, [r for r in ph.ROWS if r[0] in ARCH], cat="Archives")
    pb(p, X + 62, Y + SB + TITLE + 4, "P9")
    ph.gesture_bar(p, X, Y)
    ph.save(p, "categories")


# ---------------------------------------------------------------- Settings ▸ Files ▸ Categories

FILES = [("Retries per source", "5"), ("When a file exists", "Ask"), ("Files", None),
         ("Look for checksum files", "sw1"), ("Keep the server's date", "sw0"), ("Show thumbnails", "sw1"),
         ("Categories", "On · 7 categories, each with its own folder"),
         ("Unpack archives when they finish", (True, "Zip, 7z and tar files, into a folder beside them with their "
                                                     "name")), ("Then the archive", "Stays"),
         ("Notifications", None), ("When a download finishes", "sw1")]


def category_screen(p, X, Y, name, folder, types, sites, clash=None, own=False):
    """A category's own screen, pushed over Categories: each change applies at once, as everywhere in Settings."""
    c = p.c
    ph.status_bar(p, X, Y)
    ph.title_row(p, X, Y, name)
    x, w, bg = X + 16, PW - 32, c["bg"]
    y = Y + SB + TITLE + 22
    y += wfield(p, x, y, w, "Name", name, bg=bg) + 22
    y += wfield(p, x, y, w, "Folder", folder, bg=bg, trailing="folder") + 22
    fy = y
    y += wfield(p, x, y, w, "File types", types, red=bool(clash), bg=bg)
    y = hint(p, x + 14, y, clash or "Their endings, with spaces between", w - 28, c["red"] if clash else None)
    y += 20
    y += wfield(p, x, y, w, "Websites", sites or "e.g. bandcamp.com", placeholder=not sites, bg=bg)
    y = hint(p, x + 14, y, "A file from these comes here, whatever its type: a website comes before a type",
             w - 28)
    if own:   # only a category of his own can be deleted; the built-in six can be changed, not deleted
        ph.action_bottom(p, X, Y, [("emptytrash", "Delete category", False)])
    return fy


def settings_categories(c):
    p = ph.new_pic(c, 4)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "1. Settings ▸ Files: Categories"))
    ys, _ = set_rows(p, X, Y + SB + TITLE + 4, FILES)
    ph.status_bar(p, X, Y)
    ph.title_row(p, X, Y, "Settings")
    pb(p, X + PW - 40, ys["Categories"] + 18, "P10")
    ph.gesture_bar(p, X, Y)

    X = ph.px(1)
    ph.phone(p, X, Y, ph.cap(c, "2. Categories"))
    ph.status_bar(p, X, Y)
    ph.title_row(p, X, Y, "Categories")
    ys, y = set_rows(p, X, Y + SB + TITLE + 4, [
        ("Auto-categorize downloads", (True, "Finished files go into their category's folder"))])
    ys2, _ = set_rows(p, X, y, [("Folders", None)] + [
        (n, f + (" · " + s if s else "")) for n, f, _, s in CATS] + [("Other", "Stays in Download: what fits no category")])
    ph.action_bottom(p, X, Y, [("plus", "New category", False)])
    pb(p, X + PW - 40, Y + SB + TITLE + 14, "P11")
    ph.gesture_bar(p, X, Y)

    X = ph.px(2)
    ph.phone(p, X, Y, ph.cap(c, "3. Music, tapped"))
    n, f, t, s = CATS[0]
    category_screen(p, X, Y, n, f, t, s)
    pb(p, X + PW - 30, Y + SB + TITLE + 14, "P12")
    ph.gesture_bar(p, X, Y)

    X = ph.px(3)
    ph.phone(p, X, Y, ph.cap(c, "4. A type that's in another category"))
    n, f, t, s = CATS[6]
    fy = category_screen(p, X, Y, n, f, "pdf", s, clash="pdf is already in Documents", own=True)
    pb(p, X + PW - 30, fy, "P13")
    ph.gesture_bar(p, X, Y)
    ph.save(p, "settings-categories")


# ---------------------------------------------------------------- files from inside a zip

ZIP = "https://photos.example.org/export/photos-2026.zip"
ZTREE = [  # depth, kind, name, size, ticked, open
    (0, "dir", "2026-03 March · 240 files", "410 MB", "some", True),
    (1, "JPG", "IMG_2041.jpg", "28 MB", True, None),
    (1, "JPG", "IMG_2042.jpg", "31 MB", True, None),
    (1, "JPG", "IMG_2043.jpg", "27 MB", True, None),
    (1, "JPG", "IMG_2044.jpg", "30 MB", False, None),
    (0, "dir", "2026-01 January · 212 files", "380 MB", False, False),
    (0, "TXT", "index.txt", "4 KB", False, None),
]


def zip_body(p, X, ys, state="ready"):
    """The approved New download fields, with Files inside after Save to: all of the zip by default; Choose… opens
    the list. States: "ready", "picked" (3 of them), "busy" (reading the list), "whole" (the server sends no parts)."""
    c = p.c
    x, w = X + 20, PW - 40
    y = ys + 8
    y += link_field(p, x, y, w, "Link", ZIP) + 18
    p.t(x + 2, y + 18, "Mirrors", 14.5)
    p.t(x + 2, y + 37, "none · other servers with the same file", 12, c["dim"])
    ph.button(p, X + PW - 20 - 84, y + 4, "+ Add", "outlined", w=84, h=36)
    y += 60
    ph.field(p, x, y, w, "Name", "photos-2026.zip" if state != "picked" else "photos-2026")
    y += 70
    ph.field(p, x, y, w, "Save to", "Download", trailing="folder")
    y += 70
    fy = y
    p.t(x + 2, y + 18, "Files inside", 14.5)
    line = {"ready": "All 1,204 files, as one zip", "picked": "3 of 1,204 files · 86 MB, unpacked",
            "busy": "Reading the zip's list of files…",
            "whole": "Only the whole zip: this server can't send parts of it"}[state]
    lines = wrap(line, 12, w - 120)
    for i, ln in enumerate(lines):
        p.t(x + 2, y + 37 + 16 * i, ln, 12, c["dim"])
    bx = X + PW - 20 - 104
    if state == "busy":
        spinner(p, bx + 52, y + 22, 10, 2.5)
    else:
        ph.button(p, bx, y + 4, "Choose…", "outlined", w=104, h=36, dim=state == "whole")
    y += 44 + 16 * len(lines)
    p.t(x + 2, y + 24, "Connections", 14.5)
    sx = X + PW - 20 - 132
    p.r(sx, y + 2, 132, 36, stroke=c["line"], rx=18, sw=1.2)
    one = state == "whole"   # a server that sends no parts gives one connection
    p.g("minus", sx + 22, y + 20, c["off"] if one else c["text"], 0.8)
    p.t(sx + 66, y + 25, "1" if one else "32", 15, anchor="middle", bold=True)
    p.g("plus", sx + 110, y + 20, c["off"] if one else c["text"], 0.7)
    y += 52
    p.t(x + 2, y + 18, {"picked": "86 MB of 2.2 GB", "whole": "2.2 GB, not resumable"}.get(state, "2.2 GB, resumable"), 12.5, c["dim"])
    y += 34
    p.l(X, y, X + PW, y, c["line"])
    y += 12
    ph.button(p, X + 12, y, "Cancel", "text", w=80)
    ph.button(p, X + PW - 20 - 110 - 8 - 124, y, "Add to queue", "outlined", w=124)
    ph.button(p, X + PW - 20 - 110, y, "Download", "filled", w=110)
    return fy, y + 40


ZBODY = 8 + 60 + 18 + 60 + 70 + 70 + 60 + 52 + 34 + 12 + 40


def zip_sheet_at(p, X, Y, state):
    home(p, X, Y, ph.ROWS)
    ph.scrim(p, X, Y)
    extra = 16 if state == "whole" else 0
    top = Y + PH - INSET - 64 - ZBODY - extra - 8
    ys = ph.sheet_top(p, X, top, "New download")
    fy, _ = zip_body(p, X, ys, state)
    return fy


def zip_tree(p, X, y, row_h=48):
    c = p.c
    for d, kind, name, size, on, op in ZTREE:
        ix = X + 12 + d * 24
        if kind == "dir":
            p.g("down" if op else "chev", ix + 8, y + row_h / 2, c["dim"], 0.8)
        tick(p, ix + 22, y + row_h / 2 - 10, on)
        if kind == "dir":
            p.g("folder", ix + 64, y + row_h / 2, c["dim"], 0.9)
        else:
            p.ftile(ix + 64, y + row_h / 2, kind)
        nx = ix + 84
        p.t(nx, y + row_h / 2 - 2, name, 14, c["text"] if on else c["dim"], maxw=X + PW - 16 - nx)
        p.t(nx, y + row_h / 2 + 15, size, 12, c["dim"])
        y += row_h
        p.l(nx, y, X + PW, y, c["line"], 0.6)
    return y


def zip_sheet(c):
    p = ph.new_pic(c, 2)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "1. A zip on a server that sends parts"))
    fy = zip_sheet_at(p, X, Y, "ready")
    pb(p, X + 120, fy + 12, "P14")
    ph.gesture_bar(p, X, Y)

    X = ph.px(1)
    ph.phone(p, X, Y, ph.cap(c, "2. Choose…: only the files ticked"))
    home(p, X, Y, ph.ROWS)
    ph.scrim(p, X, Y)
    top = Y + SB + 40
    ys = ph.sheet_top(p, X, top, "New download")
    y = ys - 6
    p.t(X + 20, y + 14, "photos-2026.zip", 15, bold=True)
    p.t(X + 20, y + 33, "2.2 GB · 1,204 files", 12.5, c["dim"])
    y += 44
    p.l(X, y, X + PW, y, c["line"], 0.8)
    y = zip_tree(p, X, y)
    p.t(X + 20, y + 22, "3 of 1,204 files · 86 MB", 13, c["dim"])
    y += 34
    y = hint(p, X + 20, y, "Only these are downloaded, already unpacked, into a folder with the zip's name.", PW - 40)
    y += 18
    ph.field(p, X + 20, y, PW - 40, "Save to", "Download/photos-2026", trailing="folder")
    by = Y + PH - INSET - 52
    p.l(X, by - 12, X + PW, by - 12, c["line"])
    ph.button(p, X + 12, by, "Cancel", "text", w=80)
    ph.button(p, X + PW - 20 - 110 - 8 - 124, by, "Add to queue", "outlined", w=124)
    ph.button(p, X + PW - 20 - 110, by, "Download", "filled", w=110)
    pb(p, X + PW - 40, ys - 30, "P15")
    ph.gesture_bar(p, X, Y)
    ph.save(p, "zip-sheet")


def zip_states(c):
    p = ph.new_pic(c, 2)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "1. Reading the zip's list"))
    fy = zip_sheet_at(p, X, Y, "busy")
    pb(p, X + 120, fy + 12, "P16")
    ph.gesture_bar(p, X, Y)

    X = ph.px(1)
    ph.phone(p, X, Y, ph.cap(c, "2. A server that sends only the whole zip"))
    fy = zip_sheet_at(p, X, Y, "whole")
    pb(p, X + 120, fy + 12, "P17")
    ph.gesture_bar(p, X, Y)
    ph.save(p, "zip-states")


# ---------------------------------------------------------------- proxy per download

def options_tab(p, X, Y, proxy="Phone's proxy"):
    """The approved Options tab (../phone, detail-info) with Proxy under Connections."""
    c = p.c
    y = ph.detail_top(p, X, Y)
    y = ph.tabs(p, X, y, ph.TABS, 3)
    p.t(X + 16, y + 34, "Connections", 15)
    sx = X + PW - 16 - 132
    p.r(sx, y + 12, 132, 36, stroke=c["line"], rx=18, sw=1.2)
    p.g("minus", sx + 22, y + 30, c["text"], 0.8)
    p.t(sx + 66, y + 35, "32", 15, anchor="middle", bold=True)
    p.g("plus", sx + 110, y + 30, c["text"], 0.7)
    y += 60
    py_ = y
    p.l(X + 16, y, X + PW - 16, y, c["line"], 0.8)
    p.t(X + 16, y + 26, "Proxy", 15)
    p.t(X + 16, y + 45, proxy, 12.5, c["dim"], maxw=PW - 32)
    y += 58
    p.l(X + 16, y, X + PW - 16, y, c["line"], 0.8)
    p.t(X + 16, y + 26, "Speed limit", 15)
    p.r(X + PW - 64, y + 12, 44, 24, c["btn"], rx=12)
    p.circ(X + PW - 52, y + 24, 9, "#ffffff")
    y += 46
    ph.field(p, X + 16, y, 150, "Limit to", "500", dim_value=True, bg=c["bg"])
    ph.field(p, X + 178, y, PW - 194, "Unit", "KB/s", trailing="down", dim_value=True, bg=c["bg"])
    y += 72
    p.t(X + 16, y + 20, "Checksum to verify at the end", 15)
    y += 34
    ph.field(p, X + 16, y, PW - 32, "Algorithm", "SHA-256 (picked from the length)", trailing="down", bg=c["bg"])
    o = ph.action_bottom(p, X, Y, ph.DETAIL_ACTIONS, tabs=ph.TABS_N + 1)
    return py_, o["top"]


PROXY_OPTS = [("Phone's proxy", "The proxy the phone's Wi-Fi or VPN gives, or none", True),  # the core follows it (N1)
              ("No proxy", "Straight to the server", False),              # the core's connections.proxy.none
              ("Manual…", "A proxy of your own, for this download only", False)]


def note2(p, X, y_bottom, text, action):
    """Android's snackbar with its text on up to two lines (Material allows two), the action at the end."""
    c = p.c
    x, w = X + 12, PW - 24
    lines = wrap(text, 14, w - 100)
    h = 30 + 20 * len(lines)
    y = y_bottom - h
    p.r(x, y, w, h, c["tip"], rx=8)
    for i, ln in enumerate(lines):
        p.t(x + 16, y + 26 + 20 * i, ln, 14, c["tiptext"])
    p.t(x + w - 16, y + h / 2 + 5, action, 14, c["acc"] if c["name"] == "dark" else "#9cc0ff", "end", bold=True)


def speed_up(c):
    """Auto speed-up needs no control: the Connections tab's line says how many are in use and why it stopped."""
    p = ph.new_pic(c, 1)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "A download's screen ▸ Connections"))
    y = ph.detail_top(p, X, Y)
    y = ph.tabs(p, X, y, ph.TABS, 1)
    lines = wrap("6 of 32 connections in use: a 7th made it no faster", 14, PW - 140)
    for i, ln in enumerate(lines):
        p.t(X + 16, y + 26 + 19 * i, ln, 14)
    p.r(X + PW - 104, y + 10, 40, 32, c["btn"], rx=10)
    p.g("minus", X + PW - 84, y + 26, c["text"], 0.7)
    p.r(X + PW - 56, y + 10, 40, 32, c["btn"], rx=10)
    p.g("plus", X + PW - 36, y + 26, c["text"], 0.7)
    pb(p, X + PW - 18, y + 8, "P22")
    y += 24 + 19 * len(lines)
    conns = [("releases.example.org", "Downloading · 1.2 MB/s", "0.95–1.42 GB"),
             ("mirror.example.net", "Downloading · 1.1 MB/s", "1.42–2.11 GB"),
             ("releases.example.org", "Downloading · 1.0 MB/s", "2.11–2.70 GB"),
             ("ftp.example.edu", "Downloading · 1.0 MB/s", "2.70–3.21 GB"),
             ("mirror.example.net", "Downloading · 0.95 MB/s", "3.21–3.60 GB"),
             ("ftp.example.edu", "Downloading · 0.95 MB/s", "3.60–4.00 GB")]
    for host, st, rng in conns:
        p.circ(X + 24, y + 26, 5, c["acc"])
        p.t(X + 40, y + 24, host, 14.5, maxw=180)
        p.t(X + PW - 16, y + 24, rng, 12.5, c["dim"], "end")
        p.t(X + 40, y + 44, st, 12.5, c["dim"])
        y += 58
        p.l(X + 40, y, X + PW, y, c["line"], 0.8)
    ph.action_bottom(p, X, Y, ph.DETAIL_ACTIONS, tabs=ph.TABS_N + 1)
    ph.gesture_bar(p, X, Y)
    ph.save(p, "speed-up")


def proxy(c):
    p = ph.new_pic(c, 4)
    Y = PY
    X = ph.px(0)
    ph.phone(p, X, Y, ph.cap(c, "1. A download's screen ▸ Options: Proxy"))
    py_, _ = options_tab(p, X, Y)
    pb(p, X + PW - 40, py_ + 26, "P18")
    ph.gesture_bar(p, X, Y)

    X = ph.px(1)
    ph.phone(p, X, Y, ph.cap(c, "2. Tapped: the choices"))
    mark = len(p.late)
    options_tab(p, X, Y)
    hide_badges(p, mark)
    ph.scrim(p, X, Y)
    dy, _ = ph.dialog(p, X, Y, "Proxy for this download", options=PROXY_OPTS, buttons=[("Cancel", "text")])
    pb(p, X + PW - 48, dy + 12, "P19")
    ph.gesture_bar(p, X, Y)

    X = ph.px(2)
    ph.phone(p, X, Y, ph.cap(c, "3. Manual…: a port that can't be one"))
    mark = len(p.late)
    options_tab(p, X, Y)
    hide_badges(p, mark)
    ph.scrim(p, X, Y)
    ph.keyboard(p, X, Y)
    dx, dw, dy = X + 24, PW - 48, Y + SB + 56 + 4
    err = wrap("A port is a number from 1 to 65535", 12, dw - 48)   # only the format is checked, nothing is tried
    h = 64 + 3 * 70 + 16 * len(err) + 16 + 40 + 20
    p.r(dx, dy, dw, h, c["sheet"], rx=24)
    p.t(dx + 24, dy + 42, "Manual proxy", 18, bold=True)
    y = dy + 64
    ph.field(p, dx + 20, y, dw - 40, "Type", "HTTP", trailing="down")
    y += 70
    for lab, val, fw in (("Hostname", "proxy.example.net", dw - 40), ("Port", "31280", 110)):
        bad = lab == "Port"
        p.r(dx + 20, y, fw, 52, c["field"], c["red"] if bad else c["line"], rx=8, sw=2 if bad else 1)
        p.r(dx + 30, y - 7, tw(lab, 11.5) + 8, 12, c["sheet"])
        p.t(dx + 34, y + 3, lab, 11.5, c["red"] if bad else c["dim"])
        p.t(dx + 34, y + 32, val, 14.5)
        y += 70
    y -= 12
    for i, ln in enumerate(err):
        p.t(dx + 34, y + 12 + 16 * i, ln, 12, c["red"])
    y += 16 * len(err) + 16
    ph.button(p, dx + dw - 20 - 80, y, "OK", "filled", w=80)
    ph.button(p, dx + dw - 20 - 80 - 8 - 96, y, "Cancel", "text", w=96)
    pb(p, dx + dw - 16, dy + 10, "P20")
    ph.gesture_bar(p, X, Y)

    X = ph.px(3)
    ph.phone(p, X, Y, ph.cap(c, "4. Changed while it runs: it reconnects"))
    py_, top = options_tab(p, X, Y, "HTTP · proxy.example.net:3128")
    note2(p, X, top - 8, "Reconnecting through proxy.example.net:3128…", "Undo")
    pb(p, X + PW - 40, py_ + 26, "P21")
    ph.gesture_bar(p, X, Y)
    ph.save(p, "proxy")


def main():
    os.makedirs(ph.OUT, exist_ok=True)
    for c in (LIGHT, DARK):
        for f in (unpack_command, unpack_rows, categories, settings_categories, zip_sheet, zip_states, proxy, speed_up):
            f(c)


if __name__ == "__main__":
    main()
