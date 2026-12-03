#!/usr/bin/env python3
"""Rough desktop mockups for Herb's Download Manager in egui (arrangement and proportions only).

Neutral greys and placeholder glyphs; the only colours are the ones the spec names (§6: green done, accent working,
grey waiting; red for failures and destructive buttons) and the app icon. Orange numbers point to the rows of
references.md. Every picture is drawn light and dark (NAME.svg and NAME-dark.svg). The Mac's window buttons are drawn;
title-bars.svg shows how Linux and Windows differ.
Usage: python3 mockups.py OUTDIR
"""
import os
import sys
from xml.sax.saxutils import escape

OUT = sys.argv[1] if len(sys.argv) > 1 else "."
FONT = "-apple-system, 'Helvetica Neue', Helvetica, Arial, sans-serif"
TB = 28      # native title bar (Mac)
HDR = 44     # the header row (toolbar), drawn by egui
FOOT = 26    # footer (status line)
SIDE = 200   # sidebar

LIGHT = dict(name="light", bg="#ffffff", title="#e3e3e3", bar="#f2f2f2", side="#ececec", line="#cfcfcf",
             btn="#e4e4e4", frame="#c4c4c4", text="#1f1f1f", dim="#6e6e6e", faint="#a0a0a0", stripe="#f6f6f6",
             sel="#c9d6ea", seltext="#1f1f1f", field="#ffffff", acc="#3a73d0", ok="#3c9a4c", wait="#cdcdcd",
             red="#c0392b", badge="#e07b00", menu="#fafafa", menuhl="#3a73d0", scrim="#00000059",
             tip="#fbfbfb", tiptext="#1f1f1f", tipline="#bdbdbd", tile="#cbcbcb", sheet="#f7f7f7", mono="#f4f4f4")
DARK = dict(name="dark", bg="#1e1e1e", title="#353535", bar="#2a2a2a", side="#252525", line="#454545",
            btn="#3b3b3b", frame="#555555", text="#e8e8e8", dim="#a2a2a2", faint="#707070", stripe="#232323",
            sel="#34496b", seltext="#ffffff", field="#151515", acc="#5b92e5", ok="#57b366", wait="#4f4f4f",
            red="#e0705f", badge="#ff9a1f", menu="#2d2d2d", menuhl="#3f6fc0", scrim="#00000088",
            tip="#383838", tiptext="#ececec", tipline="#5c5c5c", tile="#4d4d4d", sheet="#2b2b2b", mono="#1a1a1a")

NARROW = set("iljtfr.,()'|1I:! ·")
WIDE = set("mwMW")


def tw(s, size=13):
    w = 0.0
    for ch in s:
        w += 3.8 if ch in NARROW else 10.6 if ch in WIDE else 8.6 if ch.isupper() else 7.0
    return w * size / 13


class Pic:
    def __init__(self, w, h, c):
        self.w, self.h, self.c, self.o, self.late = w, h, c, [], []
        self.nobadge = False

    # primitives
    def r(self, x, y, w, h, fill=None, stroke=None, rx=0, sw=1, dash=False, op=None):
        st = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
        d = ' stroke-dasharray="4 3"' if dash else ""
        o = f' opacity="{op}"' if op is not None else ""
        self.o.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" rx="{rx}" '
                      f'fill="{fill or "none"}"{st}{d}{o}/>')

    def t(self, x, y, s, size=13, col=None, anchor="start", bold=False, mono=False, italic=False):
        col = col or self.c["text"]
        b = ' font-weight="600"' if bold else ""
        i = ' font-style="italic"' if italic else ""
        f = ' font-family="Menlo, Consolas, monospace"' if mono else ""
        self.o.append(f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{col}" '
                      f'text-anchor="{anchor}"{b}{i}{f}>{escape(s)}</text>')

    def l(self, x1, y1, x2, y2, col=None, sw=1, cap="butt"):
        self.o.append(f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" '
                      f'stroke="{col or self.c["line"]}" stroke-width="{sw}" stroke-linecap="{cap}"/>')

    def ci(self, cx, cy, r, fill=None, stroke=None, sw=1):
        st = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
        self.o.append(f'<circle cx="{cx:.1f}" cy="{cy:.1f}" r="{r}" fill="{fill or "none"}"{st}/>')

    def p(self, d, fill=None, stroke=None, sw=1.5):
        st = f' stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round" stroke-linecap="round"' if stroke else ""
        self.o.append(f'<path d="{d}" fill="{fill or "none"}"{st}/>')

    def raw(self, s):
        self.o.append(s)

    def badge(self, n, x, y):
        """An orange number: the row of references.md this part comes from. Drawn last, over everything."""
        if self.nobadge:
            return
        n = str(n)
        w = max(16, 7 * len(n) + 8)
        self.late.append(f'<rect x="{x - w / 2:.1f}" y="{y - 8:.1f}" width="{w}" height="16" rx="8" '
                         f'fill="{self.c["badge"]}"/><text x="{x:.1f}" y="{y + 4:.1f}" font-size="10.5" '
                         f'font-weight="700" fill="#ffffff" text-anchor="middle">{n}</text>')

    def inner(self):
        return f'<rect width="{self.w}" height="{self.h}" fill="{self.c["bg"]}"/>' + "".join(self.o + self.late)

    def svg(self):
        return (f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
                f'width="{self.w}" height="{self.h}" viewBox="0 0 {self.w} {self.h}" font-family="{FONT}">'
                f'<rect width="{self.w}" height="{self.h}" fill="{self.c["bg"]}"/>' + "".join(self.o + self.late)
                + "</svg>")


# glyphs: monochrome line icons drawn at a 16-point box centred on (x, y)
def glyph(p, name, x, y, col, s=1.0, on=False):
    k = s
    def P(d, fill=None, sw=1.6):
        p.raw(f'<g transform="translate({x:.1f},{y:.1f}) scale({k})"><path d="{d}" fill="{fill or "none"}" '
              f'stroke="{col}" stroke-width="{sw}" stroke-linejoin="round" stroke-linecap="round"/></g>')
    if name == "newdl":     # a link with a small plus
        P("M-7 2 L-3 -2 M-5 -4 l2 -2 a3 3 0 0 1 4 4 l-2 2 M-5 4 l-2 2 a3 3 0 0 1 -4 -4 l2 -2")
        P("M4 1 v8 M0 5 h8")
    elif name == "play":
        P("M-4 -6 L6 0 L-4 6 Z", fill=col)
    elif name == "pause":
        P("M-4 -6 v12 M4 -6 v12", sw=3)
    elif name == "startq":
        P("M-1 -5 h8 M-1 0 h8 M-1 5 h8")
        P("M-8 -8 L-3 -5 L-8 -2 Z", fill=col, sw=1)
    elif name == "stopq":
        P("M0 -7 a7 7 0 1 1 -0.01 0 Z")
        P("M-2.5 -2.5 h5 v5 h-5 Z", fill=col, sw=1)
    elif name == "stopall":
        P("M-6 -6 h12 v12 h-12 Z", fill=col)
    elif name == "trash":
        P("M-7 -4 h14 M-3 -4 v-2 h6 v2 M-5 -4 l1 11 h8 l1 -11")
    elif name == "gear":
        P("M0 -4 a4 4 0 1 1 -0.01 0 Z")
        P("M0 -8 v2 M0 6 v2 M-8 0 h2 M6 0 h2 M-5.6 -5.6 l1.4 1.4 M4.2 4.2 l1.4 1.4 M-5.6 5.6 l1.4 -1.4 M4.2 -4.2 l1.4 -1.4",
          sw=2.2)
    elif name == "search":
        P("M-2 -7 a5 5 0 1 1 -0.01 0 Z M2 2 l5 5")
    elif name == "pin":
        P("M-3 -7 h6 l-1 5 l3 3 h-10 l3 -3 Z M0 1 v7", fill=col if on else None)
    elif name == "menu":
        P("M-7 -5 h14 M-7 0 h14 M-7 5 h14")
    elif name == "folder":
        P("M-7 -5 h5 l2 2 h7 v9 h-14 Z")
    elif name == "down":
        P("M0 -6 v11 M-4 1 l4 4 l4 -4")
    elif name == "check":
        P("M0 -7 a7 7 0 1 1 -0.01 0 Z M-3 0 l2 2.5 l4 -5")
    elif name == "clock":
        P("M0 -7 a7 7 0 1 1 -0.01 0 Z M0 -4 v4 l3 2")
    elif name == "pausesm":
        P("M-3 -5 v10 M3 -5 v10", sw=2)
    elif name == "doc":
        P("M-5 -7 h7 l3 3 v11 h-10 Z")
    elif name == "zip":
        P("M-5 -7 h10 v14 h-10 Z M0 -7 v2 M0 -3 v2 M0 1 v2")
    elif name == "music":
        P("M-2 4 v-10 l7 -2 v10 M-2 4 a2 2 0 1 1 -0.01 0 M5 2 a2 2 0 1 1 -0.01 0")
    elif name == "photo":
        P("M-7 -5 h14 v10 h-14 Z M-5 3 l3 -4 l3 3 l2 -2 l3 3")
    elif name == "film":
        P("M-7 -5 h14 v10 h-14 Z M-4 -5 v10 M4 -5 v10")
    elif name == "app":
        P("M-6 -6 h12 v12 h-12 Z M-3 -1 h6 M0 -4 v6")
    elif name == "chev":
        P("M-2 -4 l4 4 l-4 4")
    elif name == "chevdown":
        P("M-4 -2 l4 4 l4 -4")
    elif name == "x":
        P("M-4 -4 l8 8 M4 -4 l-8 8")
    elif name == "plus":
        P("M0 -5 v10 M-5 0 h10")
    elif name == "minus":
        P("M-5 0 h10")
    elif name == "tick":
        P("M-4 0 l3 3 l5 -6", sw=2)


KIND_GLYPH = dict(iso="app", mp4="film", pdf="doc", zip="zip", dmg="app", mp3="music", md="doc", rar="zip", jpg="photo")


def tbutton(p, x, y, g, on=False, disabled=False, w=32, h=28, framed=True):
    c = p.c
    if framed:
        p.r(x, y, w, h, c["btn"], rx=6)
    glyph(p, g, x + w / 2, y + h / 2, c["faint"] if disabled else (c["acc"] if on else c["text"]), on=on)


def button(p, x, y, label, w=None, default=False, danger=False, disabled=False, h=26, size=13):
    c = p.c
    w = w or tw(label, size) + 26
    if default:
        p.r(x, y, w, h, c["acc"], rx=6)
        p.t(x + w / 2, y + h / 2 + 4.5, label, size, "#ffffff", "middle", bold=False)
    else:
        p.r(x, y, w, h, c["btn"], c["frame"] if p.c["name"] == "light" else None, rx=6, sw=0.6)
        col = c["faint"] if disabled else (c["red"] if danger else c["text"])
        p.t(x + w / 2, y + h / 2 + 4.5, label, size, col, "middle")
    return w


def field(p, x, y, w, text="", placeholder="", h=24, mono=False, focus=False):
    c = p.c
    p.r(x, y, w, h, c["field"], c["acc"] if focus else c["frame"], rx=5, sw=2 if focus else 1)
    if text:
        p.t(x + 7, y + h / 2 + 4.5, text, 12.5, mono=mono)
    elif placeholder:
        p.t(x + 7, y + h / 2 + 4.5, placeholder, 12.5, c["faint"])


def popup(p, x, y, w, text, h=24):
    c = p.c
    p.r(x, y, w, h, c["btn"], c["frame"] if c["name"] == "light" else None, rx=5, sw=0.6)
    p.t(x + 8, y + h / 2 + 4.5, text, 12.5)
    glyph(p, "chevdown", x + w - 12, y + h / 2, c["dim"], 0.8)


def checkbox(p, x, y, on, label="", disabled=False, size=13):
    c = p.c
    if on:
        p.r(x, y, 14, 14, c["acc"], rx=3)
        glyph(p, "tick", x + 7, y + 7, "#ffffff", 0.8)
    else:
        p.r(x, y, 14, 14, c["field"], c["frame"], rx=3)
    if label:
        p.t(x + 20, y + 11.5, label, size, c["faint"] if disabled else c["text"])


def segbar(p, x, y, w, h, frac, state="run", segs=None):
    """The file's segments: green done, accent working, grey gaps (§6); a thin line where each segment starts."""
    c = p.c
    p.r(x, y, w, h, c["wait"], rx=h / 2 if h < 6 else 3)
    if state == "done":
        p.r(x, y, w, h, c["ok"], rx=h / 2 if h < 6 else 3)
        return
    segs = segs or [(0, frac)]
    for a, b, *rest in [(s[0], s[1], *(s[2:] or ["run"])) for s in segs]:
        col = c["ok"] if (rest and rest[0] == "done") else (c["acc"] if state == "run" else c["dim"])
        if state == "fail":
            col = c["red"]
        p.r(x + a * w, y, max(1, (b - a) * w), h, col)


def menu(p, x, y, items, w=None, hl=None):
    """An egui popup menu: label, shortcut, '>' for a submenu, a tick, dimmed items, '-' for a line.
    Returns the menu's height and the y of each item."""
    c = p.c
    w = w or max(tw(i[0], 13) + (tw(i[1], 12) if len(i) > 1 and i[1] else 0) for i in items if i != "-") + 70
    hgt = sum(9 if i == "-" else 22 for i in items) + 10
    p.r(x + 2, y + 3, w, hgt, "#00000022", rx=8)
    p.r(x, y, w, hgt, c["menu"], c["frame"], rx=8)
    yy = y + 5
    ys = {}
    for n, it in enumerate(items):
        if it == "-":
            p.l(x + 8, yy + 4.5, x + w - 8, yy + 4.5)
            yy += 9
            continue
        label, sc = it[0], (it[1] if len(it) > 1 else "")
        flags = it[2] if len(it) > 2 else ""
        ys[label] = yy
        col = c["text"]
        if hl == label:
            p.r(x + 5, yy, w - 10, 22, c["menuhl"], rx=5)
            col = "#ffffff"
        if "d" in flags:
            col = c["faint"]
        if "t" in flags:
            glyph(p, "tick", x + 15, yy + 11, col, 0.7)
        p.t(x + 26, yy + 15.5, label, 13, col)
        if ">" in flags:
            glyph(p, "chev", x + w - 14, yy + 11, col, 0.8)
        elif sc:
            p.t(x + w - 12, yy + 15.5, sc, 12, "#ffffff" if hl == label else c["dim"], "end")
        yy += 22
    return hgt, ys, w


TBH = dict(mac=28, linux=36, windows=30)   # each system's native title bar (A); B's one row is BROW tall
BROW = 52


def win_buttons(p, x, y, w, h, system):
    """The window buttons as each system draws them: the Mac's three lights at the left; GNOME's round tiles
    (minimize, maximize, close) at the right; Windows 11's 46-wide minimize, maximize (a square) and close."""
    c = p.c
    if system == "mac":
        for i, col in enumerate(["#ec6a5e", "#f4bf4f", "#61c554"]):
            p.ci(x + 18 + 20 * i, y + h / 2, 6, col)
    elif system == "linux":
        for i in range(3):
            cx = x + w - 18 - 30 * (2 - i) - 6
            p.ci(cx, y + h / 2, 12, c["tile"])
            if i == 0:
                p.l(cx - 4, y + h / 2 + 3.5, cx + 4, y + h / 2 + 3.5, c["text"], 1.4)
            elif i == 1:
                p.r(cx - 4, y + h / 2 - 4, 8, 8, None, c["text"], sw=1.3)
            else:
                glyph(p, "x", cx, y + h / 2, c["text"], 0.8)
    else:
        for i in range(3):
            cx = x + w - 46 * (3 - i) + 23
            if i == 0:
                p.l(cx - 5, y + h / 2, cx + 5, y + h / 2, c["text"], 1)
            elif i == 1:
                p.r(cx - 5, y + h / 2 - 5, 10, 10, None, c["text"], sw=1)
            else:
                glyph(p, "x", cx, y + h / 2, c["text"], 0.9)


def window(p, x, y, w, h, title, active=True, system="mac"):
    """A window with the smallest native title bar showing only its name (option A); returns the content's top."""
    c = p.c
    tb = TBH[system]
    rx = 10 if system == "mac" else 8
    p.r(x, y, w, h, c["bg"], c["frame"], rx=rx)
    p.raw(f'<path d="M{x} {y + tb} v{-tb + rx} a{rx} {rx} 0 0 1 {rx} -{rx} h{w - 2 * rx} a{rx} {rx} 0 0 1 {rx} {rx} '
          f'v{tb - rx} Z" fill="{c["title"]}"/>')
    p.l(x, y + tb, x + w, y + tb, c["line"])
    if system == "windows":
        p.raw(f'<image href="../../icon/icon.svg" x="{x + 9}" y="{y + 7}" width="16" height="16"/>')
        p.t(x + 32, y + 19.5, title, 12)
    else:
        p.t(x + w / 2, y + tb / 2 + 4.5, title, 13, bold=True, anchor="middle")
    if active:
        win_buttons(p, x, y, w, tb, system)
    else:
        for i in range(3):
            p.ci(x + 18 + 20 * i, y + tb / 2, 6, c["faint"])
    return y + tb


def tip(p, x, y, s, anchor="start", width=300):
    """A hover text, wrapped to a fixed width, never cut short."""
    c = p.c
    words, lines, cur = s.split(" "), [], ""
    for wd in words:
        trial = (cur + " " + wd).strip()
        if tw(trial, 12) * 1.08 > width - 18 and cur:
            lines.append(cur)
            cur = wd
        else:
            cur = trial
    lines.append(cur)
    w = min(width, max(tw(ln, 12) * 1.08 for ln in lines) + 18)
    if anchor == "end":
        x -= w
    elif anchor == "middle":
        x -= w / 2
    h = 8 + 16 * len(lines)
    out = (f'<rect x="{x + 1:.1f}" y="{y + 2:.1f}" width="{w:.1f}" height="{h}" rx="5" fill="#00000026"/>'
           f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h}" rx="5" fill="{c["tip"]}" '
           f'stroke="{c["tipline"]}" stroke-width="0.8"/>')
    for i, ln in enumerate(lines):
        out += (f'<text x="{x + 9:.1f}" y="{y + 16 + 16 * i:.1f}" font-size="12" '
                f'fill="{c["tiptext"]}">{escape(ln)}</text>')
    p.late.append(out)
    return h


# ---------------------------------------------------------------- main window

ROWS = [
    # name, note, status, size, speed, left, conns, mirrors, added, state, fraction, segments
    ("ubuntu-24.04-desktop-amd64.iso", "", "Downloading 47%", "2.8 GB / 5.9 GB", "9.1 MB/s", "6 min", "4 / 32",
     "2 / 3", "Today 09:12", "run", .47, [(0, .2, "done"), (.25, .38), (.5, .62), (.75, .84)]),
    ("Big Buck Bunny.mp4", "for the demo", "Downloading 12%", "120 MB / 1.0 GB", "1.6 MB/s", "9 min", "6 / 6",
     "1 / 1", "Today 09:05", "run", .12, None),
    ("photos-2026.zip", "Anna's trip", "Paused 63%", "630 MB / 1.0 GB", "", "", "8", "2 of 2", "Today 08:51",
     "pause", .63, None),
    ("setup-tools.dmg", "", "Waiting", "0 B / 88 MB", "", "", "", "0 of 1", "Today 08:50", "wait", 0, None),
    ("podcast-ep12.mp3", "", "Failed (404 Not Found)", "0 B / Unknown", "", "", "", "0 of 1", "Yesterday 22:14",
     "fail", .0, None),
    ("report.pdf", "tax 2026", "Finished", "2.4 MB", "", "", "4", "1 of 1", "Yesterday 18:02", "done", 1, None),
    ("README.md", "", "Finished", "4 KB", "", "", "1", "1 of 1", "Yesterday 17:40", "done", 1, None),
    ("archive-part2.rar", "", "Finished", "1.9 GB", "", "", "32", "3 of 3", "2 Dec 11:30", "done", 1, None),
]
COLS = [("Name", 236), ("Note", 104), ("Status", 132), ("Size", 120), ("Speed", 70), ("Time Left", 70),
        ("Connections", 84), ("Mirrors", 62), ("Date Added", 122)]
W, H = 1200, 700
TOOLBAR = [[("newdl", "new")], [("play", "resume"), ("pause", "pause")], [("startq", "startq"), ("stopq", "stopq")],
           [("stopall", "stopall")], [("trash", "delete")], [("gear", "settings")]]


def toolbar_buttons(p, bx, by, dis, badges, y_badge):
    c = p.c
    xs = {}
    for gi, g in enumerate(TOOLBAR):
        for name, key in g:
            tbutton(p, bx, by, name, disabled=key in dis)
            xs[name] = bx
            bx += 38
        if gi < len(TOOLBAR) - 1:
            p.l(bx + 2, by + 5, bx + 2, by + 23, c["line"])
            bx += 12
    if badges:
        p.badge(2, xs["newdl"] + 16, y_badge)
        p.badge(2, xs["gear"] + 16, y_badge)
    return bx, xs


def right_group(p, rx, by, xs, keep_on, menu_open, search_open, badges, y_badge):
    """Search, Keep on Top and ☰, ending at rx."""
    for name, on in (("menu", menu_open), ("pin", keep_on), ("search", search_open)):
        rx -= 32
        tbutton(p, rx, by, name, on=on)
        xs[name] = rx
        rx -= 6
    if badges:
        p.badge(9, xs["search"] + 16, y_badge)
        p.badge(3, xs["pin"] + 16, y_badge)
        p.badge(4, xs["menu"] + 16, y_badge)
    return xs


def disabled_for(variant):
    if variant == "empty":     # nothing in the list, the queue stopped: only New Download, Start Queue, Settings
        return {"resume", "pause", "stopq", "stopall", "delete"}
    return {"startq"}          # the queue runs: Start Queue is dimmed


def main_frame(p, x0, y0, system, option, variant, badges=True):
    """Draws the window's frame and its top: option A, the native title bar and the header row under it; option B,
    one row that is the title bar and the toolbar together. Returns the body's top and the buttons' places."""
    c = p.c
    dis = disabled_for(variant)
    keep_on, menu_open, search_open = variant == "menu", variant == "menu", variant == "search"
    if option == "A":
        top = window(p, x0, y0, W, H, "Herb's Download Manager", system=system)
        if badges:
            p.badge(1, x0 + W / 2 + 108 if system != "windows" else x0 + 200, y0 + 14)
        p.r(x0, top, W, HDR, c["bar"])
        p.l(x0, top + HDR, x0 + W, top + HDR, c["line"])
        _, xs = toolbar_buttons(p, x0 + 12, top + 8, dis, badges, top + 4)
        right_group(p, x0 + W - 12, top + 8, xs, keep_on, menu_open, search_open, badges, top + 4)
        return top + HDR + 1, xs
    # option B: the title bar is the toolbar, as today's Mac
    rx = 10 if system == "mac" else 8
    p.r(x0, y0, W, H, c["bg"], c["frame"], rx=rx)
    p.raw(f'<path d="M{x0} {y0 + BROW} v{-BROW + rx} a{rx} {rx} 0 0 1 {rx} -{rx} h{W - 2 * rx} a{rx} {rx} 0 0 1 '
          f'{rx} {rx} v{BROW - rx} Z" fill="{c["title"]}"/>')
    p.l(x0, y0 + BROW, x0 + W, y0 + BROW, c["line"])
    win_buttons(p, x0, y0, W, BROW, system)
    if system == "mac":
        name_x = x0 + 82
    elif system == "windows":
        p.raw(f'<image href="../../icon/icon.svg" x="{x0 + 12}" y="{y0 + 18}" width="16" height="16"/>')
        name_x = x0 + 36
    else:
        name_x = x0 + 14
    p.t(name_x, y0 + BROW / 2 + 5, "Herb's Download Manager", 14 if system != "windows" else 12.5,
        bold=system != "windows")
    if badges:
        p.badge(1, name_x + 200, y0 + 12)
    reserve = {"mac": 0, "linux": 3 * 30 + 10, "windows": 3 * 46}[system]
    right = x0 + W - 12 - reserve
    width = 9 * 38 + 5 * 12 + 3 * 38 + 14
    bx = right - width
    _, xs = toolbar_buttons(p, bx, y0 + 12, dis, badges, y0 + 8)
    right_group(p, right, y0 + 12, xs, keep_on, menu_open, search_open, badges, y0 + 8)
    return y0 + BROW + 1, xs


def main_window(c, variant="normal", system="mac", option="A", badges=True, tips=True):
    p = Pic(W + 40, H + 40, c)
    if not badges:
        p.nobadge = True
    x0, y0 = 20, 20
    empty = variant == "empty"
    body, xs = main_frame(p, x0, y0, system, option, variant, badges)
    foot_y = y0 + H - FOOT
    sidebar(p, x0, body, foot_y - body, empty=empty)
    p.badge(5, x0 + SIDE - 20, body + 10)
    lx, lw = x0 + SIDE + 1, W - SIDE - 1
    lt = body
    if variant == "search":
        # the find bar: a strip over the column titles that pushes the list down
        p.r(lx, lt, lw, 40, c["bar"])
        p.l(lx, lt + 40, lx + lw, lt + 40, c["line"])
        glyph(p, "search", lx + 20, lt + 20, c["dim"], 0.8)
        field(p, lx + 34, lt + 8, 320, "ubuntu", focus=True)
        p.t(lx + 368, lt + 24.5, "2 of 8 shown", 12, c["dim"])
        button(p, lx + lw - 12 - 64, lt + 7, "Done", w=64)
        p.badge(9, lx + 14, lt + 4)
        if tips:
            tip(p, lx + lw - 12, lt + 38, "Done: hide the search and show every download (Esc)", "end")
        lt += 41
    table_header(p, lx, lt, lw, COLS)
    p.badge(6, lx + 300, lt + 13)
    rows = [] if empty else ROWS
    if variant == "search":
        rows = [ROWS[0], ROWS[6]]
    sel = () if empty else ((0, 2) if variant == "context" else (0,))
    list_rows(p, lx, lt + 27, lw, rows, sel=sel)
    if rows:
        p.badge(7, lx + 220, lt + 27 + 26)
    text = "1 selected  ·  2 active  ·  10.7 MB/s  ·  Queue running, 1 waiting"
    note = None
    if empty:
        text = "0 selected  ·  0 active  ·  Queue stopped"
    if variant == "context":
        text = "2 selected  ·  2 active  ·  10.7 MB/s  ·  Queue running, 1 waiting"
    if variant == "search":
        note = "2 removed from the list"
    ux = footer(p, x0, foot_y, W, text, note)
    p.badge(8, x0 + 30, foot_y + 1)
    if note:
        p.badge(13, ux + 60, foot_y + 1)
        if tips:
            tip(p, ux - 40, foot_y - 30, "Undo: put the 2 downloads back in the list (⌘Z)")
    p.r(x0, y0, W, H, None, c["frame"], rx=10 if system == "mac" else 8)
    hdr_bottom = body

    if empty:
        cx, cy = lx + lw / 2, body + 200
        glyph(p, "down", cx, cy - 30, c["faint"], 2.2)
        p.t(cx, cy + 10, "No downloads yet", 17, c["dim"], "middle", bold=True)
        p.t(cx, cy + 34, "Click New Download, paste a link (⌘V) or drop links here; the browser extension", 12.5,
            c["dim"], "middle")
        p.t(cx, cy + 52, "hands over the browser's downloads", 12.5, c["dim"], "middle")
        p.badge(11, cx + 90, cy + 4)
        if tips:
            tip(p, xs["startq"], hdr_bottom - 2, "Start Queue: download waiting items one after another (⇧⌘R)")
    if variant == "normal" and tips:
        tip(p, xs["pin"] + 32, hdr_bottom - 2, "Keep on Top: keep Herb's DM above every other app's windows (⌃⌘T)",
            "end")
    if variant == "drop":
        p.r(x0 + 1, y0 + TB, W - 2, H - TB - 1, c["scrim"])
        p.r(x0 + W / 2 - 170, y0 + H / 2 - 46, 340, 92, c["menu"], c["acc"], rx=14, sw=2, dash=True)
        glyph(p, "down", x0 + W / 2, y0 + H / 2 - 18, c["acc"], 1.4)
        p.t(x0 + W / 2, y0 + H / 2 + 22, "Drop links here", 22, c["text"], "middle", bold=True)
        p.badge(10, x0 + W / 2 + 160, y0 + H / 2 - 46)
    if variant == "menu":
        quit_ = {"mac": [("Hide Herb's DM", "⌘H"), ("Quit Herb's DM", "⌘Q")],
                 "linux": [("Quit", "Ctrl+Q")],
                 "windows": [("Hide Herb's DM", "Ctrl+H"), ("Exit", "")]}[system]
        k = "⌘" if system == "mac" else "Ctrl+"
        items = [("File", "", ">"), ("Edit", "", ">"), ("Tasks", "", ">"), ("View", "", ">"), ("Window", "", ">"),
                 ("Help", "", ">"), "-", ("Settings…", k + ","), ("About Herb's Download Manager", ""), "-"] + quit_
        mx = xs["menu"] + 32 - 260
        hgt, ys, mw = menu(p, mx, hdr_bottom - 4, items, w=260, hl="Tasks")
        if system == "mac":
            tasks = [("Resume", "⌘R"), ("Pause", "⌘."), "-", ("Start Queue", "⇧⌘R", "d"), ("Stop Queue", ""), "-",
                     ("Stop All", "⌥⌘."), "-", ("Add Mirror…", "⌥⌘M"), ("Properties", "⌘I"), "-", ("Rename…", ""),
                     ("Move To…", ""), ("Note…", ""), "-", ("Delete", "", ">")]
            dele = [("Selected", "⌘⌫"), ("All Finished", ""), ("All Unfinished", ""), ("All Missing Files", "", "d"),
                    ("Entire List", "")]
        else:
            tasks = [("Resume", "Ctrl+R"), ("Pause", "Ctrl+."), "-", ("Start Queue", "Ctrl+Shift+R", "d"),
                     ("Stop Queue", ""), "-", ("Stop All", "Ctrl+Alt+."), "-", ("Add Mirror…", "Ctrl+Alt+M"),
                     ("Properties", "Ctrl+I"), "-", ("Rename…", "F2"), ("Move To…", ""), ("Note…", ""), "-",
                     ("Delete", "", ">")]
            dele = [("Selected", "Delete"), ("All Finished", ""), ("All Unfinished", ""),
                    ("All Missing Files", "", "d"), ("Entire List", "")]
        sx = mx - 256
        h2, ys2, _ = menu(p, sx, ys["Tasks"] - 5, tasks, w=260, hl="Delete")
        menu(p, sx - 196, ys2["Delete"] - 5, dele, w=200)
        p.badge(4, mx + 250, hdr_bottom)
    if variant == "context":
        folder = "Show in Finder" if system == "mac" else "Show in Folder"
        items = [("Open", ""), ("Open With", "", ">"), (folder, ""), ("Rename…", ""), ("Move To…", ""),
                 ("Note…", ""), "-", ("Resume", ""), ("Pause", ""), ("Restart…", ""), "-", ("Add Mirror…", ""),
                 ("Connections", "", ">"), "-", ("Copy Link", ""), ("Properties", ""), "-", ("Delete…", "")]
        # right-clicked with two downloads selected: what works on one download only is dimmed
        items = [(i[0], "", ("d" if i[0] in ("Open", "Open With", folder, "Rename…", "Move To…", "Note…",
                                             "Add Mirror…", "Connections") else "") + (">" if len(i) > 2 else ""))
                 if i != "-" else "-" for i in items]
        mx, my = lx + 140, lt + 27 + 20
        hgt, ys, mw = menu(p, mx, my, items, w=210, hl="Pause")
        p.badge(12, mx + 200, my)
        if tips:
            tip(p, mx + 214, ys["Pause"], "Pause: stop the selected downloads, keeping what's downloaded (⌘.)")
    return p



SIDE_ITEMS = [("All", "folder", 8, True), ("Compressed", "zip", 2, False), ("Documents", "doc", 2, False),
              ("Music", "music", 1, False), ("Pictures", "photo", 0, False), ("Video", "film", 1, False),
              ("Programs", "app", 2, False), ("Other", "doc", 0, False), ("Downloading", "down", 2, True),
              ("Paused", "pausesm", 2, True), ("Finished", "check", 3, True), ("Unfinished", "clock", 5, True)]


def sidebar(p, x, y, h, chosen="All", empty=False):
    c = p.c
    p.r(x, y, SIDE, h, c["side"])
    p.l(x + SIDE, y, x + SIDE, y + h, c["line"])
    yy = y + 10
    for label, g, n, top in SIDE_ITEMS:
        n = 0 if empty else n
        ix = x + 12 if top else x + 30
        if label == chosen:
            p.r(x + 6, yy, SIDE - 12, 24, c["sel"], rx=6)
        if top:
            glyph(p, "chevdown" if label == "All" else "chev", ix + 4, yy + 12, c["dim"], 0.7)
        glyph(p, g, ix + 20, yy + 12, c["dim"] if not top else c["text"], 0.85)
        p.t(ix + 34, yy + 16.5, label, 13 if top else 12.5, c["text"] if top or n else c["dim"])
        p.t(x + SIDE - 14, yy + 16.5, str(n), 11.5, c["dim"], "end")
        yy += 26
    return yy


def table_header(p, x, y, w, cols, sort="Date Added", badge_cols=True):
    c = p.c
    p.r(x, y, w, 26, c["bg"])
    p.l(x, y + 26, x + w, y + 26, c["line"])
    cx = x
    for name, cw in cols:
        p.t(cx + 10, y + 17, name, 12, c["dim"])
        if name == sort:
            glyph(p, "chevdown", cx + 16 + tw(name, 12), y + 13, c["dim"], 0.6)
        cx += cw
        p.l(cx, y + 6, cx, y + 20, c["line"])


def list_rows(p, x, y, w, rows, sel=(0,), hover=None, row_h=34, kind_badges=True):
    c = p.c
    yy = y
    for i, r in enumerate(rows):
        name, note, status, size, speed, left, conns, mirrors, added, state, frac, segs = r
        if i in sel:
            p.r(x + 4, yy + 1, w - 8, row_h - 2, c["sel"], rx=5)
        elif i % 2:
            p.r(x, yy, w, row_h, c["stripe"])
        cx = x
        vals = [name, note, status, size, speed, left, conns, mirrors, added]
        for (cn, cw), v in zip(COLS, vals):
            col = c["text"]
            if cn == "Status" and state == "fail":
                col = c["red"]
            elif cn not in ("Name",):
                col = c["text"] if cn in ("Status", "Size") else c["dim"]
            if cn == "Name":
                glyph(p, KIND_GLYPH.get(name.rsplit(".", 1)[-1], "doc"), cx + 16, yy + row_h / 2 - (4 if state != "done" else 0),
                      c["dim"], 0.85)
                txt = v if tw(v, 13) < cw - 40 else v[: int((cw - 50) / 7)] + "…"
                p.t(cx + 30, yy + (16 if state != "done" else 21.5), txt, 13)
                if state != "done":
                    segbar(p, cx + 30, yy + 23, cw - 44, 3.5, frac,
                           {"run": "run", "pause": "pause", "wait": "pause", "fail": "fail"}[state], segs)
            else:
                txt = v if tw(v, 12.5) < cw - 14 else v[: int((cw - 22) / 6.6)] + "…"
                p.t(cx + 10, yy + 21.5, txt, 12.5, col)
            cx += cw
        yy += row_h
    return yy


def footer(p, x, y, w, text, note=None):
    c = p.c
    p.r(x, y, w, FOOT, c["bar"])
    p.l(x, y, x + w, y, c["line"])
    p.t(x + 12, y + 17, text, 12, c["dim"])
    if note:
        nx = x + 12 + tw(text, 12) + 16
        p.t(nx, y + 17, "·  " + note, 12, c["text"])
        ux = nx + tw("·  " + note, 12) + 10
        p.r(ux, y + 4, 52, 18, c["btn"], rx=5)
        p.t(ux + 26, y + 17, "Undo", 12, c["acc"], "middle")
        return ux


# ---------------------------------------------------------------- other windows

def dialog_window(c, w, h, title):
    p = Pic(w + 40, h + 40, c)
    top = window(p, 20, 20, w, h, title)
    return p, 20, top


def new_download(c):
    w, h = 600, 420
    p, x, top = dialog_window(c, w, h, "New Download")
    lx, fx, fw = x + 120, x + 130, w - 150
    y = top + 22
    rows = [("Link:", 24), ("Mirrors:", 64), ("Name:", 24), ("Save to:", 24), ("Connections:", 24), ("Size:", 24),
            ("Stream:", 24)]
    ys = {}
    for label, hh in rows:
        p.t(lx, y + 16, label, 13, anchor="end")
        ys[label] = y
        y += hh + 12
    field(p, fx, ys["Link:"], fw, "https://releases.example.com/ubuntu-24.04-desktop-amd64.iso", focus=True)
    p.r(fx, ys["Mirrors:"], fw, 64, c["field"], c["frame"], rx=5)
    p.t(fx + 7, ys["Mirrors:"] + 17, "https://mirror.example.net/ubuntu/24.04/ubuntu-24.04-desktop-amd64.iso", 12)
    p.t(fx + 7, ys["Mirrors:"] + 34, "one address per line (optional)", 12, c["faint"])
    field(p, fx, ys["Name:"], fw, "ubuntu-24.04-desktop-amd64.iso")
    p.t(fx, ys["Save to:"] + 16, "~/Downloads", 13)
    button(p, x + w - 20 - 84, ys["Save to:"] - 1, "Choose…", w=84)
    popup(p, fx, ys["Connections:"], 70, "32")
    p.t(fx, ys["Size:"] + 16, "5.9 GB, resumable · 120 MB downloaded already", 13, c["dim"])
    checkbox(p, fx, ys["Stream:"] + 5, False, "Only the sound", disabled=True)
    by = top + h - TB - 46
    bx = x + w - 20
    bx -= button(p, bx - 100, by, "Download", w=100, default=True) + 8
    bx -= button(p, bx - 70, by, "Add", w=70) + 8
    button(p, bx - 80, by, "Cancel", w=80)
    p.badge(14, x + 90, top - 14)
    p.badge(29, fx + fw - 4, ys["Size:"] + 4)
    p.badge(21, bx - 80, by)
    tip(p, x + w - 20, by - 28, "Download: start it now (Return)", "end")
    return p


def add_links(c):
    w, h = 880, 387
    p, x, top = dialog_window(c, w, h, "Add 6 Links")
    y = top + 14
    field(p, x + 16, y, 240, placeholder="Filter")
    button(p, x + 266, y - 1, "Check All", w=90)
    button(p, x + 364, y - 1, "Uncheck All", w=100)
    p.badge(15, x + 16, y)
    y += 36
    cols = [("", 30), ("Name", 230), ("Size", 170), ("Folder", 130), ("Link", w - 32 - 560)]
    tx, tw_ = x + 16, w - 32
    p.r(tx, y, tw_, 187, c["bg"], c["frame"], rx=4)
    table_header(p, tx, y, tw_, cols, sort="Name")
    links = [(True, "part 1.rar", "1.9 GB", "~/Downloads", "https://a.example/part%201.rar", ""),
             (True, "part 2.rar", "1.9 GB", "~/Downloads", "https://a.example/part%202.rar", ""),
             (True, "part 2.rar", "1.9 GB", "~/Downloads", "https://b.example/files/part%202.rar", "mirror"),
             (True, "Rain.mp4", "stream, 1080p", "~/Downloads", "https://video.example/rain/master.m3u8", ""),
             (False, "old.zip", "", "~/Downloads", "https://c.example/old.zip", "Offline (404 Not Found)"),
             (True, "notes.pdf", "Checking…", "~/Downloads", "https://d.example/notes.pdf", "")]
    yy = y + 27
    for i, (on, name, size, folder, link, why) in enumerate(links):
        if i % 2:
            p.r(tx + 1, yy, tw_ - 2, 26, c["stripe"])
        checkbox(p, tx + 9, yy + 6, on)
        p.t(tx + 40, yy + 17.5, name, 12.5, c["text"] if on else c["dim"])
        p.t(tx + 270, yy + 17.5, why if why.startswith("Offline") else size, 12.5,
            c["red"] if why.startswith("Offline") else c["dim"])
        p.t(tx + 440, yy + 17.5, folder, 12.5, c["dim"])
        p.t(tx + 570, yy + 17.5, link, 12, c["dim"])
        yy += 26
    y += 201
    checkbox(p, x + 16, y, False, "Treat as mirrors of one file")
    checkbox(p, x + 260, y, False, "Only the sound of streamed videos")
    y += 28
    p.t(x + 16, y + 16, "Save to:", 13)
    p.t(x + 80, y + 16, "~/Downloads", 13)
    button(p, x + 180, y - 1, "Choose…", w=84)
    by = y + 38
    p.t(x + 16, by + 17, "5 of 6 links checked: 3 downloads, 1 with a mirror; 1 offline", 12.5, c["dim"])
    bx = x + w - 20
    bx -= button(p, bx - 100, by, "Download", w=100, default=True) + 8
    bx -= button(p, bx - 70, by, "Add", w=70) + 8
    button(p, bx - 80, by, "Cancel", w=80)
    p.badge(21, bx - 80, by)
    tip(p, x + 560, top + 14 + 36 + 27 + 4 * 26 + 24, "Offline (404 Not Found): tick it to add it all the same", "start")
    return p


def batch(c):
    w, h = 600, 226
    p, x, top = dialog_window(c, w, h, "Batch Download")
    y = top + 18
    p.t(x + 20, y + 4, "Put a range where the number or letters change: ^(###1-100) pads to 3 digits,", 12, c["dim"])
    p.t(x + 20, y + 20, "^(0-ffH) counts in hexadecimal, ^(a-z) or ^(AA-BZ) in letters. Separate ranges with commas.",
        12, c["dim"])
    y += 36
    field(p, x + 20, y, w - 40, "https://example.com/img^(###1-100).jpg", focus=True, mono=True)
    y += 36
    p.t(x + 20, y + 4, "https://example.com/img001.jpg", 12, c["dim"], mono=True)
    p.t(x + 20, y + 20, "…", 12, c["dim"], mono=True)
    p.t(x + 20, y + 36, "https://example.com/img100.jpg", 12, c["dim"], mono=True)
    p.t(x + 20, y + 56, "100 links", 12.5, c["text"])
    by = y + 66
    bx = x + w - 20
    bx -= button(p, bx - 104, by, "Continue…", w=104, default=True) + 8
    button(p, bx - 80, by, "Cancel", w=80)
    p.badge(16, x + 90, top - 14)
    p.badge(21, bx - 80, by)
    return p


def download_window(c, tab):
    w, h = 720, 470
    p, x, top = dialog_window(c, w, h, "ubuntu-24.04-desktop-amd64.iso")
    y = top + 16
    segbar(p, x + 16, y, w - 32, 18, .47, "run", [(0, .2, "done"), (.25, .38), (.5, .62), (.75, .84)])
    for f in (.25, .5, .75):
        p.l(x + 16 + f * (w - 32), y, x + 16 + f * (w - 32), y + 18, c["bg"], 1)
    p.badge(17, x + 16, y)
    y += 30
    p.t(x + 16, y + 20, "47%", 22, bold=True)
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
    bh = top + h - TB - 16 - y
    p.r(x + 16, y, w - 32, bh, c["sheet"], c["line"], rx=6)
    ix, iy, iw = x + 28, y + 12, w - 56
    if tab == "Info":
        for k, v in [("Link", "https://releases.example.com/ubuntu-24.04-desktop-amd64.iso"), ("Folder", "~/Downloads"),
                     ("Size", "5.9 GB (6,114,656,256 bytes)"), ("Resumable", "Yes"), ("Date Added", "Today 09:12"),
                     ("Date Finished", "Not yet"), ("Checksum", "SHA-256 set: checked once every byte is in")]:
            p.t(ix + 110, iy + 16, k + ":", 13, c["dim"], "end")
            p.t(ix + 120, iy + 16, v, 13, c["faint"] if v == "Not yet" else None)
            iy += 26
    elif tab in ("Connections", "Mirrors"):
        if tab == "Connections":
            cols = [("Source", 150), ("Range", 170), ("Downloaded", 100), ("Speed", 90), ("State", iw - 510)]
            data = [("releases.example.com", "1.2 GB – 1.5 GB", "310 MB", "2.6 MB/s", "Downloading"),
                    ("releases.example.com", "2.2 GB – 2.9 GB", "520 MB", "2.4 MB/s", "Downloading"),
                    ("mirror.example.net", "3.6 GB – 3.7 GB", "460 MB", "2.2 MB/s", "Downloading"),
                    ("releases.example.com", "4.9 GB – 5.0 GB", "350 MB", "1.9 MB/s", "Downloading")]
        else:
            cols = [("", 28), ("Address", 250), ("State", 110), ("Connections", 86), ("Speed", 80), ("Served", iw - 554)]
            data = [("☑", "https://releases.example.com/ubuntu…", "Working", "3", "6.9 MB/s", "1.9 GB"),
                    ("☑", "https://mirror.example.net/ubuntu/…", "Working", "1", "2.2 MB/s", "0.9 GB"),
                    ("☐", "https://old.example.org/iso/ubuntu…", "Different file", "0", "", "0 B")]
        p.r(ix, iy, iw, bh - 60, c["bg"], c["frame"], rx=4)
        table_header(p, ix, iy, iw, cols, sort=None)
        yy = iy + 27
        for i, row in enumerate(data):
            if i == 0:
                p.r(ix + 3, yy + 1, iw - 6, 24, c["sel"], rx=4)
            cx = ix
            for (cn, cw), v in zip(cols, row):
                if v in ("☑", "☐"):
                    checkbox(p, cx + 8, yy + 6, v == "☑")
                else:
                    p.t(cx + 10, yy + 17.5, v, 12.5, c["red"] if v == "Different file" else c["text"])
                cx += cw
            yy += 26
        by = y + bh - 38
        if tab == "Connections":
            p.r(ix, by, 30, 24, c["btn"], rx=5)
            glyph(p, "plus", ix + 15, by + 12, c["text"], 0.9)
            p.r(ix + 34, by, 30, 24, c["btn"], rx=5)
            glyph(p, "minus", ix + 49, by + 12, c["text"], 0.9)
            p.t(ix + 76, by + 16, "4 of 32 connections in use", 12.5, c["dim"])
            tip(p, ix, by - 26, "Add a connection now")
        else:
            bx = ix
            mx_ = 0
            for lab in ("Add Mirror…", "Copy Link", "Make Main Link", "Remove"):
                if lab == "Make Main Link":
                    mx_ = bx
                bx += button(p, bx, by - 1, lab, disabled=lab in ("Make Main Link", "Remove")) + 8
            p.badge(18, ix + 6, by - 2)
            tip(p, mx_, by - 74, "Make Main Link: the selected mirror becomes the download's link, and the link "
                "becomes a mirror. What was downloaded is kept. Dimmed: the selected source is already the main link",
                width=340)
    elif tab == "Options":
        p.t(ix + 110, iy + 16, "Connections:", 13, anchor="end")
        popup(p, ix + 120, iy, 70, "32")
        iy += 36
        p.t(ix + 110, iy + 16, "Speed limit:", 13, anchor="end")
        checkbox(p, ix + 120, iy + 5, True, "Limit to")
        field(p, ix + 200, iy, 70, "10")
        popup(p, ix + 276, iy, 80, "MB/s")
        iy += 36
        p.t(ix + 110, iy + 16, "Checksum:", 13, anchor="end")
        popup(p, ix + 120, iy, 100, "SHA-256")
        field(p, ix + 228, iy, 360, "c3f2a1…e09b", mono=True)
        iy += 30
        p.t(ix + 120, iy + 12, "Checked once every byte is in, before the file gets its name", 12, c["dim"])
    return p


def settings(c):
    w, h = 640, 880
    p, x, top = dialog_window(c, w, h, "Settings")
    lx, fx = x + 230, x + 240
    y = top + 16

    def head(s):
        nonlocal y
        p.t(x + 24, y + 14, s.upper(), 11, c["dim"], bold=True)
        y += 22

    def row(label, draw, hgt=24):
        nonlocal y
        if label:
            p.t(lx, y + 16, label, 13, anchor="end")
        draw(y)
        y += hgt + 10

    head("Downloads")
    row("Save downloads to:", lambda yy: (p.t(fx, yy + 16, "~/Downloads", 13),
                                          button(p, fx + 120, yy - 1, "Choose…", w=84),
                                          button(p, fx + 212, yy - 1, "Use Downloads", w=120)))
    row("When a file exists:", lambda yy: popup(p, fx, yy, 200, "Ask"))
    row("", lambda yy: checkbox(p, fx, yy + 5, True, "Show a notification when a download finishes"), 18)
    row("", lambda yy: checkbox(p, fx, yy + 5, False, "Keep the server's date for finished files"), 18)
    row("", lambda yy: checkbox(p, fx, yy + 5, True, "Look for checksum files next to the link"), 18)
    row("", lambda yy: checkbox(p, fx, yy + 5, False, "Watch the clipboard for links"), 18)
    head("Connections")
    row("Connections per download:", lambda yy: popup(p, fx, yy, 70, "32"))
    row("Connections per server:", lambda yy: popup(p, fx, yy, 70, "32"))
    row("Downloads at once:", lambda yy: popup(p, fx, yy, 70, "3"))
    row("Speed limit:", lambda yy: (checkbox(p, fx, yy + 5, False, "Limit to"), field(p, fx + 80, yy, 70, "",
                                                                                         placeholder="500"),
                                    popup(p, fx + 156, yy, 80, "KB/s")))
    row("Retries per source:", lambda yy: popup(p, fx, yy, 70, "5"))
    row("Server limits:", lambda yy: (p.t(fx, yy + 16, "2 servers limit connections", 13, c["dim"]),
                                      button(p, fx + 200, yy - 1, "Forget", w=70)))
    head("Scheduler")
    row("", lambda yy: (checkbox(p, fx, yy + 5, False, "Start the queue at"), field(p, fx + 150, yy, 64, "01:00")))
    row("", lambda yy: (checkbox(p, fx, yy + 5, False, "Stop the queue at"), field(p, fx + 150, yy, 64, "07:00")))

    def days(yy):
        dx = fx
        for d in ("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"):
            checkbox(p, dx, yy + 5, True, d, size=12)
            dx += 52
    row("On:", days)
    row("When the queue is done:", lambda yy: popup(p, fx, yy, 160, "Do nothing"))
    head("Streamed video")
    row("Video stream quality:", lambda yy: popup(p, fx, yy, 120, "Highest"))
    row("Sound language:", lambda yy: popup(p, fx, yy, 160, "The stream's own"))
    row("Subtitles:", lambda yy: popup(p, fx, yy, 120, "None"))
    head("Sign-ins and browser")
    row("Sign-ins:", lambda yy: (p.t(fx, yy + 16, "3 saved, encrypted", 13, c["dim"]),
                                 button(p, fx + 200, yy - 1, "Manage…", w=90)))
    row("Browser extension:", lambda yy: button(p, fx, yy - 1, "Show Extension Folder", w=170))
    p.t(fx, y + 2, "Chrome, Edge, Brave and Vivaldi load it unpacked;", 11.5, c["dim"])
    p.t(fx, y + 18, "Firefox as a temporary add-on.", 11.5, c["dim"])
    p.badge(19, x + 90, top - 14)
    tip(p, x + w - 12, top + 16 + 22 + 34 + 34 + 28 + 28 + 28 + 26, "Watch the clipboard: links copied in other apps open Add Links (what was copied before this was on is left alone)", "end")
    return p


def sign_ins(c):
    w, h = 680, 340
    p, x, top = dialog_window(c, w, h, "Sign-ins")
    y = top + 14
    bx = x + 16
    for lab in ("Add…", "Edit…", "Delete"):
        bx += button(p, bx, y, lab, disabled=lab != "Add…" and False) + 8
    rx = x + w - 16
    rx -= button(p, rx - 220, y, "Change Administrator Password…", w=220) + 8
    button(p, rx - 64, y, "Lock", w=64)
    y += 38
    cols = [("Site", 170), ("User name", 140), ("Password", 90), ("Cookies and referer", 150), ("Stored", w - 32 - 550)]
    p.r(x + 16, y, w - 32, 200, c["bg"], c["frame"], rx=4)
    table_header(p, x + 16, y, w - 32, cols, sort="Site")
    yy = y + 27
    for i, r in enumerate([("example.com", "herb", "••••••", "cookies, referer", "Encrypted"),
                           ("files.example.org", "h.c", "••••••", "", "Encrypted"),
                           ("video.example.net", "", "", "cookies", "Encrypted")]):
        if i == 0:
            p.r(x + 19, yy + 1, w - 38, 24, c["sel"], rx=4)
        cx = x + 16
        for (cn, cw), v in zip(cols, r):
            p.t(cx + 10, yy + 17.5, v, 12.5)
            cx += cw
        yy += 26
    p.t(x + 16, y + 222, "Unlocked until the app quits. Passwords and cookies are encrypted with the Administrator", 12,
        c["dim"])
    p.t(x + 16, y + 238, "Password; sites and user names stay readable.", 12, c["dim"])
    p.badge(20, x + 90, top - 14)
    return p


def about(c):
    w, h = 440, 300
    p, x, top = dialog_window(c, w, h, "About Herb's Download Manager")
    cx = x + w / 2
    p.raw(f'<image href="../../icon/icon.svg" x="{cx - 40}" y="{top + 16}" width="80" height="80"/>')
    p.t(cx, top + 118, "Herb's Download Manager", 15, anchor="middle", bold=True)
    p.t(cx, top + 138, "Version 0.1.N (core 0.1.N)", 12, c["dim"], "middle")
    p.t(cx, top + 164, "A download manager · Many connections ·", 12, anchor="middle")
    p.t(cx, top + 180, "Mirrors · Streams", 12, anchor="middle")
    p.t(cx, top + 204, "By dunkelherzmann", 12, c["dim"], "middle")
    p.t(cx, top + 224, "github.com/dunkelherzmann/herbs-download-manager", 11.5, c["acc"], "middle")
    button(p, cx - 35, top + h - TB - 40, "OK", w=70, default=True)
    p.badge(23, x + 90, top - 14)
    return p


def crash_report(c):
    """Shown once at the next start after a crash, over the main window, near its top (design.md 13)."""
    p = main_window(c, "normal")
    p.late = []
    x0, y0 = 20, 20
    p.r(x0 + 1, y0 + TB, W - 2, H - TB - 1, c["scrim"])
    dw, dh = 560, 360
    dx, dy = x0 + (W - dw) / 2, y0 + TB + 40
    p.r(dx + 2, dy + 4, dw, dh, "#00000033", rx=12)
    p.r(dx, dy, dw, dh, c["sheet"], c["frame"], rx=12)
    p.raw(f'<image href="../../icon/icon.svg" x="{dx + dw / 2 - 28}" y="{dy + 16}" width="56" height="56"/>')
    p.t(dx + dw / 2, dy + 92, "Herb's DM closed by mistake last time", 15, anchor="middle", bold=True)
    p.t(dx + dw / 2, dy + 114, "What happened is saved in crashes/2026-12-03 09-41-07.txt in the app's data folder.",
        12, c["dim"], "middle")
    p.t(dx + dw / 2, dy + 130, "It stays on this computer and is sent nowhere. Your downloads were kept.", 12, c["dim"],
        "middle")
    bx, by, bw, bh = dx + 20, dy + 144, dw - 40, 150
    p.r(bx, by, bw, bh, c["mono"], c["frame"], rx=5)
    lines = ["Herb's Download Manager 0.1.N (core 0.1.N), macOS 27.2, arm64",
             "2026-12-03 09:41:07 +01:00",
             "panicked at core/src/segments.rs:412:9:",
             "range 0..4096 out of bounds for length 2048",
             "   0: hd_core::segments::Pool::take",
             "   1: hd_core::download::Download::next_range",
             "   2: tokio::runtime::task::harness::poll …"]
    for i, ln in enumerate(lines):
        p.t(bx + 10, by + 20 + i * 18, ln, 11.5, c["text"] if i > 1 else c["dim"], mono=True)
    yb = dy + dh - 44
    button(p, dx + 20, yb, "Show in Finder", w=124)
    button(p, dx + 152, yb, "Copy Report", w=110)
    button(p, dx + dw - 20 - 70, yb, "OK", w=70, default=True)
    p.badge(24, dx + dw - 10, dy + 6)
    tip(p, dx + 152, yb + 32, "Copy Report: put the whole report on the clipboard, to paste for an agent")
    return p


def dialogs(c):
    """The alerts and sheets, each as it shows over its window near the top: icon, bold question, the explanation,
    Cancel first (left) and the default (filled)."""
    p = Pic(1240, 960, c)
    cards = []

    def card(x, y, w, title, lines, buttons, extra=None, n=21):
        h = 134 + 18 * len(lines) + (extra[1] if extra else 0)
        p.r(x + 2, y + 4, w, h, "#00000022", rx=12)
        p.r(x, y, w, h, c["sheet"], c["frame"], rx=12)
        p.raw(f'<image href="../../icon/icon.svg" x="{x + w / 2 - 22}" y="{y + 12}" width="44" height="44"/>')
        p.t(x + w / 2, y + 76, title, 13.5, anchor="middle", bold=True)
        yy = y + 96
        for ln in lines:
            p.t(x + w / 2, yy, ln, 12, c["dim"], "middle")
            yy += 18
        if extra:
            extra[0](x, yy - 6)
            yy += extra[1]
        # buttons side by side, Cancel first, the default filled at the right
        total = sum(b[1] for b in buttons) + 8 * (len(buttons) - 1)
        bx = x + (w - total) / 2
        for lab, bw, kind in buttons:
            button(p, bx, yy + 2, lab, w=bw, default=kind == "default", danger=kind == "danger")
            bx += bw + 8
        p.badge(n, x + w - 10, y + 6)
        return h

    col1, col2, col3 = 20, 430, 840
    W3 = 380
    y = 20
    y += card(col1, y, W3, "Delete 2 downloads?", ["Remove them from the list only, or also move their",
              "files to the Trash? Files in the Trash can be put back."],
              [("Cancel", 76, ""), ("Remove from List", 136, "default"), ("Move to Trash Too", 140, "danger")]) + 16
    y += card(col1, y, W3, "A different “report.pdf” is already in Downloads.",
              ["Skip the new link, replace the existing file (it goes", "to the Trash), or keep both, the new one as",
               "“report 2.pdf”. The one there is 1.0 MB; the new one 2.4 MB."],
              [("Skip", 64, ""), ("Replace", 84, "danger"), ("Keep Both", 96, "default")],
              extra=(lambda x, yy: checkbox(p, x + W3 / 2 - 80, yy, False, "Do the same for the rest"), 24)) + 16
    y += card(col1, y, W3, "This download can't be resumed and will start over.",
              ["Pause anyway?"], [("Cancel", 76, "default"), ("Pause", 76, "")]) + 16
    y = 20
    y += card(col2, y, W3, "Restart “photos-2026.zip”?", ["What was downloaded is discarded and the download",
              "starts again from the beginning."], [("Cancel", 76, "default"), ("Restart", 80, "danger")]) + 16
    y += card(col2, y, W3, "Downloads are running. Pause them and quit?",
              ["They continue the next time you open Herb's DM."],
              [("Cancel", 76, "default"), ("Pause and Quit", 120, "")]) + 16
    y += card(col2, y, W3, "The queue is done", ["Your Mac will shut down in 60 seconds."],
              [("Cancel", 76, "default"), ("Shut Down Now", 124, "")], n=22) + 16

    def signin(x, yy):
        field(p, x + 40, yy, W3 - 80, placeholder="User name")
        field(p, x + 40, yy + 30, W3 - 80, placeholder="Password")
        checkbox(p, x + 40, yy + 64, True, "Remember for example.com")
    y += card(col2, y, W3, "files.example.com asks for a user name and password", ["Sign in to download the file."],
              [("Cancel", 76, ""), ("Sign In", 80, "default")], extra=(signin, 92), n=20) + 16
    y = 20

    def note(x, yy):
        field(p, x + 30, yy, W3 - 60, "Anna's trip", focus=True)
    y += card(col3, y, W3, "Note on “photos-2026.zip”", ["Shown in the Note column and found by the search.",
              "Leave it blank to remove it."], [("Cancel", 76, ""), ("Save", 70, "default")],
              extra=(note, 34)) + 16

    def rename(x, yy):
        field(p, x + 30, yy, W3 - 60, "", focus=True)
        p.r(x + 36, yy + 4, tw("report", 12.5) + 2, 16, c["sel"], rx=2)
        p.t(x + 37, yy + 16.5, "report", 12.5)
        p.t(x + 37 + tw("report", 12.5), yy + 16.5, ".pdf", 12.5)
    y += card(col3, y, W3, "Rename “report.pdf”", ["The file keeps its folder and stays in the list."],
              [("Cancel", 76, ""), ("Rename", 80, "default")], extra=(rename, 34)) + 16

    def mirror(x, yy):
        p.r(x + 30, yy, W3 - 60, 52, c["field"], c["frame"], rx=5)
        p.t(x + 37, yy + 17, "https://mirror.example.net/photos-2026.zip", 12)
    y += card(col3, y, W3, "Add Mirror", ["Other servers with the same file, one address per line.",
              "A running download starts using them at once."], [("Cancel", 76, ""), ("Add", 64, "default")],
              extra=(mirror, 62)) + 16
    y += card(col3, y, W3, "Create an Administrator Password",
              ["It encrypts saved passwords and cookies. At least 8", "characters; it can't be recovered."],
              [("Not Now", 84, ""), ("Store as Plain Text", 150, ""), ("Create…", 84, "default")], n=20) + 16
    return p


def title_bars(c):
    """Option A on each system: the system's own title bar (its real window buttons) over the same header row."""
    w = 900
    p = Pic(w + 40, 3 * 120 + 40, c)
    y = 20
    for system, label in (("mac", "macOS"), ("linux", "Linux (GNOME): round tiles at the right, as GNOME's layout sets"),
                          ("windows", "Windows 11: minimize, maximize (a square), close")):
        p.t(20, y + 12, label, 12.5, c["dim"], bold=True)
        y += 20
        tb = TBH[system]
        p.r(20, y, w, tb + HDR, c["bg"], c["frame"], rx=8)
        window(p, 20, y, w, tb + HDR, "Herb's Download Manager", system=system)
        p.r(20, y + tb, w, HDR, c["bar"])
        _, xs = toolbar_buttons(p, 32, y + tb + 8, {"startq"}, False, 0)
        right_group(p, 20 + w - 12, y + tb + 8, xs, False, False, False, False, 0)
        p.badge(1, 20 + w / 2 + 110 if system != "windows" else 220, y + 10)
        y += tb + HDR + 26
    return p


def titlebar_compare(c):
    """Option A (the native title bar, the toolbar in a row under it) beside option B (the toolbar inside the title
    bar, as today's Mac), each on macOS, Linux and Windows."""
    s = 0.46
    ww, wh = (W + 40) * s, (H + 40) * s
    pad, lab = 24, 120
    p = Pic(int(lab + 2 * ww + 3 * pad), int(70 + 3 * (wh + 16) + 130), c)
    cols = {"A": lab + pad, "B": lab + 2 * pad + ww}
    p.t(cols["A"] + ww / 2, 34, "A: the system's title bar, the toolbar in a row under it", 16, anchor="middle",
        bold=True)
    p.t(cols["B"] + ww / 2, 34, "B: the toolbar inside the title bar, as today's Mac", 16, anchor="middle", bold=True)
    y = 56
    for system, name in (("mac", "macOS"), ("linux", "Linux"), ("windows", "Windows")):
        p.t(lab - 6, y + wh / 2, name, 15, c["dim"], "end", bold=True)
        for opt in ("A", "B"):
            inner = main_window(c, "normal", system, opt, badges=False, tips=False)
            p.raw(f'<svg x="{cols[opt]:.1f}" y="{y:.1f}" width="{ww:.1f}" height="{wh:.1f}" '
                  f'viewBox="0 0 {W + 40} {H + 40}">{inner.inner()}</svg>')
        y += wh + 16
    costs = {"A": ["One extra row (about 40 points) above the list on every system.",
                   "Looks different from today's Mac, where the toolbar is in the title bar."],
             "B": ["Linux and Windows: the app draws the frame's top, the window buttons and moving the window",
                   "itself; Windows' snap menu over maximize is built by hand. The app's name is drawn by us.",
                   "Linux and Windows: ☰ ends beside the window buttons, which his ☰ rule forbids (rejected in PTZ",
                   "Control), and the toolbar sits in a different place on each system."]}
    for opt in ("A", "B"):
        for i, ln in enumerate(costs[opt]):
            p.t(cols[opt], y + 18 + 18 * i, ln, 12.5, c["text"] if i == 0 else c["text"])
    p.t(cols["A"], y + 106, "As in Herb's Contacts Optimizer (his choice, 2026-11-30).", 12, c["dim"])
    p.t(cols["B"], y + 106, "As in Herb's Terminal (egui, shipped: titlebar.rs).", 12, c["dim"])
    return p


def system_words(c):
    """What differs per system in words and keys: the ☰ menu's end, the Tasks keys, the context menu, the Delete
    alert."""
    p = Pic(1290, 700, c)
    xs = {"mac": 20, "linux": 440, "windows": 860}
    names = {"mac": "macOS", "linux": "Linux", "windows": "Windows"}
    for system, x in xs.items():
        p.t(x, 30, names[system], 15, bold=True)
        k = "⌘" if system == "mac" else "Ctrl+"
        end = {"mac": [("Hide Herb's DM", "⌘H"), ("Quit Herb's DM", "⌘Q")], "linux": [("Quit", "Ctrl+Q")],
               "windows": [("Hide Herb's DM", "Ctrl+H"), ("Exit", "")]}[system]
        menu(p, x, 44, [("File", "", ">"), ("…", "", ""), "-", ("Settings…", k + ","),
                        ("About Herb's Download Manager", ""), "-"] + end, w=250)
        folder = "Show in Finder" if system == "mac" else "Show in Folder"
        ow = {"mac": [("Preview (default)", ""), ("Safari", "")], "linux": [("Choose an App…", "")], "windows": [("Photos (default)", ""), ("Paint", ""), "-",
                                                                          ("Choose Another App…", "")]}[system]
        hgt, ys, _ = menu(p, x, 230, [("Open", ""), ("Open With", "", ">"), (folder, ""),
                                      ("Rename…", "" if system == "mac" else "F2"), ("Move To…", ""), ("…", "")],
                          w=200, hl="Open With")
        if ow:
            menu(p, x + 196, ys["Open With"] - 5, ow, w=200)
        trash = "Trash" if system != "windows" else "Recycle Bin"
        yy = 420
        cw = 400
        p.r(x, yy, cw, 150, c["sheet"], c["frame"], rx=12)
        p.raw(f'<image href="../../icon/icon.svg" x="{x + cw / 2 - 18}" y="{yy + 10}" width="36" height="36"/>')
        p.t(x + cw / 2, yy + 66, "Delete 2 downloads?", 13.5, anchor="middle", bold=True)
        p.t(x + cw / 2, yy + 86, "Remove them from the list only, or also move their", 12, c["dim"], "middle")
        p.t(x + cw / 2, yy + 102, f"files to the {trash}? They can be put back from there.", 12, c["dim"], "middle")
        bx = x + 14
        bx += button(p, bx, yy + 114, "Cancel", w=66) + 8
        bx += button(p, bx, yy + 114, "Remove from List", w=124, default=True) + 8
        button(p, bx, yy + 114, f"Move to {trash} Too", w=cw - 28 - 66 - 124 - 16, danger=True)
        keys = {"mac": ["Delete ⌘⌫ · Help ⌘?", "Keep on Top ⌃⌘T · Redo ⇧⌘Z"],
                "linux": ["Delete · Help F1", "Keep on Top Ctrl+Super+T · Redo Ctrl+Shift+Z"],
                "windows": ["Delete · Help F1", "Keep on Top Ctrl+Alt+T · Redo Ctrl+Y"]}[system]
        for i, ln in enumerate(keys):
            p.t(x, 600 + 20 * i, ln, 12.5, c["dim"])
        p.t(x, 660, {"mac": "The queue is done: Your Mac will shut down in 60 seconds.",
                     "linux": "The queue is done: The computer will shut down in 60 seconds.",
                     "windows": "The queue is done: The PC will shut down in 60 seconds."}[system], 12, c["dim"])
    p.badge(4, 270, 44)
    p.badge(12, 220, 230)
    p.badge(21, 410, 420)
    return p


def backup(c):
    """A proposal (his rule: every app backs up and restores its data): ☰ File ▸ Back Up… and Restore…, and their
    dialogs."""
    p = Pic(1560, 420, c)
    p.t(20, 30, "Proposal: Back up and restore the app's data (☰ ▸ File)", 15, bold=True)
    hgt, ys, _ = menu(p, 20, 46, [("New Download…", "⌘N"), ("Import Links…", "⇧⌘O"), ("Add from Clipboard", "⇧⌘V"),
                                  ("Batch Download…", "⇧⌘N"), ("Export Links…", "⇧⌘E"), "-",
                                  ("Back Up Herb's DM…", ""), ("Restore from Backup…", ""), "-",
                                  ("Close Window", "⌘W")], w=270, hl="Back Up Herb's DM…")
    p.badge(30, 280, 46)
    tip(p, 290, ys["Back Up Herb's DM…"] + 2, "Back Up: save the download list, settings and sign-ins to one file you "
        "can restore on this or another computer")

    def card(x, y, w, title, lines, buttons, extra=None):
        h = 132 + 18 * len(lines) + (extra[1] if extra else 0)
        p.r(x + 2, y + 4, w, h, "#00000022", rx=12)
        p.r(x, y, w, h, c["sheet"], c["frame"], rx=12)
        p.raw(f'<image href="../../icon/icon.svg" x="{x + w / 2 - 22}" y="{y + 12}" width="44" height="44"/>')
        p.t(x + w / 2, y + 76, title, 13.5, anchor="middle", bold=True)
        yy = y + 96
        for ln in lines:
            p.t(x + w / 2, yy, ln, 12, c["dim"], "middle")
            yy += 18
        if extra:
            extra[0](x, yy - 6)
            yy += extra[1]
        total = sum(b[1] for b in buttons) + 8 * (len(buttons) - 1)
        bx = x + (w - total) / 2
        for lab, bw, kind in buttons:
            button(p, bx, yy + 2, lab, w=bw, default=kind == "default", danger=kind == "danger")
            bx += bw + 8
        p.badge(30, x + w - 10, y + 6)

    def what(x, yy):
        for i, (on, lab) in enumerate([(True, "The download list, with notes and mirrors"),
                                        (True, "Settings and the scheduler"),
                                        (True, "Sign-ins (kept encrypted as they are)")]):
            checkbox(p, x + 60, yy + 22 * i, on, lab, size=12.5)
    card(640, 70, 420, "Back Up Herb's DM", ["The backup is one file, “Herb's DM backup 2026-12-03.hdmbackup”.",
         "Downloaded files aren't in it: they stay where they are."],
         [("Cancel", 76, ""), ("Back Up…", 96, "default")], extra=(what, 70))
    card(1080, 70, 460, "Restore from “Herb's DM backup 2026-12-01.hdmbackup”?",
         ["The list, settings and sign-ins are replaced by the backup's.", "What's here now is backed up first, beside it,",
          "so Restore can be taken back by restoring that one.", "Running downloads are paused first."],
         [("Cancel", 76, "default"), ("Restore", 84, "")])
    return p



def system_menus(c):
    """The menus that stay the system's own: the Mac menu bar's app menu, the Dock icon's menu, Linux's status-area
    and Windows' notification-area icon menus, and the finished notification."""
    p = Pic(1100, 340, c)
    p.r(0, 0, 1100, 24, c["title"])
    p.t(40, 16.5, "Herb's DM", 13, bold=True)
    menu(p, 30, 26, [("About Herb's Download Manager", ""), "-", ("Settings…", "⌘,"), "-", ("Hide Herb's DM", "⌘H"),
                     ("Hide Others", "⌥⌘H"), ("Show All", ""), "-", ("Quit Herb's DM", "⌘Q")], w=270)
    p.badge(25, 290, 30)
    p.t(340, 50, "Linux status area (tray icon)", 12, c["dim"], bold=True)
    menu(p, 340, 60, [("Show Herb's Download Manager", ""), "-", ("Quit Herb's DM", "")], w=250)
    p.t(620, 50, "Windows notification area", 12, c["dim"], bold=True)
    menu(p, 620, 60, [("Show Herb's Download Manager", ""), "-", ("Exit", "")], w=250)
    p.badge(26, 590, 60)
    # the finished notification
    nx, ny = 340, 190
    p.r(nx, ny, 420, 84, c["sheet"], c["frame"], rx=14)
    p.raw(f'<image href="../../icon/icon.svg" x="{nx + 12}" y="{ny + 14}" width="36" height="36"/>')
    p.t(nx + 60, ny + 28, "Download finished", 13, bold=True)
    p.t(nx + 60, ny + 47, "ubuntu-24.04-desktop-amd64.iso", 12.5)
    button(p, nx + 250, ny + 54, "Open", w=60, h=22, size=12)
    button(p, nx + 316, ny + 54, "Show in Finder", w=96, h=22, size=12)
    p.badge(27, nx + 410, ny + 6)
    return p


def main():
    os.makedirs(OUT, exist_ok=True)
    pics = {
        "main": lambda c: main_window(c, "normal"),
        "main-menu": lambda c: main_window(c, "menu"),
        "main-context": lambda c: main_window(c, "context"),
        "main-search": lambda c: main_window(c, "search"),
        "main-empty": lambda c: main_window(c, "empty"),
        "main-drop": lambda c: main_window(c, "drop"),
        "new-download": new_download,
        "add-links": add_links,
        "batch": batch,
        "download-info": lambda c: download_window(c, "Info"),
        "download-connections": lambda c: download_window(c, "Connections"),
        "download-mirrors": lambda c: download_window(c, "Mirrors"),
        "download-options": lambda c: download_window(c, "Options"),
        "settings": settings,
        "sign-ins": sign_ins,
        "dialogs": dialogs,
        "about": about,
        "crash-report": crash_report,
        "title-bars": title_bars,
        "titlebar-compare": titlebar_compare,
        "system-words": system_words,
        "backup": backup,
        "system-menus": system_menus,
    }
    for name, f in pics.items():
        for c, suffix in ((LIGHT, ""), (DARK, "-dark")):
            with open(os.path.join(OUT, f"{name}{suffix}.svg"), "w") as fh:
                fh.write(f(c).svg())


if __name__ == "__main__":
    main()
