#!/usr/bin/env python3
"""Rough mockups of the features approved on 2026-12-07 from the Ghost-Downloader-3 comparison ("All six"), with the
language file of 2026-12-03 (ideas seen in other apps; nothing of their code or look), desktop only:
  Settings ▸ General's Language group (Follow the System, English, Español, an imported language; Export English
  Language File…, Import Language File…, Remove) with the import's results and Remove's question; the Download speed
  row and where the speed shows on each system; categories (the sidebar, Settings ▸ Categories); files from inside a
  zip in New Download; a download's own proxy (Options); aria2 compatibility (Settings ▸ Connections); auto speed-up's
  one line (Connections tab).

Draws with ../mdm-features/mockups.py's, ../pelican-features/mockups.py's and ../mockups.py's helpers and greys, light
(NAME.svg) and dark (NAME-dark.svg). Orange "P" numbers are the rows of README.md here; plain numbers are rows of
../references.md.
Usage: python3 mockups.py OUTDIR
"""
import importlib.util
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
DESKTOP = os.path.dirname(HERE)
sys.path.insert(0, DESKTOP)
import mockups as base  # noqa: E402  (../mockups.py)
from mockups import (LIGHT, DARK, Pic, tw, glyph, button, field, popup, checkbox, segbar, menu,  # noqa: E402
                     table_header, H, FOOT, SIDE, TBH)


def _load(name, rel):
    spec = importlib.util.spec_from_file_location(name, os.path.join(DESKTOP, rel))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


pel = _load("pelican", "pelican-features/mockups.py")
mdm = _load("mdm", "mdm-features/mockups.py")
frame, tip_in, wrap, icon, popup_dim, modal = pel.frame, pel.tip_in, pel.wrap, pel.icon, pel.popup_dim, pel.modal
small_btn, grid, tri, draw_glyph = mdm.small_btn, mdm.grid, mdm.tri, mdm.draw_glyph

OUT = sys.argv[1] if len(sys.argv) > 1 else "."

_glyph = base.glyph


def glyph2(p, g, x, y, col, s=1.0, on=False):
    """../mockups.py's glyphs, plus a tag for a category of one's own."""
    if g == "tag":
        p.raw(f'<g transform="translate({x:.1f},{y:.1f}) scale({s})"><path d="M-7 -1 v-6 h6 l7 7 l-6 6 Z '
              f'M-4 -4 h0.1" fill="none" stroke="{col}" stroke-width="1.6" stroke-linejoin="round" '
              f'stroke-linecap="round"/></g>')
    else:
        _glyph(p, g, x, y, col, s, on)


base.glyph = glyph2      # the sidebar draws with base.glyph

# ---------------------------------------------------------------- Settings: eight pages, Categories the third

PAGES = ["General", "Downloads", "Categories", "Connections", "Queue", "Streamed Video", "Browser", "Torrents"]
SEG = 106
SW = SEG * len(PAGES) + 60

# the words that differ per system for the speed row (P6)
SPEED_ROW = {"mac": "Dock:", "linux": "Status area:", "windows": "Notification area:"}
SPEED_TIP = {
    "mac": "Show the download speed: while anything downloads, the Dock icon shows the total speed, as ↓ 2.1 MB/s",
    "linux": "Show the download speed: while anything downloads, the total speed shows beside the status icon "
             "(GNOME), or in place of its picture as 2.1, in MB/s (KDE); its hover text gives ↓ 2.1 MB/s in full",
    "windows": "Show the download speed: while anything downloads, the notification area icon shows the total speed "
               "in place of its picture as 2.1, in MB/s; its hover text gives ↓ 2.1 MB/s in full",
}

CATS = [("Music", "music", "~/Downloads/Music", "mp3 m4a aac flac wav ogg opus wma", ""),
        ("Videos", "film", "~/Downloads/Videos", "mp4 mkv mov webm avi m4v", ""),
        ("Pictures", "photo", "~/Downloads/Pictures", "jpg jpeg png gif webp heic svg tiff", ""),
        ("Documents", "doc", "~/Downloads/Documents", "pdf doc docx odt txt rtf xls xlsx ppt pptx epub", ""),
        ("Programs", "app", "~/Downloads/Programs", "dmg pkg exe msi appimage flatpak deb rpm apk iso", ""),
        ("Archives", "zip", "~/Downloads/Archives", "zip rar 7z tar gz bz2 xz zst", ""),
        ("Courses", "tag", "~/Courses", "", "learn.example.edu courses.example.org")]
BUILT_IN = {"Archives", "Documents", "Music", "Pictures", "Programs", "Videos"}


def settings(c, page, state="", tips=True, badges=True, system="mac", extra=0):
    """Each page's window ends at its last line (or `extra` lower, room for an open menu)."""
    h = settings_body(c, page, state, False, False, 2000, system)[1] + extra
    return settings_body(c, page, state, tips, badges, h, system)


def settings_body(c, page, state, tips, badges, h, system):
    w = SW
    p = Pic(w + 40, h + 40, c)
    x = 20
    top = frame(p, x, 20, w, h, "Settings", system)
    if not badges:
        p.nobadge = True
    lx, fx = x + 262, x + 272
    sy = top + 14
    tx = x + (w - SEG * len(PAGES)) / 2
    p.r(tx, sy, SEG * len(PAGES), 26, c["btn"], rx=6)
    for i, t in enumerate(PAGES):
        if t == page:
            p.r(tx + 2 + i * SEG, sy + 2, SEG - 4, 22, c["bg"], c["frame"], rx=5, sw=0.6)
        elif i and PAGES[i - 1] != page:
            p.l(tx + i * SEG, sy + 6, tx + i * SEG, sy + 20, c["line"])
        p.t(tx + SEG / 2 + i * SEG, sy + 17.5, t, 12.5, anchor="middle", bold=t == page)
    p.badge(19, x + w / 2 + 50, top - 14)
    p.badge("P27", tx + SEG * 2.5, sy - 2)
    p.l(x, sy + 40, x + w, sy + 40, c["line"])
    y = sy + 56
    ys = {}
    geo = dict(x=x, w=w, top=top, bottom=20 + h, fx=fx)

    def head(s, dim=False):
        nonlocal y
        y += 4
        p.t(x + 24, y + 14, s.upper(), 11, c["faint"] if dim else c["dim"], bold=True)
        y += 22

    def row(label, draw, hgt=24, key=None, dim=False):
        nonlocal y
        if label:
            p.t(lx, y + 16, label, 13, c["faint"] if dim else None, anchor="end")
        ys[key or label] = y
        draw(y)
        y += hgt + 10

    def dimline(s, col=None, x0=None):
        nonlocal y
        p.t(x0 or fx, y + 4, s, 11.5, col or c["dim"])
        y += 18

    if page == "General":
        row("Start:", lambda yy: checkbox(p, fx, yy + 5, False, "Open at login"), 18, "login")
        row("Notifications:", lambda yy: checkbox(p, fx, yy + 5, True, "Show a notification when a download "
                                                   "finishes"), 18)
        row("Clipboard:", lambda yy: checkbox(p, fx, yy + 5, False, "Watch the clipboard for links"), 18)
        row(SPEED_ROW[system], lambda yy: checkbox(p, fx, yy + 5, True, "Show the download speed"), 18, "speed")
        y += 8
        row("Updates:", lambda yy: (checkbox(p, fx, yy + 5, True, "Check for updates"),
                                    button(p, fx + 170, yy - 1, "Check Now", w=100)), 24, "updates")
        dimline("Last checked today at 09:14 · up to date (0.2.31)")
        y += 14
        imported = state in ("imported", "remove", "remove-ask")
        lang = "Deutsch" if imported else "Follow the System (English)"

        def lang_row(yy):
            popup(p, fx, yy, 240, lang)
            button(p, fx + 248, yy - 1, "Remove", w=80, disabled=not imported)
        row("Language:", lang_row, 24, "lang")
        if imported:
            dimline("Imported · 312 of 340 texts translated, the rest in English")
        else:
            dimline("The system's language when Herb's DM has it, else English")
        y += 4
        dimline("To translate Herb's DM: export the English file, change only its texts, 1:1, keeping each key and")
        dimline("every placeholder such as {name} as written, set “language.code” and “language.name”, then import it.")
        y += 4
        row("", lambda yy: (button(p, fx, yy - 1, "Export English Language File…", w=226),
                            button(p, fx + 234, yy - 1, "Import Language File…", w=176)), 24, "files")
        p.badge("P6", fx + 20 + tw("Show the download speed") + 24, ys["speed"] + 12)
        p.badge("P1", fx + 236, ys["lang"])
        p.badge("P2", fx + 324, ys["lang"])
        p.badge("P3", fx + 418, ys["files"] + 2)
        if tips and state == "":
            tip_in(p, fx, ys["files"] + 28, "Export English Language File: save every text Herb's DM shows, in "
                   "English, as “Herb's DM - English.json”, to translate 1:1", x, w, 420)
        elif tips and state == "speedtip":
            tip_in(p, fx + 20, ys["speed"] + 22, SPEED_TIP[system], x, w, 470)
        elif tips and state == "imported":
            tip_in(p, fx + 248, ys["lang"] + 28, "Remove Deutsch: stop offering it; Herb's DM goes back to Follow "
                   "the System. Its file can be imported again any time", x, w, 330)
        elif tips and state == "menu":
            tip_in(p, fx + 250, ys["lang"] + 30, "Follow the System: the system's language when Herb's DM has it, "
                   "else English. The whole app changes at once", x, w, 300)
        if state == "menu":
            menu(p, fx, ys["lang"] + 26, [("Follow the System (English)", "", "t"), "-", ("English", ""),
                                          ("Español", ""), "-", ("Deutsch", "Imported")], w=240,
                 hl="Follow the System (English)")
        if state == "remove-ask":
            modal(p, x, top, w, 20 + h, "Remove Deutsch?",
                  ["Herb's DM goes back to Follow the System (English). You can import its file again any time."],
                  [("Cancel", ""), ("Remove", "default")], badge="P5")
    elif page == "Categories":
        on = state != "off"
        row("Folders:", lambda yy: checkbox(p, fx, yy + 5, on, "Move finished files into their category's folder"),
            18, "folders")
        dimline("Off, categories only group the sidebar's list, and files stay in ~/Downloads.")
        y += 10
        lx0, lw, lh = x + 24, 190, 26 + 22 * 8
        p.t(lx0, y + 4, "CATEGORIES", 11, c["dim"], bold=True)
        y += 14
        ly = y
        new = state == "new"
        cats = CATS + ([("Podcasts", "tag", "", "", "")] if new else []) + \
            ([("Podcasts", "tag", "~/Downloads/Podcasts", "mp3 m4a", "podcasts.example.com")]
             if state == "clash" else [])
        sel = {"": 6, "off": 6, "new": len(cats) - 1, "clash": len(cats) - 1}.get(state, 6)
        p.r(lx0, ly, lw, lh, c["bg"], c["frame"], rx=4)
        for i, (n, g, *_r) in enumerate(cats):
            ry = ly + 4 + i * 22
            if new and i == sel:
                p.r(lx0 + 4, ry, lw - 8, 20, c["field"], c["acc"], rx=4, sw=2)
                glyph2(p, g, lx0 + 16, ry + 10, c["dim"], 0.75)
                p.t(lx0 + 30, ry + 14.5, n, 12.5)
                cx_ = lx0 + 30 + tw(n, 12.5) + 1
                p.l(cx_, ry + 4, cx_, ry + 16, c["text"], 1.2)
                continue
            if i == sel:
                p.r(lx0 + 3, ry, lw - 6, 20, c["sel"], rx=4)
            elif i % 2:
                p.r(lx0 + 1, ry, lw - 2, 20, c["stripe"])
            glyph2(p, g, lx0 + 16, ry + 10, c["dim"], 0.75)
            p.t(lx0 + 30, ry + 14.5, n, 12.5)
        p.t(lx0 + 10, ly + lh - 8, "Other: stays in ~/Downloads", 11.5, c["faint"])
        pmy = ly + lh + 6
        small_btn(p, lx0, pmy, "plus", pressed=new)
        small_btn(p, lx0 + 28, pmy, "minus", dim=cats[sel][0] in BUILT_IN)
        # the selected category's details, at the right of the list
        name, g, folder, types, sites = cats[sel]
        dl, df = lx0 + lw + 118, lx0 + lw + 128
        dw = x + w - 24 - df
        yy = ly
        lab = (lambda s, yv: p.t(dl, yv + 16, s, 13, None if on or s != "Folder:" else c["faint"], anchor="end"))
        lab("Name:", yy)
        field(p, df, yy, 220, name)
        yy += 36
        lab("Folder:", yy)
        shown = folder or "~/Downloads/Podcasts"
        p.t(df, yy + 16, shown, 13, None if on else c["faint"])
        button(p, df + max(200, tw(shown) + 20), yy - 1, "Choose…", w=84, disabled=not on)
        yy += 36
        lab("File types:", yy)
        clash = state == "clash"
        field(p, df, yy, dw, types, placeholder="mp3 m4a" if new else "none: only its websites decide")
        if clash:
            p.r(df, yy, dw, 24, None, c["red"], rx=5, sw=2)
            p.t(df, yy + 40, "mp3 and m4a are in Music too: a file type belongs to one category", 11.5, c["red"])
            yy += 22
        else:
            p.t(df, yy + 40, "Without the dot, with spaces between: mp3 m4a", 11.5, c["dim"])
        ys["types"] = yy - (22 if clash else 0)
        yy += 54
        lab("Websites:", yy)
        field(p, df, yy, dw, sites,
              placeholder="podcasts.example.com" if new else "")
        p.t(df, yy + 40, "A download from these sites comes here, whatever its type; example.com", 11.5, c["dim"])
        p.t(df, yy + 56, "covers its subdomains", 11.5, c["dim"])
        ys["sites"] = yy
        yy += 72
        y = max(pmy + 34, yy) + 4
        dimline("Order: a category's websites first, then its file types. A file no category takes (Other), or one",
                x0=x + 24)
        dimline("whose Save to was changed in New Download, stays where it was saved.", x0=x + 24)
        p.badge("P8", fx + 20 + tw("Move finished files into their category's folder") + 24, ys["folders"] + 12)
        p.badge("P9", lx0 + lw - 4, ly)
        p.badge("P10", x + w - 30, ly + 4)
        if clash:
            p.badge("P11", x + w - 30, ys["types"] + 12)
        if tips and state == "":
            tip_in(p, df, ys["sites"] + 26, "Websites: downloads from learn.example.edu or courses.example.org go "
                   "to Courses, a PDF as much as a video", x, w, 340)
        elif tips and clash:
            tip_in(p, lx0 + 28, pmy + 26, "Remove Podcasts: its files stay where they are; new ones go by the "
                   "other categories", x, w, 300)
        elif tips and new:
            tip_in(p, lx0, pmy + 26, "Add a category: name it, then give it file types, websites or both. Its "
                   "folder is named after it, in ~/Downloads", x, w, 300)
        elif tips and state == "off":
            tip_in(p, fx, ys["folders"] + 22, "Move finished files into their category's folder: on, a Music file "
                   "moves to ~/Downloads/Music once it finishes; off, files stay where they were saved", x, w, 440)
    elif page == "Connections":
        on = state not in ("off",)
        row("Connections per download:", lambda yy: popup(p, fx, yy, 70, "32"), key="conns")
        row("Connections per server:", lambda yy: popup(p, fx, yy, 70, "32"))
        row("Speed limit:", lambda yy: (checkbox(p, fx, yy + 5, False, "Limit to"),
                                        field(p, fx + 80, yy, 70, "", placeholder="500"),
                                        popup(p, fx + 156, yy, 80, "KB/s")))
        row("Retries per source:", lambda yy: popup(p, fx, yy, 70, "5"))
        row("Server limits:", lambda yy: (p.t(fx, yy + 16, "2 servers limit connections", 13, c["dim"]),
                                          button(p, fx + 200, yy - 1, "Forget", w=70)))
        row("Secure DNS:", lambda yy: popup(p, fx, yy, 200, "Off"), key="dns")
        y += 6
        head("aria2 compatibility")
        row("", lambda yy: checkbox(p, fx, yy + 5, on, "Accept downloads from apps made for aria2"), 18, "aria")
        busy = state == "busy"
        port = "6800"
        f = (lambda s, yy, ww, mono=False: field(p, fx, yy, ww, s, mono=mono)) if on else \
            (lambda s, yy, ww, mono=False: (p.r(fx, yy, ww, 24, c["field"], c["frame"], rx=5, op=0.55),
                                            p.t(fx + 7, yy + 16.5, s, 12.5, c["faint"], mono=mono)))

        def port_row(yy):
            f(port, yy, 70)
            if busy:
                p.r(fx, yy, 70, 24, None, c["red"], rx=5, sw=2)
        row("Port:", port_row, key="port", dim=not on)
        if busy:
            p.t(fx, y + 2, "Port 6800 is in use by another app: type another, such as 6801", 11.5, c["red"])
            y += 22

        def addr(yy):
            f("http://localhost:6800/jsonrpc", yy, 260, mono=True)    # read-only, selectable
            button(p, fx + 268, yy - 1, "Copy", w=60, disabled=not on or busy)
        row("Address:", addr, key="addr", dim=not on)

        def token(yy):
            f("q7Xf2LmP9sR4tVw8", yy, 260, mono=True)
            button(p, fx + 268, yy - 1, "Copy", w=60, disabled=not on)
            button(p, fx + 336, yy - 1, "New Token", w=100, disabled=not on)
        row("Secret token:", token, key="token", dim=not on)
        dimline("Only apps on this computer can reach it, and only with this token. What they send shows in the")
        dimline("list like any other download.")
        p.badge("P22", fx + 20 + tw("Accept downloads from apps made for aria2") + 24, ys["aria"] + 12)
        p.badge("P23", fx + 332, ys["addr"])
        p.badge("P24", fx + 440, ys["token"])
        if busy:
            p.badge("P25", fx + 84, ys["port"])
        if tips and state == "":
            tip_in(p, fx + 336, ys["token"] + 70, "New Token: make a new secret token; apps given this one can't "
                   "send downloads until they're given the new one", x, w, 330)
        elif tips and state == "off":
            tip_in(p, fx + 20, ys["aria"] + 22, "Accept downloads from apps made for aria2: browser add-ons and "
                   "tools that send to aria2 can send to Herb's DM instead, at the address below", x, w, 420)
        if state == "token-ask":
            modal(p, x, top, w, 20 + h, "Make a new secret token?",
                  ["Apps using the current token can't send downloads until they're given the new one."],
                  [("Cancel", "default"), ("New Token", "")], badge="P26")
    return p, y + 10 - top + TBH[system], geo


def S(c, page, state="", **kw):
    return settings(c, page, state, **kw)[0]


# ---------------------------------------------------------------- the import's results (P4)

def import_card(p, cx, y, w, kind):
    c = p.c
    x = cx - w / 2
    if kind == "refused":
        title = "“Herb's DM - Deutsch.json” wasn't imported"
        lines = wrap("This isn't a language file: it doesn't read as JSON (line 12, column 5: a comma "
                     "is missing).", 12, w - 50)
        h = 140 + 18 * len(lines)
    else:
        title = "Deutsch imported"
        lines = ["312 of 340 texts translated; the rest show in English."]
        h = 0
    if not h:
        h = 336
    p.r(x + 2, y + 4, w, h, "#00000033", rx=12)
    p.r(x, y, w, h, c["sheet"], c["frame"], rx=12)
    icon(p, cx - 22, y + 12, 44)
    p.t(cx, y + 76, title, 13.5, anchor="middle", bold=True)
    yy = y + 96
    for ln in lines:
        p.t(cx, yy, ln, 12, c["dim"], "middle")
        yy += 18
    if kind != "refused":
        bx, bw = x + 24, w - 48
        p.t(bx, yy + 8, "Left out, since their placeholders (such as {name}) differ from English's:", 12, c["text"])
        yy += 16
        keys = ["main.footer.selected.other", "queue.done.countdown", "download.info.size.bytes",
                "settings.queue.retry.wait", "newDownload.size.resumable"]
        p.r(bx, yy, bw, 4 + 18 * 3 + 6, c["field"], c["frame"], rx=5)
        for i, k in enumerate(keys[:3]):
            p.t(bx + 8, yy + 17 + 18 * i, k, 11.5, mono=True)
        p.r(bx + bw - 8, yy + 4, 4, 40, c["faint"], rx=2)      # the box scrolls: 5 keys, 3 shown
        yy += 88
        p.t(bx, yy, "Skipped, since the app has no such text:", 12, c["text"])
        p.t(bx, yy + 18, "menu.file.oldExport", 11.5, mono=True)
        yy += 40
        p.t(bx, yy + 4, "Fix them in the file and import it again; until then they show in English.", 11.5,
            c["dim"])
        yy += 18
    button(p, cx - 32, yy + 4, "OK", w=64, default=True)
    p.badge("P4", x + w - 10, y + 6)
    p.badge(21, x + 10, y + 6)
    return h


def language_import(c):
    pics = []
    for kind in ("refused", "partly"):
        p, hh, g = settings(c, "General", "imported" if kind == "partly" else "", tips=False, badges=False)
        x, w, top, bottom = g["x"], g["w"], g["top"], g["bottom"]
        r, ww, hgt = 9, w - 2, bottom - top - 1
        p.raw(f'<path d="M{x + 1} {top} h{ww} v{hgt - r} a{r} {r} 0 0 1 -{r} {r} h{-(ww - 2 * r)} '
              f'a{r} {r} 0 0 1 -{r} -{r} Z" fill="{c["scrim"]}"/>')
        p.nobadge = False
        import_card(p, x + w / 2, top + 16, 460, kind)
        pics.append(p)
    return grid(c, pics, ["1. Not a language file: nothing imported",
                          "2. Imported, with the texts it left out named (the box scrolls)"], 2, 0.62)


def language_states(c):
    pics = [S(c, "General", "menu", badges=False, extra=40), S(c, "General", "imported", badges=False),
            S(c, "General", "remove-ask", badges=False)]
    return grid(c, pics, ["1. The Language menu: Follow the System's hover text",
                          "2. An imported language chosen: Remove's hover text",
                          "3. Remove pressed: the question"], 3, 0.5)


# ---------------------------------------------------------------- the speed without the window (P7)

# a 4×7 pixel font for the tray icon's number, made for 16 px: each digit 4 pixels wide, the dot 1, a pixel's gap
PIX = {
    "0": ["0110", "1001", "1011", "1101", "1001", "1001", "0110"],
    "1": ["0010", "0110", "0010", "0010", "0010", "0010", "0111"],
    "2": ["0110", "1001", "0001", "0010", "0100", "1000", "1111"],
    "3": ["1110", "0001", "0001", "0110", "0001", "0001", "1110"],
    "4": ["0010", "0110", "1010", "1010", "1111", "0010", "0010"],
    "5": ["1111", "1000", "1110", "0001", "0001", "1001", "0110"],
    "6": ["0110", "1000", "1000", "1110", "1001", "1001", "0110"],
    "7": ["1111", "0001", "0010", "0010", "0100", "0100", "0100"],
    "8": ["0110", "1001", "1001", "0110", "1001", "1001", "0110"],
    "9": ["0110", "1001", "1001", "0111", "0001", "0001", "0110"],
    ".": ["0", "0", "0", "0", "0", "0", "1"],
}


def speed_icon(p, x, y, s, c, text="2.1", zoom=1):
    """The notification area icon (Windows) or status icon (KDE) while anything downloads: the speed's number
    alone (MB/s; the unit is in the hover text), in the 4×7 pixel font, white on the app icon's blue. s is its size
    in pixels (16, 20 or 24); zoom draws it bigger, pixel for pixel."""
    u = zoom
    p.r(x, y, s * u, s * u, "#2f6fd6", rx=s * u * 0.2)
    w = sum(len(PIX[ch][0]) for ch in text) + len(text) - 1
    px = x + (s - w) // 2 * u
    py = y + (s - 7) // 2 * u
    out = []
    for ch in text:
        g = PIX[ch]
        for r_, row in enumerate(g):
            for k, bit in enumerate(row):
                if bit == "1":
                    out.append(f'<rect x="{px + k * u:.1f}" y="{py + r_ * u:.1f}" width="{u}" height="{u}"/>')
        px += (len(g[0]) + 1) * u
    p.raw('<g fill="#ffffff" shape-rendering="crispEdges">' + "".join(out) + '</g>')


def speed_samples(p, x, y, c):
    """The icon at 4× and at its real sizes, 16, 20 and 24 pixels (Windows at 100, 125 and 150%)."""
    speed_icon(p, x, y, 16, c, zoom=4)
    p.t(x + 32, y + 80, "at 4×", 11, c["faint"], "middle")
    sx = x + 84
    for k, sz in enumerate((16, 20, 24)):
        speed_icon(p, sx, y + 40 - sz, sz, c)
        p.t(sx + sz / 2, y + 58, f"{sz} px", 10.5, c["faint"], "middle")
        sx += sz + 22
    for txt in ("12", "999"):     # the widest number still fits 16 px
        speed_icon(p, sx, y + 24, 16, c, text=txt)
        p.t(sx + 8, y + 58, "16 px", 10.5, c["faint"], "middle")
        sx += 16 + 22


def speed_systems(c):
    pw, ph = 420, 320
    p = Pic(3 * pw + 4 * 20, ph + 60, c)
    pad = 20
    titles = [("macOS: the Dock icon", "mac"), ("Linux: GNOME's top bar, KDE's panel", "linux"),
              ("Windows 11: the notification area", "windows")]
    for i, (t, sy) in enumerate(titles):
        x = pad + i * (pw + pad)
        y = 20
        p.t(x, y + 14, t, 14, bold=True)
        y += 28
        p.r(x, y, pw, ph, c["sheet"], c["line"], rx=8)
        if sy == "mac":
            dy = y + 60
            p.r(x + 40, dy, pw - 80, 78, c["tile"], rx=18, op=0.6)
            for k in range(5):
                tx_ = x + 58 + k * 64
                if k == 2:
                    icon(p, tx_, dy + 10, 56)
                    lab = "↓ 2.1 MB/s"
                    lw = tw(lab, 11) + 12
                    p.r(tx_ + 28 - lw / 2, dy + 46, lw, 17, "#1f1f1fdd", rx=8.5)
                    p.t(tx_ + 28, dy + 58.5, lab, 11, "#ffffff", "middle", bold=True)
                    p.ci(tx_ + 28, dy + 72, 2, c["text"])
                    p.badge("P7", tx_ + 56, dy + 8)
                else:
                    p.r(tx_, dy + 10, 56, 56, c["bar"], c["line"], rx=13)
            p.t(x + 20, y + 172, "While anything downloads, the total speed sits on the", 12, c["dim"])
            p.t(x + 20, y + 190, "icon's lower edge; nothing shows when nothing does.", 12, c["dim"])
        elif sy == "linux":
            # GNOME: the symbolic (monochrome) status icon with the speed as its label
            by = y + 20
            p.r(x + 20, by, pw - 40, 28, "#1b1b1b", rx=6)
            p.t(x + 120, by + 18.5, "Thu 10 Dec  09:41", 12, "#f2f2f2", "middle", bold=True)
            gx = x + pw - 170
            glyph(p, "down", gx, by + 14, "#f2f2f2", 0.8)
            p.t(gx + 12, by + 18.5, "2.1 MB/s", 12, "#f2f2f2")
            for k, g in enumerate(("search", "gear")):
                glyph(p, g, x + pw - 70 + k * 24, by + 14, "#f2f2f2", 0.75)
            p.badge("P7", gx + 4, by - 4)
            p.t(x + 20, by + 50, "GNOME: the symbolic status icon, the speed as its", 12, c["dim"])
            p.t(x + 20, by + 68, "label (the AppIndicator extension shows it).", 12, c["dim"])
            # KDE Plasma: its panel shows no label, so the icon carries the number, as on Windows
            ky = by + 96
            p.r(x + 20, ky, pw - 40, 30, "#2a2e32", rx=4)
            for k in range(3):
                glyph(p, ("search", "gear", "clock")[k], x + pw - 150 + k * 26, ky + 15, "#eff0f1", 0.7)
            speed_icon(p, x + pw - 182, ky + 7, 16, c)
            p.t(x + pw - 36, ky + 19.5, "09:41", 11.5, "#eff0f1", "end")
            p.badge("P7", x + pw - 174, ky - 4)
            p.t(x + 20, ky + 52, "KDE Plasma: no label there, so the icon carries the", 12, c["dim"])
            p.t(x + 20, ky + 70, "number, as on Windows. Hover texts give it in full.", 12, c["dim"])
        else:
            by = y + ph - 48
            p.r(x + 1, by, pw - 2, 47, c["bar"], rx=0)
            p.l(x + 1, by, x + pw - 1, by, c["line"])
            ix = x + pw - 170
            glyph(p, "chevdown", ix, by + 24, c["dim"], 0.7)
            speed_icon(p, ix + 16, by + 16, 16, c)
            p.t(x + pw - 18, by + 21, "09:41", 11.5, None, "end")
            p.t(x + pw - 18, by + 36, "10/12/2026", 11.5, None, "end")
            p.badge("P7", ix + 34, by + 8)
            for k, ln in enumerate(["In place of the app's picture, the speed's number",
                                    "alone, in MB/s, in a pixel font made for 16 px. The",
                                    "hover text gives the unit and the rest: “Herb's",
                                    "Download Manager · ↓ 2.1 MB/s · 2 downloading”."]):
                p.t(x + 20, y + 30 + 18 * k, ln, 12, c["dim"])
            speed_samples(p, x + 20, y + 108, c)
        # each system's Settings row (P6)
        ry = y + (ph - 44 if sy == "mac" else (ph - 40 if sy == "linux" else 232))
        p.t(x + 20 + tw(SPEED_ROW[sy], 12.5) * 1.06, ry + 12, SPEED_ROW[sy], 12.5, anchor="end")
        checkbox(p, x + 28 + tw(SPEED_ROW[sy], 12.5) * 1.06, ry + 1, True, "Show the download speed", size=12.5)
        p.t(x + 20, ry - 10, "Settings ▸ General:", 11.5, c["faint"])
    return p


def tip(p, x, y, s):
    base.tip(p, x, y, s, width=380)


# ---------------------------------------------------------------- the main window: categories in the sidebar

C_ROWS = [("lecture-07.pdf", "week 7") + r[2:] if r[0] == "report.pdf" else
          (("trip-videos.7z.001",) + r[1:] if r[0] == "holiday.part2.rar" else r) for r in mdm.T_ROWS]
base.KIND_GLYPH["001"] = "zip"     # a split 7z's first part
C_SIDE = [("All", "folder", 6, True), ("Music", "music", 0, False), ("Videos", "film", 1, False),
          ("Pictures", "photo", 0, False), ("Documents", "doc", 0, False), ("Programs", "app", 1, False),
          ("Archives", "zip", 3, False), ("Courses", "tag", 1, False), ("Other", "doc", 0, False),
          ("Downloading", "down", 2, True), ("Paused", "pausesm", 0, True), ("Finished", "check", 4, True),
          ("Unfinished", "clock", 2, True)]


def main_categories(c):
    saved = mdm.T_SIDE
    mdm.T_SIDE = C_SIDE
    try:
        p, x0, y0, body, foot_y, xs, lx = mdm.main_wide(c, C_ROWS, (3,))
    finally:
        mdm.T_SIDE = saved
    # Courses right-clicked: an outline round its row (as the Mac marks what a context menu is for)
    ry = body + 10 + 7 * 26
    p.r(x0 + 6, ry, SIDE - 12, 24, None, c["acc"], rx=6, sw=2)
    p.badge(5, x0 + SIDE - 62, body + 10 + 12)
    p.badge("P12", x0 + SIDE - 62, body + 10 + 26 * 6 + 12)
    items = [("Show in Finder", ""), ("Edit Category…", ""), "-", ("New Category…", "")]
    mx, my = x0 + 120, ry + 18
    _, mys, mw = menu(p, mx, my, items, w=190, hl="Edit Category…")
    p.badge("P13", mx + 180, mys["Show in Finder"] + 11)
    tip_in(p, mx + 196, mys["Edit Category…"], "Edit Category: open Settings ▸ Categories with Courses chosen",
           x0, 1265, 280)
    p.r(x0, y0, mdm.MW, H, None, c["frame"], rx=10)
    return p


# ---------------------------------------------------------------- New Download: files from inside a zip

ZIP = [  # depth, kind, name, size, ticked, open (None for a file; a closed folder names its count)
    (0, "dir", "2026-01 Lisbon", "412 MB", "some", True),
    (1, "photo", "IMG_0412.jpg", "4.1 MB", True, None),
    (1, "photo", "IMG_0413.jpg", "3.9 MB", False, None),
    (1, "film", "tram-28.mov", "96 MB", True, None),
    (1, "dir", "raw", "308 MB", False, "204 files"),
    (0, "dir", "2026-03 Kyoto", "820 MB", False, "388 files"),
    (0, "dir", "2026-06 Iceland", "1.1 GB", False, "402 files"),
    (0, "doc", "captions.txt", "12 KB", True, None),
    (0, "doc", "README.txt", "2 KB", True, None),
]
ZNAME = "photos-2026.zip"
ZLINK = "https://files.example.org/archive/photos-2026.zip"


def zip_tree(p, x, y, w, rows):
    c = p.c
    h = 27 + 24 * len(rows) + 6
    p.r(x, y, w, h, c["bg"], c["frame"], rx=4)
    table_header(p, x, y, w, [("Name", w - 110), ("Size", 110)], sort=None)
    yy = y + 27
    for i, (d, kind, name, size, on, op) in enumerate(rows):
        if i % 2:
            p.r(x + 1, yy, w - 2, 24, c["stripe"])
        ix = x + 10 + d * 20
        if kind == "dir":
            glyph(p, "chevdown" if op is True else "chev", ix + 4, yy + 12, c["dim"], 0.7)
        tri(p, ix + 14, yy + 5, on)
        glyph(p, "folder" if kind == "dir" else kind, ix + 42, yy + 12, c["dim"], 0.8)
        label = name + (f"  ({op})" if isinstance(op, str) else "")
        p.t(ix + 56, yy + 16.5, label, 12.5, c["text"] if on else c["dim"])
        p.t(x + w - 100, yy + 16.5, size, 12.5, c["text"] if on else c["dim"])
        yy += 24
    return h


def zip_window(c, state=""):
    w = 660
    h = {"": 580, "reading": 320, "whole": 340}[state]
    p = Pic(w + 40, h + 40, c)
    x = 20
    top = frame(p, x, 20, w, h, "New Download", fixed=False)
    lx, fx, fw = x + 100, x + 110, w - 130
    y = top + 20
    p.t(lx, y + 16, "Link:", 13, anchor="end")
    field(p, fx, y, fw, ZLINK)
    y += 38
    by = top + h - TBH["mac"] - 46
    bx = x + w - 20
    if state == "":
        p.t(lx, y + 16, "Zip:", 13, anchor="end")
        glyph(p, "zip", fx + 8, y + 12, c["dim"], 0.9)
        p.t(fx + 22, y + 16, ZNAME, 13.5, bold=True)
        p.t(fx + 30 + tw(ZNAME, 13.5) * 1.06, y + 16, "2.4 GB unpacked · 1,204 files", 13, c["dim"])
        y += 34
        p.t(lx, y + 16, "Files:", 13, anchor="end")
        field(p, fx, y, 240, placeholder="Filter by name")
        glyph(p, "search", fx + 228, y + 12, c["faint"], 0.7)
        y += 32
        th = zip_tree(p, fx, y, fw, ZIP)
        p.badge("P14", fx + fw - 4, y - 32)
        y += th + 8
        p.t(fx, y + 12, "4 of 1,204 files · 100 MB to download", 12.5, c["dim"])
        y += 30
        p.t(lx, y + 16, "Save to:", 13, anchor="end")
        p.t(fx, y + 16, "~/Downloads/photos-2026", 13)
        button(p, x + w - 20 - 84, y - 1, "Choose…", w=84)
        y += 34
        p.t(fx, y + 4, "The ticked files, unpacked into a folder named after the zip. With every file ticked,", 11.5,
            c["dim"])
        p.t(fx, y + 20, "the zip itself is saved.", 11.5, c["dim"])
        bx -= button(p, bx - 100, by, "Download", w=100, default=True) + 8
        dx = bx + 8
        bx -= button(p, bx - 70, by, "Add", w=70) + 8
        button(p, bx - 80, by, "Cancel", w=80)
        tip_in(p, dx - 160, 0, "Download: fetch only the ticked files' parts of the zip, each unpacked as it "
               "arrives (Return)", x, w, 330, above=by)
        p.badge(14, x + 90, top - 14)
    elif state == "reading":
        p.r(fx, y, fw, 150, c["sheet"], c["line"], rx=6)
        cx = fx + fw / 2
        draw_glyph(p, "spinner", cx, y + 52, c["acc"], 1.4)
        p.t(cx, y + 88, "Reading the zip's list of files…", 13.5, anchor="middle")
        p.t(cx, y + 108, "Only the end of the zip is fetched for it", 12, c["dim"], "middle")
        p.badge("P15", fx + fw - 4, y)
        bx -= button(p, bx - 100, by, "Download", w=100, default=True) + 8
        dx = bx + 8
        bx -= button(p, bx - 70, by, "Add", w=70) + 8
        button(p, bx - 80, by, "Cancel", w=80)
        tip_in(p, dx - 200, 0, "Download: download the whole zip now, without waiting for its list (Return)", x, w,
               320, above=by)
    else:      # the server sends no ranges: New Download as today, the whole zip
        p.t(lx, y + 16, "Name:", 13, anchor="end")
        field(p, fx, y, fw, ZNAME)
        y += 36
        p.t(lx, y + 16, "Save to:", 13, anchor="end")
        p.t(fx, y + 16, "~/Downloads", 13)
        button(p, x + w - 20 - 84, y - 1, "Choose…", w=84)
        y += 36
        p.t(lx, y + 16, "Connections:", 13, anchor="end")
        popup_dim(p, fx, y, 70, "1")
        y += 36
        p.t(lx, y + 16, "Size:", 13, anchor="end")
        p.t(fx, y + 16, "1.9 GB, not resumable", 13, c["dim"])
        y += 30
        p.t(fx, y + 10, "This server sends the zip only whole, so its files can't be picked: the whole zip is", 11.5,
            c["dim"])
        p.t(fx, y + 26, "downloaded.", 11.5, c["dim"])
        p.badge("P16", fx + fw - 4, y)
        bx -= button(p, bx - 100, by, "Download", w=100, default=True) + 8
        bx -= button(p, bx - 70, by, "Add", w=70) + 8
        button(p, bx - 80, by, "Cancel", w=80)
    return p


def zip_states(c):
    return grid(c, [zip_window(c, "reading"), zip_window(c, "whole")],
                ["1. Reading the list of files (a second or two)", "2. A server that sends only whole files"], 2, 0.8)


# ---------------------------------------------------------------- the Download window: proxy, auto speed-up

def dl_window(c, tab, state=""):
    w, h = 720, 470 if tab == "Options" else 470
    p = Pic(w + 40, h + 40, c)
    x = 20
    top = frame(p, x, 20, w, h, "ubuntu-24.04-desktop-amd64.iso", fixed=False)
    y = top + 16
    segbar(p, x + 16, y, w - 32, 18, .47, "run", [(0, .2, "done"), (.25, .38), (.5, .62), (.75, .84)])
    for f in (.25, .5, .75):
        p.l(x + 16 + f * (w - 32), y, x + 16 + f * (w - 32), y + 18, c["bg"], 1)
    p.badge(17, x + 16, y)
    y += 30
    p.t(x + 16, y + 20, "47%", 22, bold=True)
    if state == "reconnect":
        draw_glyph(p, "spinner", x + 84, y + 14, c["acc"], 0.8)
        p.t(x + 98, y + 19, "2.8 GB / 5.9 GB  ·  Reconnecting through 127.0.0.1:1080…", 13, c["dim"])
        p.badge("P20", x + 470, y + 4)
    else:
        p.t(x + 76, y + 19, "2.8 GB / 5.9 GB  ·  9.1 MB/s  ·  6 min left", 13, c["dim"])
    bx = x + w - 16
    bx -= button(p, bx - 70, y, "Close", w=70) + 8
    button(p, bx - 80, y, "Pause", w=80)
    y += 44
    tabs = ["Info", "Connections", "Mirrors", "Options"]
    tx = x + w / 2 - 170
    p.r(tx, y, 340, 26, c["btn"], rx=6)
    for i, t in enumerate(tabs):
        if t == tab:
            p.r(tx + 2 + i * 85, y + 2, 81, 22, c["bg"], c["frame"], rx=5, sw=0.6)
        p.t(tx + 42.5 + i * 85, y + 17.5, t, 12.5, anchor="middle", bold=t == tab)
    p.badge(18, tx + 340, y)
    y += 38
    bh = top + h - TBH["mac"] - 16 - y
    p.r(x + 16, y, w - 32, bh, c["sheet"], c["line"], rx=6)
    ix, iy, iw = x + 28, y + 12, w - 56
    if tab == "Options":
        p.t(ix + 110, iy + 16, "Connections:", 13, anchor="end")
        popup(p, ix + 120, iy, 70, "32")
        iy += 36
        p.t(ix + 110, iy + 16, "Speed limit:", 13, anchor="end")
        checkbox(p, ix + 120, iy + 5, False, "Limit to")
        field(p, ix + 200, iy, 70, "", placeholder="10")
        popup(p, ix + 276, iy, 80, "MB/s")
        iy += 36
        p.t(ix + 110, iy + 16, "Checksum:", 13, anchor="end")
        popup(p, ix + 120, iy, 100, "SHA-256")
        field(p, ix + 228, iy, 360, "c3f2a1…e09b", mono=True)
        iy += 30
        p.t(ix + 120, iy + 12, "Checked once every byte is in, before the file gets its name", 12, c["dim"])
        iy += 34
        py = iy
        p.t(ix + 110, iy + 16, "Proxy:", 13, anchor="end")
        if state == "menu":
            popup(p, ix + 120, iy, 150, "System proxy")
        else:
            popup(p, ix + 120, iy, 150, "Custom")
            bad = state == "bad"
            field(p, ix + 278, iy, 310, "socks5://127.0.0.1:1080" if not bad else "127.0.0.1:1080x", mono=True,
                  focus=bad)
            if bad:
                p.r(ix + 278, iy, 310, 24, None, c["red"], rx=5, sw=2)
                p.t(ix + 278, iy + 42, "Not a proxy address: type one like socks5://host:1080 or", 12, c["red"])
                p.t(ix + 278, iy + 58, "http://host:8080", 12, c["red"])
                p.badge("P19", ix + 598, iy)
            else:
                p.t(ix + 120, iy + 42, "Changed while it runs, it reconnects through the new one and goes on from "
                    "where it was", 12, c["dim"])
        p.badge("P17", ix + 4, py + 2)
        if state == "menu":
            _, mys, _ = menu(p, ix + 120, py + 26, [("System proxy", "", "t"), ("No proxy", ""), "-",
                                                     ("Custom", "")], w=150, hl="No proxy")
            p.badge("P18", ix + 262, py + 30)
            tip_in(p, ix + 280, mys["No proxy"], "No proxy: this download connects straight to its servers, "
                   "whatever the system is set to", x, w, 300)
        elif state == "":
            tip_in(p, ix + 278, py + 56, "Proxy address: socks5://, socks5h:// or http://, then host:port; a user "
                   "name and password as user:password@ before the host", x, w, 340)
    elif tab == "Connections":
        cols = [("Source", 150), ("Range", 170), ("Downloaded", 100), ("Speed", 90), ("State", iw - 510)]
        data = [("releases.example.com", "1.2 GB – 1.5 GB", "310 MB", "2.6 MB/s", "Downloading"),
                ("releases.example.com", "2.2 GB – 2.9 GB", "520 MB", "2.4 MB/s", "Downloading"),
                ("mirror.example.net", "3.6 GB – 3.7 GB", "460 MB", "2.2 MB/s", "Downloading"),
                ("releases.example.com", "4.9 GB – 5.0 GB", "350 MB", "1.9 MB/s", "Downloading"),
                ("releases.example.com", "5.4 GB – 5.6 GB", "120 MB", "0.1 MB/s", "Downloading"),
                ("mirror.example.net", "5.7 GB – 5.9 GB", "90 MB", "0.1 MB/s", "Downloading")]
        p.r(ix, iy, iw, bh - 60, c["bg"], c["frame"], rx=4)
        table_header(p, ix, iy, iw, cols, sort=None)
        yy = iy + 27
        for i, row in enumerate(data):
            if i % 2:
                p.r(ix + 1, yy, iw - 2, 26, c["stripe"])
            cx = ix
            for (cn, cw), v in zip(cols, row):
                p.t(cx + 10, yy + 17.5, v, 12.5)
                cx += cw
            yy += 26
        by = y + bh - 38
        small_btn(p, ix, by, "plus", w=30, h=24)
        small_btn(p, ix + 34, by, "minus", w=30, h=24)
        p.t(ix + 76, by + 16, "6 of 32 connections in use: a 7th made it no faster", 12.5, c["dim"])
        p.badge("P21", ix + 76 + tw("6 of 32 connections in use: a 7th made it no faster", 12.5) + 20, by + 4)
        tip_in(p, ix, 0, "Add a connection now; from then on this download keeps the number you set", x, w, 300,
               above=by)
    return p


def proxy_states(c):
    pics = [dl_window(c, "Options", "menu"), dl_window(c, "Options", "bad"), dl_window(c, "Options", "reconnect")]
    return grid(c, pics, ["1. The Proxy menu: No proxy's hover text", "2. An address that isn't one",
                          "3. Changed while it runs: it reconnects"], 3, 0.55)


# ---------------------------------------------------------------- aria2: the states

def aria2_states(c):
    pics = [S(c, "Connections", "off", badges=False), S(c, "Connections", "busy", badges=False),
            S(c, "Connections", "token-ask", badges=False)]
    p = grid(c, pics, ["1. Off (as it starts): the rows dimmed", "2. The port is taken by another app",
                       "3. New Token pressed: the question"], 3, 0.46)
    return p


def categories_states(c):
    pics = [S(c, "Categories", "new", badges=False), S(c, "Categories", "clash", badges=False),
            S(c, "Categories", "off", badges=False)]
    return grid(c, pics, ["1. + pressed: a new category named in place", "2. A file type already in another "
                          "category", "3. Folders off: categories only group the list"],
                3, 0.5)


def speed_settings(c):
    pics = [S(c, "General", "speedtip", system=sy, badges=False) for sy in ("mac", "linux", "windows")]
    return grid(c, pics, ["macOS: Dock, its hover text", "Linux: Status area, its hover text",
                          "Windows: Notification area, its hover text"], 3, 0.5)


def main():
    os.makedirs(OUT, exist_ok=True)
    pics = {
        "settings-general-language": lambda c: S(c, "General", extra=52),
        "settings-general-language-states": language_states,
        "language-import": language_import,
        "speed-systems": speed_systems,
        "speed-settings-systems": speed_settings,
        "main-categories": main_categories,
        "settings-categories": lambda c: S(c, "Categories"),
        "settings-categories-states": categories_states,
        "zip-pick": lambda c: zip_window(c),
        "zip-states": zip_states,
        "download-proxy": lambda c: dl_window(c, "Options"),
        "download-proxy-states": proxy_states,
        "download-connections-auto": lambda c: dl_window(c, "Connections"),
        "settings-connections-aria2": lambda c: S(c, "Connections", extra=60),
        "settings-connections-aria2-states": aria2_states,
    }
    for name, f in pics.items():
        for c, suffix in ((LIGHT, ""), (DARK, "-dark")):
            with open(os.path.join(OUT, f"{name}{suffix}.svg"), "w") as fh:
                fh.write(f(c).svg())


if __name__ == "__main__":
    main()
