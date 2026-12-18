#!/usr/bin/env python3
"""Rough phone mockups for Herb's Download Manager on Android, redrawn from phone apps (2026-12-06).

My rule of 2026-12-06 ("Phone design comes from phone apps"): each screen takes what the best-rated phone apps
in its niche do most efficiently (README.md has the survey), not the desktop's or Edge's grammar. Started from
design/android/mockups.py as PR #177 left it (its Tabs in one mode), with the chrome changed:
  - two home screens with the five-slot bottom row: Downloads (Search · Browse · + New download · Tabs · ☰) and a
    web page (‹ · › · Downloads · Tabs · ☰);
  - every other full screen is pushed over them with ← and its title at the top (Android's own top app bar), its
    commands at the bottom, and no button row; only web pages are tabs.
Neutral greys, placeholder glyphs; the only colours are the progress states the spec names (green done, accent
working, grey waiting), red for failures and the app icon's own blue. Orange numbers point to the Elements table of
README.md in this folder. Every screen is drawn light and dark (NAME.svg and NAME-dark.svg).
Usage: python3 mockups.py OUTDIR
"""
import math
import os
import subprocess
import sys
from xml.sax.saxutils import escape

OUT = sys.argv[1] if len(sys.argv) > 1 else "."
HERE = os.path.dirname(os.path.abspath(__file__))
PW, PH = 360, 780          # phone screen in dp
SB, HDR, NAV = 28, 56, 20  # status bar, header row, gesture bar
INSET = 24                 # what a bottom sheet keeps free for the gesture bar
# Sizes (layout.md, Sizes): Edge's arrangement at Facebook's proportions (2026-12-03, "they're too big").
TITLE = 52                 # a tab's title row (tabs that aren't web pages)
EROW, EPILL = 48, 40       # the bottom button row; the address and search fields
STRIP, FOUND_H = 36, 36    # a tab's mode strip; Found on this page and other labelled buttons over the bars
TABS_N = 3                 # the pictures' open tabs: three web pages (only web pages are tabs now)
MODE = "home"              # the screen being drawn: "home" (Downloads), "web" (a page, Tabs) or "pushed"
FONT = "Roboto, 'Helvetica Neue', Arial, sans-serif"


# The rows of design/android/references.md -> this folder's Elements (README.md). None: not drawn any more.
OLD2NEW = {1: 1, 9: 1, 103: 1, 4: 2, 5: 3, 6: 3, 7: 3, 35: 3, 8: 4, 41: 4, 10: 5, 11: 5, 36: 5,
           2: 6, 66: 6, 105: 6, 47: 6, 48: 6, 68: 6, 69: 6, 72: 6, 13: 7, 14: 7, 15: 7, 16: 7, 17: 7, 18: 7, 19: 8,
           20: 9, 21: 9, 22: 9, 23: 9, 37: 9, 97: 10, 99: 10, 100: 10, 102: 10, 104: 11, 24: 12, 25: 12, 86: 12,
           40: 13, 33: 14, 34: 14, 53: 14, 76: 14, 27: 15, 28: 15, 39: 15, 29: 16, 30: 17, 31: 17, 46: 18,
           32: 19, 42: 20, 62: 20, 63: 20, 43: 21, 44: 22, 58: 22, 64: 22, 106: 22, 108: 22, 109: 22, 110: 22,
           45: 23, 54: 24, 55: 24, 56: 24, 57: 24, 59: 24, 60: 24, 61: 24, 96: 24, 98: 24, 107: 24, 111: 24,
           112: 24, 113: 24, 114: 24, 115: 24, 52: 25, 65: 25, 49: 26, 50: 26, 51: 26, 89: 28, 90: 28, 38: 29, 12: 30}
for _n in list(range(67, 86)) + [87, 88, 91, 92, 93, 94, 95]:
    OLD2NEW[_n] = 27


def new_row(n):
    if n == 101:   # the same button row: the home row on Downloads, the page's row on a web page
        return 4 if MODE == "home" else 20 if MODE == "web" else None
    return OLD2NEW.get(n)


def version():
    """A placeholder: a real build shows what scripts/version.sh gives at build time, and a picture can't keep up with
    each commit, so it never shows a number of its own."""
    return "0.2.N"


VERSION = version()

LIGHT = dict(name="light", bg="#ffffff", hdr="#ececec", surf="#f4f4f4", sheet="#f7f7f7", text="#1f1f1f",
             dim="#666666", faint="#9a9a9a", off="#b4b4b4", line="#d9d9d9", chip="#ffffff", chipsel="#d6dde8",
             btn="#e2e2e2", acc="#3a6fc4", ok="#3c9a4c", wait="#c9c9c9", red="#c0392b", scrim="#00000066",
             field="#ffffff", frame="#bdbdbd", badge="#e07b00", page="#f0f0f0", tip="#2f2f2f", tiptext="#f2f2f2",
             kbd="#dcdcdc", key="#ffffff", themebg="#dbe3f3", themefg="#22385f",
             inc="#3d3358", incfield="#2c2542", incpill="#57497f", inctext="#f1eefa", incdim="#c4bbdc", incoff="#7a7096")
DARK = dict(name="dark", bg="#1b1b1b", hdr="#2b2b2b", surf="#242424", sheet="#2a2a2a", text="#ececec",
            dim="#a6a6a6", faint="#7a7a7a", off="#5c5c5c", line="#3b3b3b", chip="#1b1b1b", chipsel="#3a4658",
            btn="#3a3a3a", acc="#6d9be3", ok="#57b366", wait="#555555", red="#e0705f", scrim="#00000099",
            field="#151515", frame="#555555", badge="#ff9a1f", page="#2f2f2f", tip="#e4e4e4", tiptext="#1f1f1f",
            kbd="#262626", key="#3a3a3a", themebg="#2c3446", themefg="#c3d2f1",
            inc="#352c4f", incfield="#211b33", incpill="#4a3e6c", inctext="#f1eefa", incdim="#b9b0d2", incoff="#6c628a")

NARROW = set("iljtfr.,()'|1I:! ")
WIDE = set("mwMW")

# The desktop icon's colours (icon/icon.svg), for the Android app icon drawn from it.
ICON_DEFS = (
    '<linearGradient id="hi-bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#66A6E8"/>'
    '<stop offset="0.5" stop-color="#3A78D6"/><stop offset="1" stop-color="#2450B8"/></linearGradient>'
    '<linearGradient id="hi-lid" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#F2F5FA" stop-opacity="0.97"/>'
    '<stop offset="1" stop-color="#D3DDEC" stop-opacity="0.94"/></linearGradient>'
    '<linearGradient id="hi-base" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#C2CFE2"/>'
    '<stop offset="1" stop-color="#A7B7CF"/></linearGradient>'
    '<linearGradient id="hi-arrow" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#88919F"/>'
    '<stop offset="1" stop-color="#5D6676"/></linearGradient>'
    '<linearGradient id="hi-light" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#66A6E8"/>'
    '<stop offset="1" stop-color="#2450B8"/></linearGradient>')
LID = "M362 318 L662 318 Q712 318 720 368 L778 640 Q786 684 740 684 L284 684 Q238 684 246 640 L304 368 Q312 318 362 318 Z"
ARROW = "M460 196 L564 196 L564 450 L660 450 L512 598 L364 450 L460 450 Z"


def tw(s, size):
    w = 0.0
    for ch in s:
        w += 3.8 if ch in NARROW else 10.6 if ch in WIDE else 8.6 if ch.isupper() else 7.0
    return w * size / 13


class Pic:
    def __init__(self, w, h, c):
        self.w, self.h, self.c, self.o = w, h, c, []
        self.phones, self.late = [], []
        self.ids = 0

    def uid(self):
        self.ids += 1
        return f"u{self.ids}"

    # primitives -------------------------------------------------------------
    def r(self, x, y, w, h, fill="none", stroke=None, rx=0, sw=1, dash=False, op=None):
        st = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
        d = ' stroke-dasharray="5 4"' if dash else ""
        o = f' opacity="{op}"' if op is not None else ""
        self.o.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" fill="{fill}"{st}{d}{o}/>')

    def t(self, x, y, s, size=14, col=None, anchor="start", bold=False, italic=False, maxw=None):
        col = col or self.c["text"]
        k = 1.1 if bold else 1.0
        if maxw and tw(s, size) * k > maxw:
            while s and tw(s + "…", size) * k > maxw:
                s = s[:-1]
            s = s.rstrip() + "…"
        b = ' font-weight="600"' if bold else ""
        i = ' font-style="italic"' if italic else ""
        self.o.append(f'<text x="{x}" y="{y}" font-size="{size}" fill="{col}" text-anchor="{anchor}"{b}{i}>'
                      f'{escape(s)}</text>')

    def l(self, x1, y1, x2, y2, col=None, sw=1, cap="butt"):
        self.o.append(f'<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{col or self.c["line"]}" '
                      f'stroke-width="{sw}" stroke-linecap="{cap}"/>')

    def circ(self, x, y, r, fill="none", stroke=None, sw=1.6, dash=False):
        st = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
        d = ' stroke-dasharray="4 3"' if dash else ""
        self.o.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{fill}"{st}{d}/>')

    def path(self, d, fill="none", stroke=None, sw=1.8, rule=None):
        st = f' stroke="{stroke}" stroke-width="{sw}" stroke-linejoin="round" stroke-linecap="round"' if stroke else ""
        fr = f' fill-rule="{rule}"' if rule else ""
        self.o.append(f'<path d="{d}" fill="{fill}"{st}{fr}/>')

    def badge(self, x, y, n):
        """Old calls pass a row of design/android/references.md; it is drawn as this folder's element number."""
        n = new_row(n)
        if n is None:
            return
        self.nb(x, y, n)

    def nb(self, x, y, n):
        o, self.o = self.o, self.late
        self.circ(x, y, 10, self.c["badge"])
        self.t(x, y + 4, str(n), 11 if n < 10 else 10, "#ffffff", "middle", bold=True)
        self.o = o

    # glyphs (rough, monochrome) ---------------------------------------------
    def g(self, kind, cx, cy, col=None, s=1.0):
        col = col or self.c["text"]
        k = s
        if kind == "menu":
            for dy in (-6, 0, 6):
                self.l(cx - 9 * k, cy + dy * k, cx + 9 * k, cy + dy * k, col, 2, "round")
        elif kind == "search":
            self.circ(cx - 2 * k, cy - 2 * k, 6.5 * k, stroke=col, sw=2)
            self.l(cx + 3 * k, cy + 3 * k, cx + 8 * k, cy + 8 * k, col, 2.2, "round")
        elif kind in ("pin", "pinon"):
            f = col if kind == "pinon" else "none"
            self.path(f"M{cx-5*k},{cy-9*k} L{cx+5*k},{cy-9*k} L{cx+3*k},{cy-1*k} L{cx+7*k},{cy+3*k} "
                      f"L{cx-7*k},{cy+3*k} L{cx-3*k},{cy-1*k} Z", f, col, 1.8)
            self.l(cx, cy + 3 * k, cx, cy + 10 * k, col, 2, "round")
        elif kind == "pause":
            self.r(cx - 6 * k, cy - 7 * k, 4 * k, 14 * k, col, rx=1)
            self.r(cx + 2 * k, cy - 7 * k, 4 * k, 14 * k, col, rx=1)
        elif kind == "play":
            self.path(f"M{cx-5*k},{cy-8*k} L{cx+8*k},{cy} L{cx-5*k},{cy+8*k} Z", col)
        elif kind == "retry":
            self.path(f"M{cx+7*k},{cy-1*k} A{7*k} {7*k} 0 1 1 {cx+3*k},{cy-6*k}", stroke=col, sw=2)
            self.path(f"M{cx+1*k},{cy-10*k} L{cx+5*k},{cy-6*k} L{cx+1*k},{cy-2*k}", stroke=col, sw=2)
        elif kind == "plus":
            self.l(cx - 8 * k, cy, cx + 8 * k, cy, col, 2.4, "round")
            self.l(cx, cy - 8 * k, cx, cy + 8 * k, col, 2.4, "round")
        elif kind == "minus":
            self.l(cx - 7 * k, cy, cx + 7 * k, cy, col, 2.4, "round")
        elif kind == "back":
            self.l(cx - 8 * k, cy, cx + 8 * k, cy, col, 2, "round")
            self.path(f"M{cx-1*k},{cy-7*k} L{cx-8*k},{cy} L{cx-1*k},{cy+7*k}", stroke=col, sw=2)
        elif kind == "close":
            self.l(cx - 7 * k, cy - 7 * k, cx + 7 * k, cy + 7 * k, col, 2, "round")
            self.l(cx + 7 * k, cy - 7 * k, cx - 7 * k, cy + 7 * k, col, 2, "round")
        elif kind == "more":
            for dy in (-6, 0, 6):
                self.circ(cx, cy + dy * k, 2 * k, col)
        elif kind == "trash":
            self.r(cx - 6 * k, cy - 5 * k, 12 * k, 14 * k, stroke=col, rx=2, sw=1.8)
            self.l(cx - 9 * k, cy - 6 * k, cx + 9 * k, cy - 6 * k, col, 1.8, "round")
            self.l(cx - 3 * k, cy - 9 * k, cx + 3 * k, cy - 9 * k, col, 1.8, "round")
        elif kind == "emptytrash":  # Delete (Material's delete_forever, as built): the bin with an x in it
            self.r(cx - 6 * k, cy - 5 * k, 12 * k, 14 * k, stroke=col, rx=2, sw=1.8)
            self.l(cx - 9 * k, cy - 6 * k, cx + 9 * k, cy - 6 * k, col, 1.8, "round")
            self.l(cx - 3 * k, cy - 9 * k, cx + 3 * k, cy - 9 * k, col, 1.8, "round")
            self.l(cx - 3 * k, cy - 1 * k, cx + 3 * k, cy + 5 * k, col, 1.6, "round")
            self.l(cx + 3 * k, cy - 1 * k, cx - 3 * k, cy + 5 * k, col, 1.6, "round")
        elif kind == "listremove":  # Remove (Material's playlist_remove): list lines with a small x at their foot
            self.l(cx - 10 * k, cy - 7 * k, cx + 8 * k, cy - 7 * k, col, 1.8, "round")
            self.l(cx - 10 * k, cy - 1 * k, cx + 8 * k, cy - 1 * k, col, 1.8, "round")
            self.l(cx - 10 * k, cy + 5 * k, cx - 1 * k, cy + 5 * k, col, 1.8, "round")
            self.l(cx + 3 * k, cy + 3 * k, cx + 9 * k, cy + 9 * k, col, 1.8, "round")
            self.l(cx + 9 * k, cy + 3 * k, cx + 3 * k, cy + 9 * k, col, 1.8, "round")
        elif kind == "deletesweep":  # Empty trash (Material's delete_sweep): lines sweeping into a small bin
            for i, ln in enumerate((7, 5, 3)):
                self.l(cx - 10 * k, cy + (i * 4 - 3) * k, cx + (ln - 10) * k, cy + (i * 4 - 3) * k, col, 1.6, "round")
            self.r(cx + 0 * k, cy - 4 * k, 9 * k, 12 * k, stroke=col, rx=2, sw=1.7)
            self.l(cx - 2 * k, cy - 5 * k, cx + 11 * k, cy - 5 * k, col, 1.7, "round")
        elif kind == "restoretrash":   # Restore (Material's restore_from_trash): the bin with an arrow up in it
            self.r(cx - 6 * k, cy - 5 * k, 12 * k, 14 * k, stroke=col, rx=2, sw=1.8)
            self.l(cx - 9 * k, cy - 6 * k, cx + 9 * k, cy - 6 * k, col, 1.8, "round")
            self.l(cx - 3 * k, cy - 9 * k, cx + 3 * k, cy - 9 * k, col, 1.8, "round")
            self.l(cx, cy + 6 * k, cx, cy - 1 * k, col, 1.6, "round")
            self.path(f"M{cx-3*k},{cy+2*k} L{cx},{cy-1*k} L{cx+3*k},{cy+2*k}", stroke=col, sw=1.6)
        elif kind in ("selectall", "deselect"):   # Material's select_all / deselect: a dashed square round a square
            self.r(cx - 9 * k, cy - 9 * k, 18 * k, 18 * k, stroke=col, sw=1.6, dash=True)
            self.r(cx - 4 * k, cy - 4 * k, 8 * k, 8 * k, stroke=col, sw=1.6)
            if kind == "deselect":
                self.l(cx - 10 * k, cy - 10 * k, cx + 10 * k, cy + 10 * k, col, 1.8, "round")
        elif kind == "paste":
            self.r(cx - 7 * k, cy - 7 * k, 14 * k, 17 * k, stroke=col, rx=2, sw=1.8)
            self.r(cx - 4 * k, cy - 10 * k, 8 * k, 5 * k, self.c["field"], col, rx=1, sw=1.6)
        elif kind == "folder":
            self.path(f"M{cx-9*k},{cy-6*k} L{cx-3*k},{cy-6*k} L{cx-1*k},{cy-3*k} L{cx+9*k},{cy-3*k} "
                      f"L{cx+9*k},{cy+7*k} L{cx-9*k},{cy+7*k} Z", stroke=col, sw=1.8)
        elif kind == "qstop":   # Stop queue (spec §3: stop.circle): a circle with a small square
            self.circ(cx, cy, 9 * k, stroke=col, sw=1.9)
            self.r(cx - 3.5 * k, cy - 3.5 * k, 7 * k, 7 * k, col, rx=1)
        elif kind == "qplay":   # Start queue in the Downloads bar (Material's Filled.PlayArrow): a solid triangle
            self.path(f"M{cx-4*k},{cy-7*k} L{cx+7*k},{cy} L{cx-4*k},{cy+7*k} Z", col, col, 1.2)
        elif kind == "qsquare": # Stop queue in the Downloads bar (Material's Filled.Stop): a solid square
            self.r(cx - 6 * k, cy - 6 * k, 12 * k, 12 * k, col)
        elif kind == "qstart":  # Start queue (spec §3): three lines, a small play before the first
            for dy in (-6, 0, 6):
                self.l(cx - 1 * k, cy + dy * k, cx + 10 * k, cy + dy * k, col, 2, "round")
            self.path(f"M{cx-10*k},{cy-10*k} L{cx-4*k},{cy-6*k} L{cx-10*k},{cy-2*k} Z", col)
        elif kind == "share":
            for px_, py_ in ((6, -7), (-6, 0), (6, 7)):
                self.circ(cx + px_ * k, cy + py_ * k, 2.8 * k, col)
            self.l(cx - 6 * k, cy, cx + 6 * k, cy - 7 * k, col, 1.6)
            self.l(cx - 6 * k, cy, cx + 6 * k, cy + 7 * k, col, 1.6)
        elif kind == "globe":
            self.circ(cx, cy, 8 * k, stroke=col, sw=1.7)
            self.o.append(f'<ellipse cx="{cx}" cy="{cy}" rx="{3.5*k}" ry="{8*k}" fill="none" stroke="{col}" stroke-width="1.5"/>')
            self.l(cx - 8 * k, cy, cx + 8 * k, cy, col, 1.5)
        elif kind == "shield":
            self.path(f"M{cx},{cy-8*k} L{cx+7*k},{cy-5*k} L{cx+7*k},{cy+1*k} Q{cx+7*k},{cy+6*k} {cx},{cy+9*k} "
                      f"Q{cx-7*k},{cy+6*k} {cx-7*k},{cy+1*k} L{cx-7*k},{cy-5*k} Z", col if s < 0 else "none", col, 1.7)
        elif kind == "fwd":
            self.l(cx - 8 * k, cy, cx + 8 * k, cy, col, 2, "round")
            self.path(f"M{cx+1*k},{cy-7*k} L{cx+8*k},{cy} L{cx+1*k},{cy+7*k}", stroke=col, sw=2)
        elif kind == "list":
            for dy in (-5, 0, 5):
                self.circ(cx - 7 * k, cy + dy * k, 1.4 * k, col)
                self.l(cx - 3 * k, cy + dy * k, cx + 8 * k, cy + dy * k, col, 1.8, "round")
        elif kind == "check":
            self.path(f"M{cx-6*k},{cy} L{cx-2*k},{cy+4*k} L{cx+6*k},{cy-5*k}", stroke=col, sw=2.2)
        elif kind == "chev":
            self.path(f"M{cx-3*k},{cy-6*k} L{cx+3*k},{cy} L{cx-3*k},{cy+6*k}", stroke=col, sw=2)
        elif kind == "down":
            self.path(f"M{cx-5*k},{cy-3*k} L{cx},{cy+3*k} L{cx+5*k},{cy-3*k}", stroke=col, sw=2)
        elif kind == "edit":
            self.path(f"M{cx-7*k},{cy+7*k} L{cx-6*k},{cy+2*k} L{cx+4*k},{cy-8*k} L{cx+8*k},{cy-4*k} "
                      f"L{cx-2*k},{cy+6*k} Z", stroke=col, sw=1.7)
        elif kind in ("star", "staron"):  # Favorites: outline, filled once the page is a favorite
            pts = []
            for i in range(10):
                rr = (9 if i % 2 == 0 else 4) * k
                a = -math.pi / 2 + i * math.pi / 5
                pts.append(f"{cx + rr * math.cos(a):.1f},{cy + 1 * k + rr * math.sin(a):.1f}")
            self.path("M" + " L".join(pts) + " Z", col if kind == "staron" else "none", col, 1.7)
        elif kind == "fullscreen":  # Full screen: four corners
            for sx in (-1, 1):
                for sy in (-1, 1):
                    self.path(f"M{cx+sx*8*k},{cy+sy*3*k} L{cx+sx*8*k},{cy+sy*8*k} L{cx+sx*3*k},{cy+sy*8*k}",
                              stroke=col, sw=2)
        elif kind == "exitfull":  # leave full screen: four corners pointing in
            for sx in (-1, 1):
                for sy in (-1, 1):
                    self.path(f"M{cx+sx*2*k},{cy+sy*7*k} L{cx+sx*2*k},{cy+sy*2*k} L{cx+sx*7*k},{cy+sy*2*k}",
                              stroke=col, sw=2)
        elif kind == "open":  # Open file: a box with an arrow leaving its corner
            self.path(f"M{cx-1*k},{cy-7*k} L{cx-7*k},{cy-7*k} L{cx-7*k},{cy+7*k} L{cx+7*k},{cy+7*k} L{cx+7*k},{cy+1*k}",
                      stroke=col, sw=1.8)
            self.l(cx - 1 * k, cy + 1 * k, cx + 7 * k, cy - 7 * k, col, 1.8, "round")
            self.path(f"M{cx+2*k},{cy-7*k} L{cx+7*k},{cy-7*k} L{cx+7*k},{cy-2*k}", stroke=col, sw=1.8)
        elif kind == "link":  # Share link: two rounded links
            self.r(cx - 10 * k, cy - 4 * k, 11 * k, 8 * k, stroke=col, rx=4 * k, sw=1.8)
            self.r(cx - 1 * k, cy - 4 * k, 11 * k, 8 * k, stroke=col, rx=4 * k, sw=1.8)
        elif kind == "key":  # a password: a key
            self.circ(cx - 5 * k, cy, 4 * k, stroke=col, sw=1.8)
            self.l(cx - 1 * k, cy, cx + 9 * k, cy, col, 1.8, "round")
            self.l(cx + 6 * k, cy, cx + 6 * k, cy + 4 * k, col, 1.8, "round")
        elif kind == "arrow":  # ← Navigate up, Material's top app bar
            self.l(cx - 8 * k, cy, cx + 8 * k, cy, col, 2, "round")
            self.path(f"M{cx-2*k},{cy-6*k} L{cx-8*k},{cy} L{cx-2*k},{cy+6*k}", stroke=col, sw=2)
        elif kind == "closeall":  # Close all: two stacked tabs, an x on the front one
            self.path(f"M{cx-4*k},{cy-6*k} L{cx-4*k},{cy-9*k} L{cx+9*k},{cy-9*k} L{cx+9*k},{cy+4*k} L{cx+6*k},{cy+4*k}",
                      stroke=col, sw=1.8)
            self.r(cx - 9 * k, cy - 5 * k, 14 * k, 14 * k, stroke=col, rx=3 * k, sw=1.8)
            self.l(cx - 5 * k, cy - 1 * k, cx + 1 * k, cy + 5 * k, col, 1.8, "round")
            self.l(cx + 1 * k, cy - 1 * k, cx - 5 * k, cy + 5 * k, col, 1.8, "round")
        elif kind == "exit":  # Leave (incognito): an open door frame with an arrow going out of it
            self.path(f"M{cx-1*k},{cy-8*k} L{cx-7*k},{cy-8*k} L{cx-7*k},{cy+8*k} L{cx-1*k},{cy+8*k}", stroke=col, sw=2)
            self.l(cx - 3 * k, cy, cx + 8 * k, cy, col, 2, "round")
            self.path(f"M{cx+4*k},{cy-4*k} L{cx+8*k},{cy} L{cx+4*k},{cy+4*k}", stroke=col, sw=2)
        elif kind == "mask":  # Incognito: a hat's brim over two round lenses
            self.path(f"M{cx-6*k},{cy-3*k} L{cx-4*k},{cy-9*k} L{cx+4*k},{cy-9*k} L{cx+6*k},{cy-3*k} Z", col, col, 1.4)
            self.l(cx - 10 * k, cy - 3 * k, cx + 10 * k, cy - 3 * k, col, 1.8, "round")
            self.circ(cx - 5 * k, cy + 4 * k, 3.6 * k, stroke=col, sw=1.7)
            self.circ(cx + 5 * k, cy + 4 * k, 3.6 * k, stroke=col, sw=1.7)
            self.l(cx - 1.4 * k, cy + 4 * k, cx + 1.4 * k, cy + 4 * k, col, 1.5)
        elif kind == "history":  # a clock with an arrow running back round it
            self.path(f"M{cx-7*k},{cy-4*k} A{8*k} {8*k} 0 1 1 {cx-8*k},{cy+1*k}", stroke=col, sw=1.8)
            self.path(f"M{cx-9*k},{cy-8*k} L{cx-7*k},{cy-4*k} L{cx-3*k},{cy-5*k}", stroke=col, sw=1.8)
            self.path(f"M{cx},{cy-4*k} L{cx},{cy+1*k} L{cx+4*k},{cy+3*k}", stroke=col, sw=1.8)
        elif kind == "sweep":  # Clear history: a broom-like sweep of lines
            self.l(cx + 7 * k, cy - 9 * k, cx - 1 * k, cy + 1 * k, col, 1.9, "round")
            self.path(f"M{cx-4*k},{cy-1*k} L{cx+2*k},{cy+4*k} L{cx-2*k},{cy+9*k} L{cx-9*k},{cy+4*k} Z", stroke=col, sw=1.7)
        elif kind == "copy":
            self.r(cx - 7 * k, cy - 4 * k, 11 * k, 12 * k, stroke=col, rx=2, sw=1.7)
            self.path(f"M{cx-3*k},{cy-4*k} L{cx-3*k},{cy-8*k} L{cx+8*k},{cy-8*k} L{cx+8*k},{cy+4*k} L{cx+4*k},{cy+4*k}",
                      stroke=col, sw=1.7)

        elif kind == "dl":   # Downloads: an arrow coming down into a tray (the way back to the list)
            self.l(cx, cy - 9 * k, cx, cy + 3 * k, col, 2, "round")
            self.path(f"M{cx-5*k},{cy-2*k} L{cx},{cy+3*k} L{cx+5*k},{cy-2*k}", stroke=col, sw=2)
            self.path(f"M{cx-9*k},{cy+3*k} L{cx-9*k},{cy+8*k} L{cx+9*k},{cy+8*k} L{cx+9*k},{cy+3*k}", stroke=col, sw=2)
        elif kind == "upload":   # Export: an arrow going up out of a tray
            self.l(cx, cy - 9 * k, cx, cy + 3 * k, col, 2, "round")
            self.path(f"M{cx-5*k},{cy-4*k} L{cx},{cy-9*k} L{cx+5*k},{cy-4*k}", stroke=col, sw=2)
            self.path(f"M{cx-9*k},{cy+3*k} L{cx-9*k},{cy+8*k} L{cx+9*k},{cy+8*k} L{cx+9*k},{cy+3*k}", stroke=col, sw=2)
        elif kind == "favs":  # Favorites (the list): a star over lines
            pts = []
            for i in range(10):
                rr = (6 if i % 2 == 0 else 2.6) * k
                a = -math.pi / 2 + i * math.pi / 5
                pts.append(f"{cx - 3 * k + rr * math.cos(a):.1f},{cy - 3 * k + rr * math.sin(a):.1f}")
            self.path("M" + " L".join(pts) + " Z", "none", col, 1.5)
            self.l(cx + 5 * k, cy - 3 * k, cx + 9 * k, cy - 3 * k, col, 1.8, "round")
            self.l(cx - 9 * k, cy + 6 * k, cx + 9 * k, cy + 6 * k, col, 1.8, "round")
        elif kind == "reader":  # Reader view: a page of plain lines
            self.r(cx - 8 * k, cy - 9 * k, 16 * k, 18 * k, stroke=col, rx=2, sw=1.7)
            for dy in (-4, 0, 4):
                self.l(cx - 4.5 * k, cy + dy * k, cx + 4.5 * k, cy + dy * k, col, 1.5, "round")
        elif kind == "translate":  # Translate: a big A and a small a with an arrow between
            self.t(cx - 4 * k, cy + 1 * k, "A", 13 * k, col, "middle", bold=True)
            self.t(cx + 5 * k, cy + 9 * k, "a", 11 * k, col, "middle", bold=True)
            self.path(f"M{cx+2*k},{cy-8*k} Q{cx+8*k},{cy-8*k} {cx+8*k},{cy-2*k}", stroke=col, sw=1.4)
        elif kind == "aa":
            self.t(cx, cy + 5 * k, "Aa", 15 * k, col, "middle", bold=True)
        elif kind == "up":
            self.path(f"M{cx-6*k},{cy+3*k} L{cx},{cy-3*k} L{cx+6*k},{cy+3*k}", stroke=col, sw=2)
        elif kind == "dn":
            self.path(f"M{cx-6*k},{cy-3*k} L{cx},{cy+3*k} L{cx+6*k},{cy-3*k}", stroke=col, sw=2)
        elif kind == "print":
            self.r(cx - 5 * k, cy - 9 * k, 10 * k, 5 * k, stroke=col, sw=1.6)
            self.r(cx - 9 * k, cy - 4 * k, 18 * k, 9 * k, stroke=col, rx=2, sw=1.7)
            self.r(cx - 5 * k, cy + 2 * k, 10 * k, 7 * k, self.c["sheet"], col, sw=1.6)
        elif kind == "pdf":
            self.path(f"M{cx-7*k},{cy-9*k} L{cx+3*k},{cy-9*k} L{cx+7*k},{cy-5*k} L{cx+7*k},{cy+9*k} L{cx-7*k},{cy+9*k} Z",
                      stroke=col, sw=1.6)
            self.t(cx, cy + 4 * k, "PDF", 6.5 * k, col, "middle", bold=True)
        elif kind == "desktop":  # Desktop site: a screen on a stand
            self.r(cx - 9 * k, cy - 8 * k, 18 * k, 12 * k, stroke=col, rx=1.5, sw=1.7)
            self.l(cx, cy + 4 * k, cx, cy + 8 * k, col, 1.7)
            self.l(cx - 5 * k, cy + 8 * k, cx + 5 * k, cy + 8 * k, col, 1.7, "round")
        elif kind == "lock":
            self.r(cx - 7 * k, cy - 2 * k, 14 * k, 11 * k, stroke=col, rx=2, sw=1.7)
            self.path(f"M{cx-4*k},{cy-2*k} L{cx-4*k},{cy-5*k} A{4*k} {4*k} 0 0 1 {cx+4*k},{cy-5*k} L{cx+4*k},{cy-2*k}",
                      stroke=col, sw=1.7)
        elif kind == "loc":  # location: a map pin
            self.path(f"M{cx},{cy+9*k} C{cx-3*k},{cy+4*k} {cx-7*k},{cy} {cx-7*k},{cy-3*k} A{7*k} {7*k} 0 0 1 {cx+7*k},{cy-3*k} "
                      f"C{cx+7*k},{cy} {cx+3*k},{cy+4*k} {cx},{cy+9*k} Z", stroke=col, sw=1.7)
            self.circ(cx, cy - 3 * k, 2.4 * k, stroke=col, sw=1.5)
        elif kind == "cam":
            self.r(cx - 9 * k, cy - 5 * k, 13 * k, 11 * k, stroke=col, rx=2, sw=1.7)
            self.path(f"M{cx+4*k},{cy-1*k} L{cx+9*k},{cy-4*k} L{cx+9*k},{cy+5*k} L{cx+4*k},{cy+2*k}", stroke=col, sw=1.7)
        elif kind == "mic":
            self.r(cx - 3.5 * k, cy - 9 * k, 7 * k, 12 * k, stroke=col, rx=3.5 * k, sw=1.7)
            self.path(f"M{cx-7*k},{cy-1*k} A{7*k} {7*k} 0 0 0 {cx+7*k},{cy-1*k}", stroke=col, sw=1.6)
            self.l(cx, cy + 6 * k, cx, cy + 9 * k, col, 1.6)
        elif kind == "bell":
            self.path(f"M{cx-7*k},{cy+5*k} L{cx-6*k},{cy-2*k} A{6*k} {6*k} 0 0 1 {cx+6*k},{cy-2*k} L{cx+7*k},{cy+5*k} Z",
                      stroke=col, sw=1.7)
            self.l(cx - 2 * k, cy + 8 * k, cx + 2 * k, cy + 8 * k, col, 1.7, "round")
        elif kind == "eye":
            self.path(f"M{cx-9*k},{cy} Q{cx},{cy-9*k} {cx+9*k},{cy} Q{cx},{cy+9*k} {cx-9*k},{cy} Z", stroke=col, sw=1.6)
            self.circ(cx, cy, 2.8 * k, col)
        elif kind == "image":
            self.r(cx - 9 * k, cy - 7 * k, 18 * k, 14 * k, stroke=col, rx=2, sw=1.6)
            self.path(f"M{cx-7*k},{cy+5*k} L{cx-2*k},{cy-1*k} L{cx+2*k},{cy+3*k} L{cx+4*k},{cy+1*k} L{cx+7*k},{cy+5*k}",
                      stroke=col, sw=1.5)
        elif kind == "text":   # a text link: lines with a link's underline
            self.l(cx - 8 * k, cy - 4 * k, cx + 8 * k, cy - 4 * k, col, 1.8, "round")
            self.l(cx - 8 * k, cy + 2 * k, cx + 4 * k, cy + 2 * k, col, 1.8, "round")
            self.l(cx - 8 * k, cy + 7 * k, cx + 8 * k, cy + 7 * k, col, 1.2)
        elif kind == "gear":     # Settings: a wheel with eight teeth
            self.circ(cx, cy, 3 * k, stroke=col, sw=1.8)
            self.circ(cx, cy, 6.5 * k, stroke=col, sw=1.8)
            for i in range(8):
                a = i * math.pi / 4
                self.l(cx + 6.5 * k * math.cos(a), cy + 6.5 * k * math.sin(a), cx + 9.5 * k * math.cos(a),
                       cy + 9.5 * k * math.sin(a), col, 2.6, "round")
        elif kind == "maskplus":   # New incognito tab: the mask with a small +
            self.g("mask", cx - 2 * k, cy + 1 * k, col, 0.85 * k)
            self.l(cx + 6 * k, cy - 9 * k, cx + 12 * k, cy - 9 * k, col, 1.8, "round")
            self.l(cx + 9 * k, cy - 12 * k, cx + 9 * k, cy - 6 * k, col, 1.8, "round")

    def ftile(self, cx, cy, label, col=None):
        """File-type icon: a page outline with a short type label (placeholder for the spec's file icons)."""
        col = col or self.c["dim"]
        self.path(f"M{cx-11},{cy-14} L{cx+5},{cy-14} L{cx+11},{cy-8} L{cx+11},{cy+14} L{cx-11},{cy+14} Z",
                  stroke=col, sw=1.6)
        self.t(cx, cy + 6, label, 7.5, col, "middle", bold=True)

    def svg(self):
        head = (f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
                f'width="{self.w}" height="{self.h}" viewBox="0 0 {self.w} {self.h}" font-family="{FONT}">'
                f'<defs>{ICON_DEFS}</defs>')
        return head + f'<rect width="{self.w}" height="{self.h}" fill="{self.c["page"]}"/>' + "".join(self.o) + "</svg>"


# --------------------------------------------------------------------------------------------------------
# the app icon, drawn from the desktop's icon/icon.svg (the tile's drive and arrow)

def glyph(p, cx, cy, s, mono=None, gap=None):
    """The drive and its arrow, centred at (cx, cy), s px per unit of the desktop's 1024 drawing.
    mono: one colour (themed layer); the arrow and the drive's light are cut out with `gap` (the tile's colour)."""
    t = f'transform="translate({cx},{cy}) scale({s}) translate(-512,-496)"'
    if mono:
        g = (f'<rect x="246" y="600" width="532" height="196" rx="56" fill="{mono}"/>'
             f'<path d="{LID}" fill="{mono}"/>'
             f'<circle cx="680" cy="740" r="30" fill="{gap}"/>'
             f'<path d="{ARROW}" fill="{mono}" stroke="{gap}" stroke-width="40" stroke-linejoin="round"/>')
    else:
        g = ('<rect x="246" y="600" width="532" height="196" rx="56" fill="url(#hi-base)" stroke="#FFFFFF" '
             'stroke-opacity="0.7" stroke-width="4"/><circle cx="680" cy="740" r="26" fill="url(#hi-light)"/>'
             f'<path d="{LID}" fill="url(#hi-lid)" stroke="#FFFFFF" stroke-width="4"/>'
             f'<path d="{ARROW}" fill="url(#hi-arrow)" stroke="#FFFFFF" stroke-opacity="0.85" stroke-width="8" '
             'stroke-linejoin="round"/>')
    p.o.append(f'<g {t}>{g}</g>')


def squircle(cx, cy, r):
    k = r * 0.92
    return (f"M{cx},{cy-r} C{cx+k},{cy-r} {cx+r},{cy-k} {cx+r},{cy} C{cx+r},{cy+k} {cx+k},{cy+r} {cx},{cy+r} "
            f"C{cx-k},{cy+r} {cx-r},{cy+k} {cx-r},{cy} C{cx-r},{cy-k} {cx-k},{cy-r} {cx},{cy-r} Z")


def mask_path(shape, cx, cy, d):
    r = d / 2
    if shape == "circle":
        return f"M{cx-r},{cy} A{r} {r} 0 1 0 {cx+r},{cy} A{r} {r} 0 1 0 {cx-r},{cy} Z"
    if shape == "squircle":
        return squircle(cx, cy, r)
    if shape == "rsquare":
        return rrect(cx - r, cy - r, d, d, d * 0.22)
    return rrect(cx - r, cy - r, d, d, 0)


def app_icon(p, cx, cy, d, shape="circle", themed=None):
    """The adaptive icon as the phone shows it: d px across the 72 dp the mask lets through.
    The logo is 52 dp tall, inside the 66 dp safe zone (P6)."""
    cid = p.uid()
    p.o.append(f'<clipPath id="{cid}"><path d="{mask_path(shape, cx, cy, d)}"/></clipPath><g clip-path="url(#{cid})">')
    if themed:
        bg, fg = themed
        p.r(cx - d / 2, cy - d / 2, d, d, bg)
        glyph(p, cx, cy, 52 / 600 * d / 72, mono=fg, gap=bg)
    else:
        p.r(cx - d / 2, cy - d / 2, d, d, "url(#hi-bg)")
        glyph(p, cx, cy, 52 / 600 * d / 72)
    p.o.append("</g>")


SMALL = ("M10.2,2 H13.8 V9 H17.6 L12,14.6 L6.4,9 H10.2 Z "
         "M5,15.6 H19 A2,2 0 0 1 21,17.6 V19.6 A2,2 0 0 1 19,21.6 H5 A2,2 0 0 1 3,19.6 V17.6 A2,2 0 0 1 5,15.6 Z "
         "M17.4,17.4 A1.2,1.2 0 1 0 17.4,19.8 A1.2,1.2 0 1 0 17.4,17.4 Z")


def small_icon(p, x, y, size, col):
    """The notification's small icon: one colour, alpha only, on a 24 dp grid (the arrow coming into the drive)."""
    p.o.append(f'<path transform="translate({x},{y}) scale({size/24})" d="{SMALL}" fill="{col}" fill-rule="evenodd"/>')


# --------------------------------------------------------------------------------------------------------
# building blocks, each drawn inside a phone whose screen starts at (X, Y)

def rrect(x, y, w, h, r):
    return (f"M{x+r},{y} H{x+w-r} A{r} {r} 0 0 1 {x+w},{y+r} V{y+h-r} A{r} {r} 0 0 1 {x+w-r},{y+h} "
            f"H{x+r} A{r} {r} 0 0 1 {x},{y+h-r} V{y+r} A{r} {r} 0 0 1 {x+r},{y} Z")


def phone(p, X, Y, caption=None):
    c = p.c
    p.r(X, Y, PW, PH, c["bg"], rx=24)
    p.phones.append((X, Y, caption))
    p._phone_bottom = Y + PH
    global MODE
    MODE = "home"


def frames(p):
    """Drawn last: the page around each phone and its frame hide whatever runs past the screen's edge."""
    c = p.c
    for X, Y, caption in p.phones:
        outer = rrect(X - 10, Y - 10, PW + 20, PH + 20, 34)
        p.o.append(f'<path d="M{X-30},{Y-30} h{PW+60} v{PH+60} h-{PW+60} Z {outer}" fill="{c["page"]}" '
                   f'fill-rule="evenodd"/>')
        p.o.append(f'<path d="{outer} {rrect(X, Y, PW, PH, 24)}" fill="{c["frame"]}" fill-rule="evenodd"/>')
        if caption:
            p.t(X + PW / 2, Y + PH + 40, caption, 15, c["dim"], "middle")


def status_bar(p, X, Y, fill=None, notif=False):
    c = p.c
    p.r(X, Y, PW, SB, fill or c["hdr"], rx=0)
    p.r(X, Y, PW, 14, fill or c["hdr"], rx=24)
    p.t(X + 22, Y + 19, "9:41", 12, c["text"], bold=True)
    if notif:   # the app's small icon, shown while something downloads
        small_icon(p, X + 58, Y + 6, 16, c["text"])
    p.r(X + PW - 58, Y + 10, 12, 9, c["dim"], rx=1)
    p.r(X + PW - 40, Y + 10, 20, 9, stroke=c["dim"], rx=2)
    p.r(X + PW - 38, Y + 12, 12, 5, c["dim"])


def gesture_bar(p, X, Y):
    p.r(X + PW / 2 - 54, Y + PH - 12, 108, 4, p.c["dim"], rx=2)


def header(p, X, Y, title, icons=(), lead=None, sub=None, selected=False):
    """Kept for the few callers that only need a tab's title row; ☰ and the commands are in the bottom bar now."""
    title_row(p, X, Y, title, sub=sub, lead=lead if lead == "close" else None,
              fill=p.c["chipsel"] if selected else None)
    return {"right": X + PW - 8}


def chips(p, X, y, items, sel=0):
    c = p.c
    x = X + 12
    for i, (label, n) in enumerate(items):
        s = f"{label}  {n}" if n is not None else label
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
    # the row scrolls sideways: fade at the right edge
    p.r(X + PW - 24, y - 2, 24, 36, c["bg"], op=0.75)


def action_row(p, X, y, items, h=58, fill=None):
    """A row of its own with labelled buttons (icon over a short word); items = [(glyph, label, dim)]."""
    c = p.c
    p.r(X, y, PW, h, fill or c["bg"])
    w = PW / len(items)
    for i, (ic, lab, dim) in enumerate(items):
        cx = X + w * i + w / 2
        col = c["off"] if dim else c["text"]
        p.g(ic, cx, y + 20, col, 0.85)
        p.t(cx, y + 47, lab, 11.5, col, "middle")
    p.l(X, y + h, X + PW, y + h, c["line"], 0.8)
    return y + h


def segbar(p, x, y, w, h, parts, rx=2):
    """Progress drawn as the file's segments (spec §6): parts = [(fraction, state)] with state ok/acc/wait/gap."""
    c = p.c
    p.r(x, y, w, h, c["surf"], c["line"], rx=rx, sw=0.8)
    cx = x
    for frac, st in parts:
        ww = w * frac
        if st != "gap":
            p.r(cx, y, ww, h, {"ok": c["ok"], "acc": c["acc"], "wait": c["wait"]}[st], rx=0)
        cx += ww
    cx = x
    for frac, st in parts[:-1]:
        cx += w * frac
        if h >= 8:
            p.l(cx, y, cx, y + h, c["bg"], 1)


NAME_GAP = 15 * 1.28   # one more line of a wrapped 15 sp name


# A download row's columns: the 40 dp icon or thumbnail, which is also its selection target (Gmail's sender picture,
# 2026-12-18): a tap on it selects the row and it turns into the ticked check circle; then the name. The Select all
# row's circle sits in the same column above it.
CK_X = IC_X = 32
NX = 60


def name_lines(name, ctrl):
    """A row's name in lines: it wraps after - . _ like the app's FileName (layout.md), never cut with …."""
    return wrapc(name, 15, PW - NX - (60 if ctrl else 16))


def row_h(name, ctrl, h=76):
    """A row's height: 76 dp, and a line more for each line its name wraps to."""
    return h + NAME_GAP * (len(name_lines(name, ctrl)) - 1)


def on_acc(p):
    """The tick on the accent: white in light, the dark background in dark (white on #6D9BE3 is 2.8:1)."""
    return p.c["bg"] if p.c["name"] == "dark" else "#ffffff"


def check_circle(p, cx, cy, on):
    """The check circle of a row and of the Select all row: an outline when off, filled with a tick when on."""
    c = p.c
    if on:
        p.circ(cx, cy, 14, c["acc"])
        p.g("check", cx, cy, on_acc(p), 0.9)
    else:
        p.circ(cx, cy, 13, stroke=c["dim"])


def row(p, X, y, ftype, name, line2, state, prog=None, ctrl=None, checked=False, line2col=None, h=76, pressed=False):
    """A download row: check circle, type icon, name (wrapped), slim bar while unfinished, one secondary line,
    pause/resume at the right. A tap on the icon selects (it turns into the ticked circle), a tap on the rest opens,
    a long press opens the row's menu (2026-12-18). Returns its height."""
    c = p.c
    names = name_lines(name, ctrl)
    ex = NAME_GAP * (len(names) - 1)
    h += ex
    p.r(X, y, PW, h, c["chipsel"] if checked else c["bg"])
    if pressed:   # held down: Material's pressed state layer while its menu is open
        p.r(X, y, PW, h, c["text"], op=0.08)
    if checked:
        check_circle(p, X + CK_X, y + h / 2, True)
    else:
        p.ftile(X + IC_X, y + h / 2 - 2, ftype)
    nx = X + NX
    right = X + PW - (60 if ctrl else 16)
    for i, ln in enumerate(names):
        p.t(nx, y + 27 + NAME_GAP * i, ln, 15)
    if prog is not None:
        segbar(p, nx, y + 38 + ex, right - nx, 4, prog, rx=2)
        p.t(nx, y + 61 + ex, line2, 12.5, line2col or c["dim"], maxw=right - nx)
    else:
        p.t(nx, y + 50 + ex, line2, 12.5, line2col or c["dim"], maxw=right - nx)
    if ctrl:
        cx, cy = X + PW - 32, y + h / 2
        p.circ(cx, cy, 20, c["btn"])
        p.g(ctrl, cx, cy, c["text"], 0.8)
    p.l(nx, y + h, X + PW, y + h, c["line"], 0.8)
    return h


UBU = [(0.18, "ok"), (0.07, "acc"), (0.08, "gap"), (0.15, "ok"), (0.05, "acc"), (0.12, "gap"), (0.14, "ok"),
       (0.04, "acc"), (0.17, "gap")]
# The whole list, newest first (12 downloads). Unfinished rows carry (done bytes, total bytes) for the sums.
ROWS = [
    ("ISO", "ubuntu-24.04.2-desktop-amd64.iso", "1.9 GB / 4.0 GB · 6.2 MB/s · 6 min left", "run", UBU, "pause"),
    ("MP4", "Big Buck Bunny 1080p.mp4", "84 MB / 690 MB · 3.1 MB/s · 3 min left", "run",
     [(0.08, "ok"), (0.04, "acc"), (0.88, "gap")], "pause"),
    ("TXZ", "blender-4.3-linux-x64.tar.xz", "Waiting · 380 MB", "wait", [(1.0, "gap")], "play"),
    ("MP3", "podcast-episode-212.mp3", "Paused 63% · 41 MB / 65 MB", "paused", [(0.63, "ok"), (0.37, "gap")],
     "play"),
    ("PDF", "annual-report-2026.pdf", "Failed: 404 Not Found", "failed", None, "retry"),
    ("ZIP", "photos-backup-november.zip", "2.4 GB · Finished 09:14", "done", None, None),
    ("TXT", "release-notes.txt", "12 KB · Finished yesterday", "done", None, None),
    ("ISO", "ubuntu-22.04.5-live-server-amd64.iso", "2.6 GB · Finished Nov 28", "done", None, None),
    ("7Z", "fonts-collection.7z", "310 MB · Finished Nov 27", "done", None, None),
    ("TXZ", "linux-6.12.tar.xz", "141 MB · Finished Nov 25", "done", None, None),
    ("MP4", "lecture-recording-week-9.mp4", "Waiting · 1.1 GB", "wait", [(1.0, "gap")], "play"),
    ("ISO", "debian-12.8.0-amd64-DVD-1.iso", "Paused 32% · 1.2 GB / 3.7 GB", "paused", [(0.32, "ok"), (0.68, "gap")],
     "play"),
]
# The two running rows, in bytes, for every combined figure (Keep on Top, the folded notification).
RUNNING = [(1.9e9, 4.0e9, 6.2e6), (84e6, 690e6, 3.1e6)]
DONE, TOTAL = sum(d for d, _, _ in RUNNING), sum(t for _, t, _ in RUNNING)
PCT = round(100 * DONE / TOTAL)                                    # (1.9 GB + 84 MB) / (4.0 GB + 690 MB) = 42 %
SPEED = sum(s for _, _, s in RUNNING) / 1e6                         # 9.3 MB/s
LEFT = max(round((t - d) / s / 60) for d, t, s in RUNNING)          # the last one to finish: 6 min


def counts(rows):
    st = [r[3] for r in rows]
    return [("All", len(st)), ("Downloading", st.count("run")), ("Paused", st.count("paused") + st.count("wait")),
            ("Finished", st.count("done")), ("Unfinished", len(st) - st.count("done"))]


FOOTER = f"2 active · {SPEED:.1f} MB/s · 2 waiting"


def list_rows(p, X, y, rows, checked=(), bottom=None, pressed=None):
    c = p.c
    for i, (ft, name, l2, st, prog, ctrl) in enumerate(rows):
        if bottom is not None and y >= bottom:
            break
        y += row(p, X, y, ft, name, l2, st, prog, ctrl, i in (checked or ()),
                 c["red"] if st == "failed" else None, pressed=(i == pressed))
    return y


def rows_top(rows):
    """Where each row starts, from 0, and where the last one ends (rows of different heights)."""
    out = [0]
    for r in rows:
        out.append(out[-1] + row_h(r[1], r[5]))
    return out


def vpn_banner(p, X, y):
    """The VPN note under the chips: one sentence, a text button and ✕; returns the y under it."""
    c = p.c
    h = 62
    p.r(X, y, PW, h, c["themebg"])
    p.circ(X + 24, y + 22, 9, stroke=c["themefg"], sw=1.6)
    p.t(X + 24, y + 26, "i", 12, c["themefg"], "middle", bold=True)
    p.t(X + 44, y + 26, "No VPN is on. Downloads use your own connection.", 12.5, c["text"], maxw=PW - 56)
    p.g("close", X + PW - 26, y + 46, c["dim"], 0.7)
    p.t(X + 44, y + 49, "VPN settings", 13, c["acc"], bold=True)
    p.l(X + 44, y + 53, X + 44 + tw("VPN settings", 13) + 4, y + 53, c["acc"], 1)
    p.l(X, y + h, X + PW, y + h, c["line"], 0.8)
    return y + h


SELALL = 48   # the Select all row over the list (Downloads: always there, 2026-12-18; Trash)


def select_all_row(p, X, y, state, cx=32, tx=60):
    """Select all (Gmail's "Select all" over its list, Samsung One UI's "All" box over the rows' boxes, in the same
    column, with its word): empty when none, a dash when some, ticked when all, then it reads Deselect all. The
    whole row is the touch target. Downloads passes its rows' circle column (cx=CK_X), the Trash its icon column."""
    c = p.c
    p.r(X, y, PW, SELALL, c["bg"])
    if state == "none":
        p.circ(X + cx, y + SELALL / 2, 13, stroke=c["dim"])
    else:
        p.circ(X + cx, y + SELALL / 2, 14, c["acc"])
        p.g("check" if state == "all" else "minus", X + cx, y + SELALL / 2, on_acc(p), 0.9 if state == "all" else 0.8)
    p.t(X + tx, y + SELALL / 2 + 5, "Deselect all" if state == "all" else "Select all", 15, bold=True)
    p.l(X, y + SELALL, X + PW, y + SELALL, c["line"], 0.8)
    return y + SELALL


def main_list(p, X, Y, rows=ROWS, badges=True, chip_rows=None, banner=False, checked=(), above=56,
              select_all="none", pressed=None):
    """The Downloads tab's middle: the filter chips under its title, then the list down to the bottom block."""
    c = p.c
    y = Y + SB + TITLE
    p.r(X, y, PW, 48, c["bg"])
    chips(p, X, y + 8, counts(chip_rows or rows), 0)
    if badges:
        p.badge(X + PW - 14, y + 6, 4)
    y += 50
    p.l(X, y, X + PW, y, c["line"], 0.8)
    if banner:
        y = vpn_banner(p, X, y)
    if select_all and rows:   # always over the list, pinned under the chips (and the VPN note); not over an empty one
        y = select_all_row(p, X, y, select_all, cx=CK_X, tx=NX)
    return list_rows(p, X, y, rows, checked=checked, bottom=Y + PH - NAV - (0 if MODE == "pushed" else EROW) - above,
                     pressed=pressed)


def tooltip(p, x_right, y_bottom, lines, point=None):
    """A long-press tooltip (plain, P5): drawn above its button, right edge at x_right; point = the x of a small
    pointer under it, aimed at its button."""
    c = p.c
    w = max(tw(s, 12.5) for s in lines) + 24
    h = 14 + 18 * len(lines)
    x, y = x_right - w, y_bottom - h
    p.r(x, y, w, h, c["tip"], rx=6)
    if point is not None:
        px_ = min(max(point, x + 12), x + w - 12)
        p.path(f"M{px_-7},{y+h} L{px_+7},{y+h} L{px_},{y+h+7} Z", c["tip"])
    for i, s in enumerate(lines):
        p.t(x + 12, y + 24 + 18 * i, s, 12.5, c["tiptext"], bold=(i == 0))


def scrim(p, X, Y):
    p.r(X, Y, PW, PH, p.c["scrim"], rx=24)


def sheet_top(p, X, y, title=None):
    c = p.c
    p.r(X, y, PW, p._phone_bottom - y, c["sheet"], rx=24)
    p.r(X + PW / 2 - 16, y + 10, 32, 4, c["faint"], rx=2)
    if title:
        p.t(X + 20, y + 46, title, 19, bold=True)
    return y + 64


def field(p, x, y, w, label, value, h=52, trailing=None, dim_value=False, bg=None):
    c = p.c
    p.r(x, y, w, h, c["field"], c["line"], rx=8)
    p.r(x + 10, y - 7, tw(label, 11.5) + 8, 12, bg or c["sheet"])
    p.t(x + 14, y + 3, label, 11.5, c["dim"])
    p.t(x + 14, y + h / 2 + 6, value, 14.5, c["faint"] if dim_value else c["text"],
        maxw=w - (60 if trailing else 24))
    if trailing:
        p.g(trailing, x + w - 26, y + h / 2, c["text"], 0.9)


def button(p, x, y, label, kind="tonal", w=None, h=40, dim=False):
    c = p.c
    w = w or tw(label, 14) + 36
    col = c["off"] if dim else c["text"]
    if kind == "filled":
        p.r(x, y, w, h, c["acc"], rx=h / 2)
        p.t(x + w / 2, y + h / 2 + 5, label, 14, "#ffffff", "middle", bold=True)
    elif kind == "outlined":
        p.r(x, y, w, h, stroke=c["line"], rx=h / 2, sw=1.2)
        p.t(x + w / 2, y + h / 2 + 5, label, 14, col, "middle", bold=True)
    elif kind == "text":
        p.t(x + w / 2, y + h / 2 + 5, label, 14, col, "middle", bold=True)
    else:
        p.r(x, y, w, h, c["btn"], rx=h / 2)
        p.t(x + w / 2, y + h / 2 + 5, label, 14, col, "middle", bold=True)
    return w


def dialog(p, X, Y, title, lines=(), options=(), buttons=(), icon=False):
    """A dialog near the top (convention 13) that ends at its last line. options = [(label, sub, on)];
    buttons = [(label, kind)], the default one filled."""
    c = p.c
    dx, dw = X + 24, PW - 48
    dy = Y + SB + HDR + 20
    # measure first, then draw
    subs = [wrap(o[1], 12, dw - 70) for o in options]
    tl = wrap(title, 18, (dw - 48) / 1.1)          # a long title wraps, never cut
    lines = [w for ln in lines for w in wrap(ln, 14, dw - 48)]
    h = 24 + (64 if icon else 0) + 30 + 24 * (len(tl) - 1) + 20 * len(lines) + (8 if options else 0) + \
        sum(40 + 16 * len(sl) for sl in subs) + 16 + 40 + 20
    p.r(dx, dy, dw, h, c["sheet"], rx=24)
    y = dy + 24
    if icon:
        app_icon(p, X + PW / 2, y + 24, 48)
        y += 64
    for j, ln in enumerate(tl):
        p.t(dx + 24, y + 20 + 24 * j, ln, 18, bold=True)
    y += 30 + 24 * (len(tl) - 1)
    for ln in lines:
        p.t(dx + 24, y + 16, ln, 14, c["dim"], maxw=dw - 48)
        y += 20
    if options:
        y += 8
    for (lab, sub, on), sl in zip(options, subs):
        p.circ(dx + 34, y + 20, 9, stroke=c["acc"] if on else c["dim"], sw=2)
        if on:
            p.circ(dx + 34, y + 20, 5, c["acc"])
        p.t(dx + 54, y + 24, lab, 14.5, maxw=dw - 70)
        for j, ln in enumerate(sl):
            p.t(dx + 54, y + 43 + 16 * j, ln, 12, c["dim"])
        y += 40 + 16 * len(sl)
    y += 16
    bx = dx + dw - 20
    for lab, kind in reversed(buttons):
        w = tw(lab, 14) + 36
        bx -= w
        button(p, bx, y, lab, kind, w=w)
        bx -= 8
    return dy, dy + h


def new_pic(c, n=1, extra_h=0):
    return Pic(px(n - 1) + PW + 30, PH + 90 + extra_h, c)


def px(i):
    return 30 + i * (PW + 60)


PY = 30


def save(p, name):
    frames(p)
    p.o.extend(p.late)
    if p.c["name"] == "dark" and not name.endswith("-dark"):
        name += "-dark"
    with open(os.path.join(OUT, name + ".svg"), "w") as f:
        f.write(p.svg())


def cap(c, s):
    return s + (", dark" if c["name"] == "dark" else "")


# --------------------------------------------------------------------------------------------------------
# the screens

def main_screen(c):
    p = new_pic(c, 1)
    X, Y = px(0), PY
    phone(p, X, Y, f"Downloads, the home, {c['name']}")
    o = downloads_tab(p, X, Y)
    gesture_bar(p, X, Y)
    cx, cy = o["cx"], o["cy"]
    p.nb(X + 160, Y + SB + 15, 1)
    p.nb(X + PW - 18, Y + SB + TITLE + 4, 2)
    yr = Y + SB + TITLE + 50
    p.nb(X + 150, yr + 14, 34)
    p.nb(X + 12, yr + SELALL + 14, 3)
    p.nb(p.search_at[0] - 14, p.search_at[1] - 16, 19)
    p.nb(cx[0] + 16, cy - 16, 4)
    p.nb(cx[1] + 16, cy - 16, 33)
    p.nb(cx[2] + 16, cy - 16, 4)
    p.nb(cx[3] + 16, cy - 16, 24)
    p.nb(cx[4] + 16, cy - 16, 6)
    save(p, f"main-{c['name']}")


def vpn(c):
    """The Downloads tab with the VPN note under the chips."""
    p = new_pic(c, 1)
    X, Y = px(0), PY
    phone(p, X, Y, cap(c, "No VPN is on: the note under the chips"))
    downloads_tab(p, X, Y, badges=False, banner=True)
    gesture_bar(p, X, Y)
    yb = Y + SB + TITLE + 50
    p.badge(X + 10, yb + 6, 46)
    save(p, "vpn")


def main_end(c):
    """The list scrolled to its end; the queue stopped with Start queue's tooltip; + New download's tooltip."""
    p = new_pic(c, 3)
    Y = PY
    for i in range(3):
        X = px(i)
        phone(p, X, Y, cap(c, ("The list scrolled to its end", "Queue stopped; long press on Start queue",
                               "Long press on + New download")[i]))
        top = Y + SB + TITLE + 50 + SELALL   # the Select all row stays pinned under the chips; the list scrolls
        yf = Y + PH - NAV - EROW
        tops = rows_top(ROWS)
        scroll = top + tops[-1] + 8 - yf
        first = max(k for k in range(len(ROWS)) if tops[k] <= scroll)
        list_rows(p, X, top - scroll + tops[first], ROWS[first:], bottom=yf)
        p.r(X, Y + SB, PW, top - Y - SB, c["bg"])
        status_bar(p, X, Y, notif=True)
        stopped = i == 1
        qx, qy = downloads_title(p, X, Y, f"2 active · {SPEED:.1f} MB/s · Queue stopped" if stopped
                                 else FOOTER, "qstart" if stopped else "qstop")
        chips(p, X, Y + SB + TITLE + 8, counts(ROWS), 0)
        p.l(X, top - SELALL, X + PW, top - SELALL, c["line"], 0.8)
        select_all_row(p, X, top - SELALL, "none", cx=CK_X, tx=NX)
        p.r(X + PW - 5, yf - 96, 3, 80, c["faint"], rx=1.5)     # scroll indicator, at its end
        o = downloads_tab_bottom(p, X, Y)
        cx, cy = o["cx"], o["cy"]
        if stopped:
            tip_at(p, X, cx[1], cy - 24, ["Start queue", "download waiting items one after another"])
            p.badge(cx[1] + 16, cy - 16, 38)
        elif i == 2:
            tip_at(p, X, cx[0], cy - 24, ["New download", "add a link to download"])
            p.badge(cx[0] + 16, cy - 16, 8)
        gesture_bar(p, X, Y)
    save(p, "main-end")


def main_empty(c):
    p = new_pic(c, 1)
    X, Y = px(0), PY
    phone(p, X, Y, cap(c, "Downloads, empty; no page open"))
    status_bar(p, X, Y)
    qx, qy = downloads_title(p, X, Y, "Nothing downloading · Queue stopped", "qstart", search_dim=True)
    p.badge(X + 160, Y + SB + 15, 9)
    y = Y + SB + TITLE
    chips(p, X, y + 8, [(l, 0) for l, _ in counts(ROWS)], 0)
    p.l(X, y + 50, X + PW, y + 50, c["line"], 0.8)
    cy = Y + 300
    p.r(X + PW / 2 - 28, cy - 40, 56, 56, stroke=c["faint"], rx=14, sw=1.6)
    p.g("plus", X + PW / 2, cy - 12, c["faint"], 1.1)
    p.t(X + PW / 2, cy + 46, "No downloads yet", 17, c["text"], "middle", bold=True)
    p.t(X + PW / 2, cy + 74, "Tap + to add a link, the globe to find", 14, c["dim"], "middle")
    p.t(X + PW / 2, cy + 94, "files on a page, or share a link", 14, c["dim"], "middle")
    p.t(X + PW / 2, cy + 114, "from another app.", 14, c["dim"], "middle")
    p.badge(X + PW / 2 + 92, cy + 40, 12)
    o = downloads_tab_bottom(p, X, Y, tabs=0, back=False)
    p.nb(o["cx"][2] + 16, o["cy"] - 16, 4)
    gesture_bar(p, X, Y)
    save(p, "main-empty")


def search_field_on_keyboard(p, X, Y, text, hint="Search downloads"):
    """Typing in a tab's search field: it rides on the keyboard, the button row goes under it (as Edge's field)."""
    c = p.c
    ky = keyboard(p, X, Y)
    fy = ky - 8 - EPILL
    p.r(X, fy - 8, PW, EPILL + 16, c["hdr"])
    p.l(X, fy - 8, X + PW, fy - 8, c["line"], 0.8)
    p.r(X + 8, fy, PW - 16, EPILL, c["field"], c["acc"], rx=24, sw=1.6)
    p.g("search", X + 32, fy + 24, c["dim"], 0.8)
    if text:
        p.t(X + 52, fy + 29, text, 14)
        cx = X + 52 + tw(text, 14) + 1
        p.g("close", X + PW - 36, fy + 24, c["dim"], 0.7)
    else:
        p.t(X + 52, fy + 29, hint, 14, c["faint"])
        cx = X + 51
    p.l(cx, fy + 14, cx, fy + 34, c["text"], 1.6)
    return fy - 8


def search_top(p, X, Y, text):
    """The top app bar turned into the search field (Files by Google, ADM, Chrome's History): ← closes it, ✕ clears."""
    c = p.c
    y0 = Y + SB
    p.r(X, y0, PW, TITLE, c["hdr"])
    p.g("arrow", X + 26, y0 + TITLE / 2, c["text"], 0.9)
    p.r(X + 48, y0 + TITLE / 2 - 20, PW - 60, 40, c["field"], c["acc"], rx=20, sw=1.6)
    p.t(X + 66, y0 + TITLE / 2 + 5, text, 14)
    cxk = X + 66 + tw(text, 14) + 1
    p.l(cxk, y0 + TITLE / 2 - 10, cxk, y0 + TITLE / 2 + 10, c["text"], 1.6)
    p.g("close", X + PW - 34, y0 + TITLE / 2, c["dim"], 0.7)


def search(c):
    p = new_pic(c, 2)
    X, Y = px(0), PY
    phone(p, X, Y, cap(c, "🔍 in the top app bar: the search field takes its place"))
    status_bar(p, X, Y, notif=True)
    found = [r for r in ROWS if "ubuntu" in r[1]]
    main_list(p, X, Y, rows=found, badges=False)   # the chips count the matches
    p.t(X + PW / 2, Y + SB + TITLE + 50 + rows_top(found)[-1] + 32, "2 of 12 downloads hold “ubuntu”", 12.5,
        c["faint"], "middle", italic=True)
    search_top(p, X, Y, "ubuntu")
    p.badge(X + PW - 14, Y + SB + 6, 32)
    keyboard(p, X, Y)
    gesture_bar(p, X, Y)
    search_nothing_large(p, px(1), Y)
    save(p, "search")


def wrap(s, size, width):
    """Splits s into lines no wider than width at size (tw's estimate)."""
    lines, line = [], ""
    for word in s.split(" "):
        test = f"{line} {word}".strip()
        if line and tw(test, size) > width:
            lines.append(line)
            line = word
        else:
            line = test
    return lines + [line]


def search_nothing_large(p, X, Y):
    """No download matches, at the largest text (font scale 2) with the keyboard up: the column starts under the chips
    and scrolls, so the result line is whole above the keyboard (bugs.d, H31); centred, it was cut to one line."""
    c = p.c
    phone(p, X, Y, cap(c, "No match, largest text: the column starts at the top"))
    status_bar(p, X, Y, notif=True)
    k = 2                                          # font scale 2
    y0 = Y + SB
    big = 52 + 24                                  # the top app bar grows with the text
    p.r(X, y0, PW, big, c["hdr"])
    p.g("arrow", X + 26, y0 + big / 2, c["text"], 0.9)
    p.r(X + 48, y0 + big / 2 - 28, PW - 60, 56, c["field"], c["acc"], rx=28, sw=1.6)
    p.t(X + 64, y0 + big / 2 + 9, "ubuntu 26", 14 * k, maxw=PW - 140)
    cxk = X + 64 + tw("ubuntu 26", 14 * k) + 4
    p.l(cxk, y0 + big / 2 - 16, cxk, y0 + big / 2 + 16, c["text"], 1.6)
    p.g("close", X + PW - 34, y0 + big / 2, c["dim"], 0.7)
    # The chips, as large: the row scrolls sideways.
    cy = y0 + big + 8
    x = X + 12
    for i, s in enumerate(("All  0", "Downloading  0", "Paused  0")):
        w = tw(s, 13 * k) + 28 + (12 if i == 0 else 0)
        p.r(x, cy, w, 52, c["chipsel"] if i == 0 else c["chip"], c["line"], rx=10)
        if i == 0:
            p.g("check", x + 16, cy + 26, c["text"], 0.9)
        p.t(x + (30 if i == 0 else 14), cy + 35, s, 13 * k, bold=i == 0)
        x += w + 8
    p.r(X + PW - 24, cy - 2, 24, 56, c["bg"], op=0.75)
    top = cy + 52 + 10
    p.l(X, top, X + PW, top, c["line"], 0.8)
    # The column: under the chips, not centred in what the keyboard leaves; it scrolls when taller than that space.
    y = top + 24 + 16 * k
    p.t(X + PW / 2, y, "Nothing here", 16 * k, anchor="middle", bold=True)
    y += 14 * k + 12
    p.t(X + PW / 2, y, "All downloads", 14 * k, c["dim"], "middle")
    y += 12 + 12.5 * k
    for line in wrap("0 of 12 downloads hold “ubuntu 26”", 12.5 * k, PW - 32):
        p.t(X + PW / 2, y, line, 12.5 * k, c["faint"], "middle", italic=True)
        y += 12.5 * k * 1.3
    p.badge(X + 14, top + 22, 32)
    keyboard(p, X, Y)
    gesture_bar(p, X, Y)


def keyboard(p, X, Y):
    """The phone's keyboard, open while typing (270 dp at the screen's foot)."""
    c = p.c
    ky = Y + PH - 270
    p.r(X, ky, PW, 270, c["kbd"])
    p.r(X, Y + PH - 24, PW, 24, c["kbd"], rx=24)
    for i, n in enumerate((10, 9, 9, 5)):
        kw = (PW - 12 - 6 * (n - 1)) / n if i < 3 else None
        x = X + 6 + (0 if i != 1 else 16)
        yy = ky + 12 + i * 54
        if i < 3:
            for j in range(n if i != 1 else n):
                ww = kw if i != 1 else (PW - 44 - 6 * (n - 1)) / n
                p.r(x, yy, ww, 44, c["key"], rx=6)
                x += ww + 6
        else:
            for ww in (52, 40, 132, 40, 52):
                p.r(x, yy, ww, 44, c["key"], rx=6)
                x += ww + 6
    p.t(X + PW / 2, Y + PH - 34, "keyboard", 12, c["faint"], "middle", italic=True)
    return Y + PH - 270


# 2026-12-08: Remove, Trash and Delete are three commands, side by side from the mildest; Share moves to More
# so that six slots stay (60 dp each on a 360 dp phone).
SEL_ITEMS_2 = [("play", "Resume", False), ("pause", "Pause", False), ("listremove", "Remove", False),
               ("trash", "Trash", False), ("emptytrash", "Delete", False), ("more", "More", False)]
SEL_ITEMS_FIN = [("play", "Resume", True), ("pause", "Pause", True), ("listremove", "Remove", False),
                 ("trash", "Trash", False), ("emptytrash", "Delete", False), ("more", "More", False)]
SEL_ITEMS_1 = SEL_ITEMS_2[:1] + [("pause", "Pause", True)] + SEL_ITEMS_2[2:]


def selection_screen(p, X, Y, checked, items, title, sel_all="some"):
    c = p.c
    status_bar(p, X, Y, c["chipsel"], notif=True)
    title_row(p, X, Y, title, lead="close", fill=c["chipsel"])
    main_list(p, X, Y, badges=False, checked=checked, above=58, select_all=sel_all)
    return action_bottom(p, X, Y, items, fill=c["chipsel"], mid="new")


def menu_rows(p, X, y, items, x0=None, x1=None):
    c = p.c
    x0 = X + 24 if x0 is None else x0
    x1 = X + PW - 30 if x1 is None else x1
    for it in items:
        if it is None:
            p.l(x0 - 4, y + 6, x1 + 10, y + 6, c["line"])
            y += 12
            continue
        lab, tr, dim = (it + (None, False))[:3] if isinstance(it, tuple) else (it, None, False)
        p.t(x0, y + 26, lab, 15, c["off"] if dim else c["text"], maxw=x1 - x0 - 10)
        if tr:
            p.g(tr, x1, y + 21, c["dim"], 0.8)
        y += 40
    return y


def menu_height(items):
    return sum(12 if it is None else 40 for it in items)


def selection(c):
    p = new_pic(c, 3)
    X, Y = px(0), PY
    phone(p, X, Y, cap(c, "Selection mode: tap an icon to select"))
    o = selection_screen(p, X, Y, {0, 3}, SEL_ITEMS_2, "2 selected")
    p.nb(X + 200, Y + SB + 18, 5)
    p.nb(X + 150, Y + SB + TITLE + 50 + 14, 31)
    p.nb(X + PW * 0.5, o["top"] + 6, 32)
    p.badge(X + PW - 30, o["top"] + 6, 11)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Select all ticked: it reads Deselect all"))
    selection_screen(p, X, Y, set(range(len(ROWS))), SEL_ITEMS_2, "12 selected", sel_all="all")
    p.nb(X + 170, Y + SB + TITLE + 50 + 14, 31)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "More: the rest of the context menu"))
    selection_screen(p, X, Y, {3}, SEL_ITEMS_1, "1 selected")
    scrim(p, X, Y)
    items = [("Open", None, True), ("Share", None, True), ("Rename…", None, True), ("Move to…", None, True), ("Description…",), None,
             ("Add mirror…",), ("Connections", "chev"), ("Restart",), None, ("Copy link",), ("Properties",)]
    sh = 64 + 8 + menu_height(items) + 8
    ys = sheet_top(p, X, Y + PH - INSET - sh)
    p.t(X + 20, ys - 18, "podcast-episode-212.mp3", 14, c["dim"], maxw=PW - 40)
    menu_rows(p, X, ys, items)
    p.badge(X + PW - 26, ys - 30, 11)
    gesture_bar(p, X, Y)
    save(p, "selection")


TASKS_MENU = [("Resume",), ("Pause", None, True), None, ("Start queue", None, True), ("Stop queue",), None,
              ("Stop all",), None, ("Add mirror…", None, True), ("Properties", None, True), None,
              ("Rename…", None, True), ("Move to…", None, True), ("Description…", None, True), None, ("Remove", "chev"), ("Move to trash", "chev"),
              ("Delete", "chev")]


DELETE_MENU = [("Selected…", None, True), None, ("All finished…",), ("All unfinished…",), ("All missing files…",),
               ("Entire list…",)]


def main_menu(c):
    p = new_pic(c, 3)
    Y = PY
    for i, (sub, capt) in enumerate(((None, "☰ on Downloads: new tabs, then every command"),
                                     (("Tasks", TASKS_MENU), "☰ ▸ Tasks (nothing selected)"),
                                     (("Remove", DELETE_MENU), "☰ ▸ Tasks ▸ Remove (Trash, Delete alike)"))):
        X = px(i)
        phone(p, X, Y, cap(c, capt))
        downloads_tab(p, X, Y, badges=False)
        scrim(p, X, Y)
        top = menu_sheet(p, X, Y, kind="app", sub=sub, badges=(i == 0))
        if i:
            p.badge(X + PW - 26, top + 30, 2)
        if i == 2:
            p.nb(X + PW - 56, top + 30, 32)
        gesture_bar(p, X, Y)
    save(p, "main-menu")


def add_sheet_body(p, X, ys, link, badges=True, origin=None):
    c = p.c
    x, w = X + 20, PW - 40
    y = ys + 8
    if origin:
        p.t(x + 2, ys + 2, origin, 12.5, c["dim"], maxw=w)
        y += 20
    field(p, x, y, w, "Link", link, trailing="paste")
    if badges:
        p.badge(X + PW - 12, y + 26, 14)
    y += 70
    p.t(x + 2, y + 18, "Mirrors", 14.5)
    p.t(x + 2, y + 37, "none · other servers with the same file", 12, c["dim"])
    button(p, X + PW - 20 - 84, y + 4, "+ Add", "outlined", w=84, h=36)
    if badges:
        p.badge(X + PW - 12, y + 6, 15)
    y += 60
    field(p, x, y, w, "Name", "ubuntu-24.04.2-desktop-amd64.iso")
    y += 70
    field(p, x, y, w, "Save to", "Download", trailing="folder")
    if badges:
        p.badge(X + PW - 12, y + 26, 16)
    y += 70
    p.t(x + 2, y + 24, "Connections", 14.5)
    sx = X + PW - 20 - 132
    p.r(sx, y + 2, 132, 36, stroke=c["line"], rx=18, sw=1.2)
    p.g("minus", sx + 22, y + 20, c["text"], 0.8)
    p.t(sx + 66, y + 25, "32", 15, anchor="middle", bold=True)
    p.g("plus", sx + 110, y + 20, c["text"], 0.7)
    y += 52
    p.t(x + 2, y + 18, "4.0 GB, resumable · 120 MB downloaded already", 12.5, c["dim"], maxw=w)
    if badges:
        p.badge(X + PW - 12, y + 12, 17)
    y += 34
    p.l(X, y, X + PW, y, c["line"])
    y += 12
    button(p, X + 12, y, "Cancel", "text", w=80)
    button(p, X + PW - 20 - 110 - 8 - 124, y, "Add to queue", "outlined", w=124)
    button(p, X + PW - 20 - 110, y, "Download", "filled", w=110)
    if badges:
        p.badge(X + PW - 12, y - 4, 18)
    return y + 40


ADD_BODY = 8 + 70 + 60 + 70 + 70 + 52 + 34 + 12 + 40     # what add_sheet_body draws below the title
ADD_TOP = PH - INSET - 64 - ADD_BODY                     # the sheet's top: it ends under its buttons


def add_sheet(c):
    p = new_pic(c, 1)
    X, Y = px(0), PY
    phone(p, X, Y, cap(c, "+ New download: a bottom sheet over the list"))
    downloads_tab(p, X, Y, badges=False)
    scrim(p, X, Y)
    ys = sheet_top(p, X, Y + ADD_TOP, "New download")
    p.badge(X + 180, Y + ADD_TOP + 34, 13)
    add_sheet_body(p, X, ys, "https://releases.example.org/24.04/ubuntu-24.04.2-desktop-amd64.iso")
    gesture_bar(p, X, Y)
    save(p, "add-sheet")


def add_links(c):
    p = new_pic(c, 1)
    X, Y = px(0), PY
    phone(p, X, Y, cap(c, "Add links: a shared page's files, ← back"))
    y = Y + SB + TITLE + 10
    field(p, X + 16, y + 6, PW - 32, "Filter", "", h=44, trailing="search", bg=c["bg"])
    y += 62
    p.t(X + 20, y + 18, "5 found · 3 checked", 13, c["dim"])
    p.t(X + PW - 20, y + 18, "Select all", 13.5, c["acc"], "end", bold=True)
    y += 30
    p.l(X, y, X + PW, y)
    items = [
        (True, "ubuntu-24.04.2-desktop-amd64.iso", "4.0 GB · Download", None),
        (True, "ubuntu-24.04.2-desktop-amd64.iso", "4.0 GB · mirror of the one above", None),
        (True, "ubuntu-24.04.2-live-server-amd64.iso", "2.6 GB · Download", None),
        (False, "ubuntu-24.04.2-netboot.tar.gz", "Offline (404 Not Found)", "red"),
        (False, "release-video.m3u8", "Stream · 1080p · 12 min", None),
    ]
    for ok, name, sub, col in items:
        checkbox(p, X + 20, y + 18, ok, "")
        p.t(X + 56, y + 26, name, 14.5, maxw=PW - 72)
        p.t(X + 56, y + 46, sub, 12.5, c["red"] if col else c["dim"], maxw=PW - 72)
        y += 60
        p.l(X + 56, y, X + PW, y, c["line"], 0.8)
    y += 8
    for lab, on in (("Treat as mirrors of one file", True), ("Audio only", False)):
        p.r(X + PW - 64, y + 6, 44, 24, c["acc"] if on else c["btn"], rx=12)
        p.circ(X + PW - 32 if on else X + PW - 52, y + 18, 9, "#ffffff")
        p.t(X + 20, y + 23, lab, 14)
        y += 38
    status_bar(p, X, Y)
    title_row(p, X, Y, "Add links", sub="from releases.example.org/24.04/")
    p.badge(X + 150, Y + SB + 8, 19)
    top = bottom(p, X, Y, 92)
    p.t(X + 16, top + 24, "3 links checked: 2 downloads, 1 with a mirror", 12.5, c["dim"])
    button(p, X + 12, top + 40, "Cancel", "text", w=80)
    button(p, X + PW - 16 - 110 - 8 - 124, top + 40, "Add to queue", "outlined", w=124)
    button(p, X + PW - 16 - 110, top + 40, "Download", "filled", w=110)
    o = button_row(p, X, Y, tabs=TABS_N + 1)
    p.nb(X + PW - 14, top + 6, 8)
    gesture_bar(p, X, Y)
    save(p, "add-links")


# Remove joins (2026-12-08); Copy link moves beside the link on Info, so six slots stay.
DETAIL_ACTIONS = [("pause", "Pause", False), ("retry", "Restart", False), ("share", "Share", True),
                  ("listremove", "Remove", False), ("trash", "Trash", False), ("emptytrash", "Delete", False)]


def detail_top(p, X, Y):
    """A download's own tab: its title row, the bar of segments and the figures; its commands go at the bottom."""
    c = p.c
    status_bar(p, X, Y, notif=True)
    title_row(p, X, Y, "ubuntu-24.04.2-desktop-amd64.iso", sub="Downloading")
    p.badge(X + PW - 24, Y + SB + 26, 20)
    y = Y + SB + TITLE + 16
    segbar(p, X + 16, y, PW - 32, 16, UBU, rx=4)
    y += 52
    p.t(X + 16, y, "47%", 26, bold=True)
    p.t(X + 84, y - 4, "1.9 GB of 4.0 GB", 14.5)
    p.t(X + 84, y + 15, "6.2 MB/s · 6 min left", 13.5, c["dim"])
    y += 30
    p.l(X, y, X + PW, y, c["line"], 0.8)
    return y


def tabs(p, X, y, names, sel):
    c = p.c
    w = PW / len(names)
    for i, n in enumerate(names):
        cx = X + w * i + w / 2
        p.t(cx, y + 26, n, 14, c["text"] if i == sel else c["dim"], "middle", bold=(i == sel))
        if i == sel:
            p.r(cx - tw(n, 14) / 2 - 4, y + 40, tw(n, 14) + 8, 3, c["text"], rx=1.5)
    p.l(X, y + 43, X + PW, y + 43, c["line"])
    p.badge(X + PW - 12, y + 6, 21)
    return y + 44


TABS = ["Info", "Connections", "Mirrors", "Options"]


def detail_bottom(p, X, Y):
    o = action_bottom(p, X, Y, DETAIL_ACTIONS, tabs=TABS_N + 1)
    p.badge(X + PW - 12, o["top"] + 6, 104)
    p.nb(X + PW * 0.58, o["top"] + 6, 32)
    return o


def detail(c):
    p = new_pic(c, 2)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "A download's screen ▸ Connections"))
    y = detail_top(p, X, Y)
    y = tabs(p, X, y, TABS, 1)
    p.t(X + 16, y + 30, "14 of 32 connections working", 14)
    p.r(X + PW - 104, y + 10, 40, 32, c["btn"], rx=10)
    p.g("minus", X + PW - 84, y + 26, c["text"], 0.7)
    p.r(X + PW - 56, y + 10, 40, 32, c["btn"], rx=10)
    p.g("plus", X + PW - 36, y + 26, c["text"], 0.7)
    p.badge(X + PW - 12, y + 12, 22)
    y += 52
    conns = [("releases.example.org", "Downloading · 512 KB/s", "0.95–1.22 GB", "acc"),
             ("mirror.example.net", "Downloading · 480 KB/s", "1.40–1.62 GB", "acc"),
             ("mirror.example.net", "Connecting", "2.11–2.30 GB", "wait"),
             ("releases.example.org", "Retrying in 5 s", "3.02–3.21 GB", "wait"),
             ("ftp.example.edu", "Downloading · 455 KB/s", "3.55–3.80 GB", "acc"),
             ("mirror.example.net", "Downloading · 430 KB/s", "3.80–3.95 GB", "acc"),
             ("ftp.example.edu", "Connecting", "3.95–4.00 GB", "wait")]
    for host, st, rng, col in conns:
        p.circ(X + 24, y + 26, 5, c[col])
        p.t(X + 40, y + 24, host, 14.5, maxw=180)
        p.t(X + PW - 16, y + 24, rng, 12.5, c["dim"], "end")
        p.t(X + 40, y + 44, st, 12.5, c["dim"])
        y += 58
        p.l(X + 40, y, X + PW, y, c["line"], 0.8)
    detail_bottom(p, X, Y)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "A download's screen ▸ Mirrors"))
    y = detail_top(p, X, Y)
    y = tabs(p, X, y, TABS, 2)
    srcs = [(True, "releases.example.org/…/ubuntu-24.04.2-desktop-amd64.iso", "Link · Working · 6 conn. · 2.8 MB/s",
             None, False),
            (True, "mirror.example.net/ubuntu/…/ubuntu-24.04.2-desktop-amd64.iso", "Working · 5 conn. · 2.4 MB/s",
             None, True),
            (True, "ftp.example.edu/pub/…/ubuntu-24.04.2-desktop-amd64.iso", "Slow · 3 conn. · 1.0 MB/s", None,
             False),
            (False, "old.example.com/iso/ubuntu-24.04.2-desktop-amd64.iso", "Different file", "red", False)]
    for on, url, st, col, picked in srcs:
        if picked:
            p.r(X, y, PW, 62, c["chipsel"])
        checkbox(p, X + 20, y + 18, on, "")
        p.t(X + 56, y + 26, url, 14, maxw=PW - 72)
        p.t(X + 56, y + 46, st, 12.5, c["red"] if col else c["dim"], maxw=PW - 72)
        y += 62
        p.l(X + 56, y, X + PW, y, c["line"], 0.8)
    y += 14
    bx = X + 16
    for lab in ("Make main link", "Remove"):
        bx += button(p, bx, y, lab, "outlined", h=36) + 8
    p.badge(bx - 12, y - 2, 37)
    button(p, X + 16, y + 46, "Add mirror…", "outlined", h=36)
    y += 46
    p.t(X + 16, y + 60, "Tap a source to pick it; its box turns it on or off.", 12, c["dim"])
    detail_bottom(p, X, Y)
    gesture_bar(p, X, Y)
    save(p, "detail")


def detail_info(c):
    p = new_pic(c, 2)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "A download's screen ▸ Info"))
    y = detail_top(p, X, Y)
    y = tabs(p, X, y, TABS, 0)
    rows = [("Link", "https://releases.example.org/24.04/ubuntu-…"), ("Folder", "Download"),
            ("Size", "4.0 GB, resumable"), ("Added · Finished", "Today 09:02 · —"),
            ("Checksum", "SHA-256 from the .sha256 file, at the end")]
    for lab, val in rows:
        p.t(X + 16, y + 24, lab, 12.5, c["dim"])
        p.t(X + 16, y + 44, val, 14.5, maxw=PW - (72 if lab == "Link" else 32))
        if lab == "Link":   # Copy link, an icon with its tooltip, as Description's pencil
            p.g("copy", X + PW - 32, y + 34, c["text"], 0.9)
            p.nb(X + PW - 14, y + 16, 32)
        y += 52
    p.badge(X + PW - 12, y - 40, 23)
    p.l(X + 16, y + 2, X + PW - 16, y + 2)
    p.t(X + 16, y + 26, "Description", 12.5, c["dim"])
    p.t(X + 16, y + 46, "For the lab laptops", 14.5)
    p.g("edit", X + PW - 32, y + 36, c["text"], 0.9)
    detail_bottom(p, X, Y)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "A download's screen ▸ Options"))
    y = detail_top(p, X, Y)
    y = tabs(p, X, y, TABS, 3)
    p.t(X + 16, y + 34, "Connections", 15)
    sx = X + PW - 16 - 132
    p.r(sx, y + 12, 132, 36, stroke=c["line"], rx=18, sw=1.2)
    p.g("minus", sx + 22, y + 30, c["text"], 0.8)
    p.t(sx + 66, y + 35, "32", 15, anchor="middle", bold=True)
    p.g("plus", sx + 110, y + 30, c["text"], 0.7)
    y += 60
    p.t(X + 16, y + 26, "Speed limit", 15)
    p.r(X + PW - 64, y + 12, 44, 24, c["btn"], rx=12)
    p.circ(X + PW - 52, y + 24, 9, "#ffffff")
    y += 46
    field(p, X + 16, y, 150, "Limit to", "500", dim_value=True, bg=c["bg"])
    field(p, X + 178, y, PW - 194, "Unit", "KB/s", trailing="down", dim_value=True, bg=c["bg"])
    y += 72
    p.t(X + 16, y + 20, "Checksum to verify at the end", 15)
    y += 34
    field(p, X + 16, y, PW - 32, "Algorithm", "SHA-256 (picked from the length)", trailing="down", bg=c["bg"])
    y += 66
    field(p, X + 16, y, PW - 32, "Expected value", "9f2c…41ab", trailing="paste", bg=c["bg"])
    detail_bottom(p, X, Y)
    gesture_bar(p, X, Y)
    save(p, "detail-info")


def plain_tab(p, X, Y, title, sub=None, tabs=TABS_N, fwd=False):
    """A tab with nothing of its own at the bottom: status bar, title row, and the button row alone."""
    status_bar(p, X, Y)
    title_row(p, X, Y, title, sub=sub)
    bottom(p, X, Y, 0)
    return button_row(p, X, Y, tabs=tabs, fwd=fwd)


def settings(c):
    p = new_pic(c, 3)
    Y = PY
    groups = [
        [("Language", "Follow the phone (English)"), ("Downloads", None), ("Save to", "Download"), ("Connections per download", "32"),
         ("Connections per server", "32"), ("Simultaneous downloads", "3"), ("Speed limit", "Off, all downloads"),
         ("Retries per source", "5"), ("When a file exists", "Ask"), ("Files", None),
         ("Look for checksum files", "sw1"), ("Keep the server's date", "sw0"), ("Show thumbnails", "sw1")],
        [("Notifications", None), ("When a download finishes", "sw1"),
         ("Check for a VPN", "swd1"), ("Streams", None), ("Video quality", "Highest"), ("Audio language", "The stream's own"),
         ("Subtitles", "None"), ("Scheduler", None), ("Start the queue at", "Off"), ("Stop the queue at", "Off"),
         ("Days", "Every day")],
        [("Servers", None),
         ("Server limits", "1 server limits connections"), ("Network", None),
         ("Only on Wi-Fi", "wifi0"), ("Browser", None), ("Search engine", "Google"),
         ("Text size", "100%, as the phone's"), ("Passwords", "Filled and saved by the phone's password manager"),
         ("Site permissions", "Answers for 2 sites"),
         ("HTTPS-Only mode", (False, "Loads sites only over a secure connection")),
         ("Clear browsing data", "Cookies, cache, open tabs…")],
    ]
    for i, g in enumerate(groups):
        X = px(i)
        phone(p, X, Y, cap(c, ("Settings: ← goes back where it came from", "Settings, scrolled", "Settings, scrolled further")[i]))
        y = Y + SB + TITLE + 4
        for lab, val in g:
            if val is None:
                p.t(X + 16, y + 26, lab, 13, c["acc"], bold=True)
                y += 36
                continue
            if isinstance(val, tuple) or val in ("swd1", "wifi0"):  # a switch with a line under its label
                on, desc = val if isinstance(val, tuple) else (val == "swd1", "Shows a note when no VPN is on"
                                                                if val == "swd1" else "Downloads wait while on mobile data")
                p.t(X + 16, y + 28, lab, 15)
                p.t(X + 16, y + 47, desc, 12, c["dim"], maxw=PW - 96)
                p.r(X + PW - 64, y + 20, 44, 24, c["acc"] if on else c["btn"], rx=12)
                p.circ(X + PW - 32 if on else X + PW - 52, y + 32, 9, "#ffffff")
                if not isinstance(val, tuple):
                    p.badge(X + PW - 74, y + 4, 46 if on else 25)
                y += 62
                continue
            if val.startswith("sw"):
                on = val == "sw1"
                p.t(X + 16, y + 30, lab, 15)
                p.r(X + PW - 64, y + 12, 44, 24, c["acc"] if on else c["btn"], rx=12)
                p.circ(X + PW - 32 if on else X + PW - 52, y + 24, 9, "#ffffff")
                y += 48
                continue
            p.t(X + 16, y + 24, lab, 15)
            p.t(X + 16, y + 43, val, 12.5, c["dim"])
            y += 53
        plain_tab(p, X, Y, "Settings")
        if i == 0:
            p.badge(X + PW - 14, Y + SB + TITLE + 18 + 53, 24)  # on Downloads, under Language
            p.nb(X + 160, Y + SB + 26, 10)
        gesture_bar(p, X, Y)
    save(p, "settings")


LANGS = [("Follow the phone", "The phone's language when the app has it: English now", True, False),
         ("English", "Built in", False, False), ("Español", "Built in", False, False),
         ("Deutsch", "Imported · 2 of 996 texts translated, the rest in English", False, True)]


def language(c):
    """Settings ▸ Language, a page of the Settings tab (layout.md, Settings, Language; built 2026-12-04)."""
    p = new_pic(c, 1)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Settings ▸ Language"))
    y = Y + SB + TITLE + 8
    for lab, sub, on, imported in LANGS:
        maxw = PW - 72 - (44 if imported else 0)
        lines = wrap(sub, 12.5, maxw)
        h = 34 + 18 * len(lines) + 12
        p.circ(X + 30, y + 24, 10, stroke=c["acc"] if on else c["dim"], sw=2)
        if on:
            p.circ(X + 30, y + 24, 5.5, c["acc"])
        p.t(X + 56, y + 29, lab, 15)
        for i, ln in enumerate(lines):
            p.t(X + 56, y + 48 + 18 * i, ln, 12.5, c["dim"])
        if imported:   # Remove, which asks first: the bin with an x, as Delete (not Trash's plain bin)
            p.g("emptytrash", X + PW - 30, y + h / 2, c["text"], 0.9)
        y += h + 6
    y += 8
    for i, ln in enumerate(wrap("To translate the app: Export English saves every text the app shows in a .json file. "
                                "Change only the texts to your language, 1:1, keeping each key and every {…} place, set "
                                "\"language.code\" and \"language.name\", then Import it here.", 12.5, PW - 32)):
        p.t(X + 16, y + 16 + 18 * i, ln, 12.5, c["dim"])
    status_bar(p, X, Y)
    title_row(p, X, Y, "Language", sub="Follow the phone (English)")
    action_bottom(p, X, Y, [("upload", "Export English", False), ("dl", "Import", False)])
    gesture_bar(p, X, Y)
    save(p, "language")


def browser_page(p, X, Y, notif=False):
    c = p.c
    status_bar(p, X, Y, notif=notif)
    y0 = Y + SB
    p.r(X, y0, PW, 56, c["hdr"])
    p.r(X + 14, y0 + 10, PW - 28, 36, c["bg"], c["line"], rx=18)
    p.t(X + 30, y0 + 33, "releases.example.org/24.04/", 13.5, c["dim"])
    y = y0 + 76
    for wv in (0.7, 0.9, 0.8, 0.5, 0.85, 0.6, 0.9, 0.75, 0.4):
        p.r(X + 20, y, (PW - 40) * wv, 12, c["surf"], rx=4)
        y += 26
    p.t(X + 20, y + 20, "a browser page (another app)", 12, c["faint"], italic=True)


def share(c):
    p = new_pic(c, 2)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "A browser's Share: the Sharesheet"))
    browser_page(p, X, Y)
    scrim(p, X, Y)
    sh = 64 + 30 + 104 + 3 * 40 + 16
    ys = sheet_top(p, X, Y + PH - INSET - sh)
    p.t(X + 20, ys - 20, "Sharing link", 15, bold=True)
    p.t(X + 20, ys + 2, "releases.example.org/24.04/", 12.5, c["dim"])
    y = ys + 30
    for i, lab in enumerate(["Herb's DM", "Messages", "Mail", "Notes"]):
        cx = X + 52 + i * 86
        if i == 0:
            app_icon(p, cx, y + 30, 52)
        else:
            p.circ(cx, y + 30, 26, c["surf"], c["line"])
        p.t(cx, y + 76, lab, 12.5, c["text"], "middle")
    p.badge(X + 82, y + 6, 29)
    y += 104
    p.l(X + 16, y, X + PW - 16, y)
    for lab in ("Copy", "Print", "Nearby Share"):
        y += 40
        p.t(X + 24, y, lab, 14, c["dim"])
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "…opens the page in a new tab of Herb's DM"))
    page_with_bar(p, X, Y)
    gesture_bar(p, X, Y)
    save(p, "share")


def notif_card(p, X, y, title, text, sub, bar=None, actions=(), lines=None):
    c = p.c
    h = 118 + (22 if bar else 0) + (len(lines) * 20 if lines else 0)
    p.r(X + 10, y, PW - 20, h, c["sheet"], rx=18)
    p.circ(X + 35, y + 23, 11, c["acc"])
    small_icon(p, X + 28, y + 16, 14, "#ffffff")
    p.t(X + 52, y + 28, sub, 12, c["dim"], maxw=PW - 90)
    p.t(X + 26, y + 56, title, 15, bold=True, maxw=PW - 52)
    p.t(X + 26, y + 76, text, 13, c["dim"], maxw=PW - 52)
    yy = y + 88
    if lines:
        for ln, right in lines:
            p.t(X + 26, yy + 8, ln, 13, maxw=PW - 100)
            p.t(X + PW - 26, yy + 8, right, 13, c["dim"], "end")
            yy += 20
    if bar:
        segbar(p, X + 26, yy, PW - 52, 6, bar, rx=3)
        yy += 22
    ax = X + 26
    for a in actions:
        p.t(ax, yy + 18, a, 14, c["acc"], bold=True)
        ax += tw(a, 14) + 28
    return y + h


def shade(p, X, Y):
    c = p.c
    p.r(X, Y, PW, PH, c["page"], rx=24)
    status_bar(p, X, Y, c["page"], notif=True)
    p.t(X + 22, Y + 70, "Tue, Dec 2", 15, c["dim"])
    return Y + 92


def notification(c):
    p = new_pic(c, 2)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Shade: one download running"))
    y = shade(p, X, Y)
    y = notif_card(p, X, y, "ubuntu-24.04.2-desktop-amd64.iso", "1.9 GB / 4.0 GB · 6 min left",
                   "Herb's DM · 6.2 MB/s", bar=UBU, actions=("Pause", "Stop all"))
    p.badge(X + PW - 18, Y + 96, 27)
    p.badge(X + 22, Y + 98, 39)
    y += 10
    y = notif_card(p, X, y, "Finished: photos-backup-november.zip", "2.4 GB · in Download", "Herb's DM · 09:14",
                   actions=("Open",))
    p.badge(X + PW - 18, y - 110, 28)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Shade: two running, folded into one"))
    y = shade(p, X, Y)
    y = notif_card(p, X, y, f"2 downloading · {PCT}%", f"{SPEED:.1f} MB/s · {LEFT} min left",
                   "Herb's DM · 2 waiting",
                   lines=[("ubuntu-24.04.2-desktop-amd64.iso", "47%"), ("Big Buck Bunny 1080p.mp4", "12%")],
                   bar=[(DONE / TOTAL, "acc"), (1 - DONE / TOTAL, "gap")], actions=("Pause all", "Stop queue"))
    p.badge(X + PW - 18, Y + 96, 27)
    p.t(X + 22, y + 24, f"{PCT}% = (1.9 GB + 84 MB) of (4.0 GB + 690 MB)", 12, c["faint"], italic=True)
    p.t(X + 22, y + 42, f"{LEFT} min: the one that finishes last", 12, c["faint"], italic=True)
    gesture_bar(p, X, Y)
    save(p, "notification")


def web_page(p, X, Y, pressed=False, dy=0, title="Ubuntu 24.04.2 LTS", sub="a web page in Herb's DM's own browser",
             button_text="Download 64-bit (4.0 GB)", video=True):
    c = p.c
    y = Y + SB + HDR + 24 + dy
    p.t(X + 20, y + 8, title, 20, bold=True, maxw=PW - 40)
    p.t(X + 20, y + 32, sub, 12, c["faint"], italic=True)
    y += 50
    for wv in (0.9, 0.8, 0.85, 0.5):
        p.r(X + 20, y, (PW - 40) * wv, 10, c["surf"], rx=4)
        y += 22
    y += 6
    p.r(X + 20, y, 220, 44, c["acc"] if pressed else c["btn"], rx=8)
    p.t(X + 130, y + 28, button_text, 14, "#ffffff" if pressed else c["text"], "middle", bold=True)
    y += 66
    if video:
        p.r(X + 20, y, PW - 40, 120, c["surf"], rx=8)
        p.g("play", X + PW / 2, y + 60, c["faint"], 1.4)
        p.t(X + 30, y + 112, "release video", 11, c["faint"], italic=True)
        y += 140
    for wv in (0.7, 0.9, 0.6, 0.8):
        p.r(X + 20, y, (PW - 40) * wv, 10, c["surf"], rx=4)
        y += 22


TRASHED = [("ZIP", "photos-backup-october.zip", "2.1 GB · from Download · deleted Nov 30"),
           ("MP4", "screen-recording-draft.mp4", "1.9 GB · from Download · deleted Nov 29"),
           ("TAR", "notes-backup.tar", "120 MB · from Backups · deleted Nov 20")]


def trash_screen(p, X, Y, picked):
    c = p.c
    # Select all as Downloads' selection [31]: a row under the title, over the files (2026-12-08); no icon in the bar.
    y = select_all_row(p, X, Y + SB + TITLE,
                       "all" if len(picked) == len(TRASHED) else "some" if picked else "none")
    for i, (ft, name, sub) in enumerate(TRASHED):
        on = i in picked
        names = wrapc(name, 15, PW - 76)   # wrapped like the list's names
        ex = NAME_GAP * (len(names) - 1)
        if on:
            p.r(X, y, PW, 76 + ex, c["chipsel"])
            p.circ(X + 32, y + 38 + ex / 2, 14, c["acc"])
            p.g("check", X + 32, y + 38 + ex / 2, on_acc(p), 0.9)
        else:
            p.ftile(X + 32, y + 36 + ex / 2, ft)
        for k, ln in enumerate(names):
            p.t(X + 60, y + 30 + NAME_GAP * k, ln, 15)
        p.t(X + 60, y + 52 + ex, sub, 12.5, c["dim"], maxw=PW - 76)
        y += 76 + ex
        p.l(X + 60, y, X + PW, y, c["line"], 0.8)
    p.t(X + 16, y + 34, "Files stay here until you delete them permanently", 12.5, c["faint"], italic=True)
    p.t(X + 16, y + 52, "or empty the trash. Restore puts a file back", 12.5, c["faint"], italic=True)
    p.t(X + 16, y + 70, "in its folder and its download back in the list.", 12.5, c["faint"], italic=True)
    status_bar(p, X, Y)
    title_row(p, X, Y, "Trash", sub="3 files · 4.1 GB")
    o = action_bottom(p, X, Y, [("restoretrash", "Restore", not picked), ("emptytrash", "Delete permanently", not picked),
                                ("deletesweep", "Empty trash", False)], tabs=TABS_N + 1)
    gesture_bar(p, X, Y)
    return o


def trash(c):
    """Herb's DM's own Trash (my decision, 2026-12-02, after File Manager+'s)."""
    p = new_pic(c, 2)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "☰ ▸ Trash: tap a file to pick it"))
    o = trash_screen(p, X, Y, {0})
    p.badge(X + PW - 24, Y + SB + 26, 40)
    p.nb(X + 150, Y + SB + TITLE + 14, 31)
    p.badge(X + PW - 14, o["top"] + 6, 104)
    X = px(1)
    phone(p, X, Y, cap(c, "Empty trash asks first"))
    trash_screen(p, X, Y, set())
    scrim(p, X, Y)
    dy, _ = dialog(p, X, Y, "Empty the trash?", ["3 files (4.1 GB) are deleted for good.", "This can't be undone."],
                   [], [("Cancel", "filled"), ("Empty trash", "text")])
    p.badge(X + PW - 30, dy + 6, 40)
    save(p, "trash")


def about(c):
    p = new_pic(c, 2)
    X, Y = px(0), PY
    phone(p, X, Y, cap(c, "☰ ▸ About Herb's Download Manager"))
    downloads_tab(p, X, Y, badges=False)
    scrim(p, X, Y)
    dx, dy, dw = X + 24, Y + SB + HDR + 20, PW - 48
    lines = [("Herb's Download Manager", 18, "text", True), (f"Version {VERSION}", 13, "dim", False),
             (f"core {VERSION}", 12, "faint", False), None,
             ("A download manager · Many connections ·", 13, "text", False), ("Mirrors · Streams", 13, "text", False),
             None, ("By dunkelherzmann", 13, "dim", False), None,
             ("The app's home:", 12, "dim", False),
             # The app breaks the link after its slash, as the phone draws it (ShotsTest en-about).
             ("github.com/dunkelherzmann/", 11.5, "acc", False), ("herbs-download-manager", 11.5, "acc", False), None,
             # The "as is" notice's short form (enhancements.md), then Licence: the full notice and LICENSE.
             ("Provided as is, without warranty. You're responsible", 11.5, "dim", False),
             ("for what you download and for using it lawfully;", 11.5, "dim", False),
             ("the author isn't responsible for misuse.", 11.5, "dim", False),
             ("Licence", 12, "acc", False)]
    h = 24 + 80 + 16 + sum(10 if ln is None else 22 for ln in lines) + 16 + 40 + 20
    p.r(dx, dy, dw, h, c["sheet"], rx=24)
    app_icon(p, X + PW / 2, dy + 24 + 40, 80)
    y = dy + 24 + 80 + 16
    for ln in lines:
        if ln is None:
            y += 10
            continue
        s, size, col, bold = ln
        p.t(X + PW / 2, y + 16, s, size, c[col], "middle", bold=bold, maxw=dw - 24)
        y += 22
    y += 16
    button(p, dx + dw - 24 - 72, y, "OK", "filled", w=72)
    p.badge(dx + dw - 6, dy + 6, 30)
    p.badge(X + PW / 2 + 46, dy + 30, 31)
    gesture_bar(p, X, Y)
    # Licence: the full notice in the app's language, then LICENSE word for word (English), scrolling; OK goes back.
    X = px(1)
    phone(p, X, Y, cap(c, "About ▸ Licence: the full notice and LICENSE"))
    downloads_tab(p, X, Y, badges=False)
    scrim(p, X, Y)
    dx, dy, dw = X + 24, Y + SB + HDR + 20, PW - 48
    body = [
            ("Herb's Download Manager is free software,", 'dim'),
            ('provided as is, without warranty of any', 'dim'),
            ('kind (MIT licence). You alone are', 'dim'),
            ('responsible for what you download with it', 'dim'),
            ('and how you use it: download only what you', 'dim'),
            ('have the right to, and follow the law and', 'dim'),
            ('the terms of the sites you use. The author', 'dim'),
            ('is not responsible for any unlawful use.', 'dim'),
            None,
            ('The MIT licence', 'bold'),
            None,
            ('MIT License', 'small'),
            None,
            ('Copyright (c) 2026 dunkelherzmann', 'small'),
            None,
            ('Permission is hereby granted, free of charge, to', 'small'),
            ('any person obtaining a copy of this software and', 'small'),
            ('associated documentation files (the "Software"),', 'small'),
            ('to deal in the Software without restriction,', 'small'),
            ('including without limitation the rights to use,', 'small'),
            ('copy, modify, merge, publish, distribute…', 'small'),
    ]
    h = 24 + 30 + sum(8 if ln is None else 20 for ln in body) + 16 + 40 + 20
    p.r(dx, dy, dw, h, c["sheet"], rx=24)
    y = dy + 24
    p.t(dx + 24, y + 20, "Licence", 18, bold=True)
    y += 34
    for ln in body:
        if ln is None:
            y += 8
            continue
        s, kind = ln
        if kind == "bold":
            p.t(dx + 24, y + 15, s, 13.5, bold=True, maxw=dw - 48)
        else:
            p.t(dx + 24, y + 15, s, 13 if kind == "dim" else 11.5, c["dim"], maxw=dw - 48)
        y += 20
    y += 16
    button(p, dx + dw - 24 - 72, y, "OK", "filled", w=72)
    gesture_bar(p, X, Y)
    save(p, "about")


# 2026-12-08: "distinct options ... remove (remove from list), trash (send to bin) and delete (delete
# permanently)". Each asks first: Cancel, the filled default, on the left; the action a text button on the right.
QUESTIONS = [
    ("Remove", "Remove 2 downloads from the list?", ["Their files stay in Download."], "Remove",
     "2 removed from the list", "Undo"),
    ("Trash", "Move 2 downloads to the trash?", ["Their files go to the trash (☰ ▸ Trash), where you can restore them."],
     "Move to trash", "2 moved to the trash", "Undo"),
    ("Delete", "Delete 2 downloads permanently?", ["Their files are erased from the phone. This can't be undone."],
     "Delete", "2 deleted", None),
]


def delete(c):
    """The three questions, side by side: Remove, Trash, Delete (each from selection mode, the row's menu, a
    download's screen or ☰ ▸ Tasks)."""
    p = new_pic(c, 3)
    Y = PY
    for i, (cmd, title, lines, act, _, _) in enumerate(QUESTIONS):
        X = px(i)
        phone(p, X, Y, cap(c, f"{cmd}: its own question"))
        selection_screen(p, X, Y, {0, 3}, SEL_ITEMS_2, "2 selected")
        scrim(p, X, Y)
        dy, _ = dialog(p, X, Y, title, lines, [], [("Cancel", "filled"), (act, "text")])
        p.nb(X + PW - 30, dy + 6, 32)
        gesture_bar(p, X, Y)
    save(p, "delete")


def delete_done(c):
    """After each answer: a note, with Undo for Remove and Trash; deleted permanently has none."""
    p = new_pic(c, 3)
    Y = PY
    left = [r for i, r in enumerate(ROWS) if i not in (0, 3)]
    status = "1 active · 3.1 MB/s · 2 waiting"
    for i, (cmd, _, _, _, note, undo) in enumerate(QUESTIONS):
        X = px(i)
        phone(p, X, Y, cap(c, f"…{cmd}: " + ("a note with Undo" if undo else "a note, no Undo")))
        o = downloads_tab(p, X, Y, rows=left, badges=False, note=(note, undo), status=status)
        p.nb(X + PW - 14, o["note"] - 4, 14)
        gesture_bar(p, X, Y)
    save(p, "delete-done")


def quit_question(c):
    p = new_pic(c, 1)
    X, Y = px(0), PY
    phone(p, X, Y, cap(c, "☰ ▸ Exit while downloads run"))
    downloads_tab(p, X, Y, badges=False)
    scrim(p, X, Y)
    dy, _ = dialog(p, X, Y, "Exit while downloads run?",
                   ["They pause, and go on the next time", "you open Herb's DM."], [],
                   [("Cancel", "filled"), ("Exit", "text")])
    p.badge(X + PW - 30, dy + 6, 34)
    gesture_bar(p, X, Y)
    save(p, "quit")


def icon_sheet(c):
    """The Android app icon from the desktop's: adaptive layers, the masks, the themed layer and the small icon."""
    W, H = 1180, 700
    p = Pic(W, H, c)
    k = 2                                       # px per dp in the big drawings
    s = 52 / 600 * k                            # the logo: 52 dp tall
    p.t(40, 44, "Herb's DM on Android: the app icon, from the desktop's icon/icon.svg", 20, bold=True)

    def layer(x, y, label, draw):
        p.r(x, y, 108 * k, 108 * k, c["bg"], c["line"])
        for i in range(1, 9):                   # a 12 dp grid
            p.l(x + i * 12 * k, y, x + i * 12 * k, y + 108 * k, c["line"], 0.5)
            p.l(x, y + i * 12 * k, x + 108 * k, y + i * 12 * k, c["line"], 0.5)
        draw(x + 54 * k, y + 54 * k)
        p.circ(x + 54 * k, y + 54 * k, 33 * k, stroke=c["badge"], sw=1.4, dash=True)
        p.r(x + 18 * k, y + 18 * k, 72 * k, 72 * k, stroke=c["dim"], sw=1, dash=True)
        p.t(x + 54 * k, y + 108 * k + 22, label, 13, c["dim"], "middle")

    y0 = 80
    p.t(40, y0, "1  Adaptive icon: two layers, each 108 dp; the mask shows the inner 72 dp (grey square),", 14)
    p.t(40, y0 + 20, "   and never cuts into the 66 dp safe zone (orange circle). The logo is 52 dp tall.", 14)
    y1 = y0 + 44
    layer(40, y1, "Background layer: the tile's blue",
          lambda cx, cy: p.r(cx - 54 * k, cy - 54 * k, 108 * k, 108 * k, "url(#hi-bg)"))
    layer(300, y1, "Foreground layer: drive and arrow", lambda cx, cy: glyph(p, cx, cy, s))
    p.t(600, y1 + 14, "As the phone masks it (72 dp shown at 96 px):", 13, c["dim"])
    for i, (shape, lab) in enumerate((("circle", "circle"), ("squircle", "squircle"), ("rsquare", "rounded square"))):
        cx = 650 + i * 130
        app_icon(p, cx, y1 + 90, 96, shape)
        p.t(cx, y1 + 160, lab, 13, c["dim"], "middle")
    p.t(600, y1 + 196, "Home screen, 48 dp at 1:1 →", 13, c["dim"])
    p.r(780, y1 + 172, 310, 72, c["surf"], rx=12)
    for i in range(4):
        cx = 812 + i * 76
        if i == 1:
            app_icon(p, cx, y1 + 198, 48)
            p.t(cx, y1 + 236, "Herb's DM", 11, c["text"], "middle")
        else:
            p.circ(cx, y1 + 198, 24, c["btn"])
    p.badge(40, y1, 31)

    y2 = y1 + 108 * k + 56
    p.t(40, y2, "2  Themed icon (Android 13 and later): one-colour layer; the phone tints it from the wallpaper.", 14)
    y2 += 24
    layer(40, y2, "Monochrome layer (alpha only)",
          lambda cx, cy: glyph(p, cx, cy, s, mono=c["text"], gap=c["bg"]))
    p.t(300, y2 + 14, "Tinted, as the phone shows it:", 13, c["dim"])
    for i, (bg, fg, lab) in enumerate(((LIGHT["themebg"], LIGHT["themefg"], "light theme"),
                                       (DARK["themebg"], DARK["themefg"], "dark theme"))):
        cx = 350 + i * 130
        app_icon(p, cx, y2 + 90, 96, "circle", themed=(bg, fg))
        p.t(cx, y2 + 160, lab, 13, c["dim"], "middle")
    p.badge(40, y2, 31)

    # the notification's small icon
    x3 = 640
    p.t(x3, y2 - 24, "3  Notification small icon: one colour, alpha only (Android tints it white).", 14)
    gx, gy, gk = x3, y2, 8
    p.r(gx, gy, 24 * gk, 24 * gk, c["bg"], c["line"])
    for i in range(1, 24):
        p.l(gx + i * gk, gy, gx + i * gk, gy + 24 * gk, c["line"], 0.4)
        p.l(gx, gy + i * gk, gx + 24 * gk, gy + i * gk, c["line"], 0.4)
    p.r(gx + 2 * gk, gy + 2 * gk, 20 * gk, 20 * gk, stroke=c["badge"], sw=1, dash=True)
    small_icon(p, gx, gy, 24 * gk, c["text"])
    p.t(gx + 12 * gk, gy + 24 * gk + 22, "24 dp, drawn ×8", 13, c["dim"], "middle")
    sx = gx + 24 * gk + 40
    p.t(sx, gy + 14, "At 1:1:", 13, c["dim"])
    p.r(sx, gy + 26, 150, 28, c["hdr"], rx=6)
    p.t(sx + 10, gy + 45, "9:41", 12, c["text"], bold=True)
    small_icon(p, sx + 46, gy + 30, 20, c["text"])
    p.t(sx, gy + 84, "In the shade:", 13, c["dim"])
    p.circ(sx + 14, gy + 108, 11, c["acc"])
    small_icon(p, sx + 7, gy + 101, 14, "#ffffff")
    p.t(sx + 32, gy + 113, "Herb's DM", 12, c["dim"])
    p.t(sx, gy + 150, "At launcher size, 48 dp:", 13, c["dim"])
    small_icon(p, sx, gy + 160, 48, c["text"])
    p.badge(x3, y2, 39)
    p.o.extend(p.late)
    name = "icon" + ("-dark" if c["name"] == "dark" else "")
    with open(os.path.join(OUT, name + ".svg"), "w") as f:
        f.write(p.svg())


# --------------------------------------------------------------------------------------------------------
# the browser's History, Favorites and Incognito (my request, 2026-12-02: "It should act as a browser")

HISTORY = [("Today", [("U", "Ubuntu 24.04.2 LTS", "releases.example.org · 09:32"),
                      ("U", "Download Ubuntu Desktop", "ubuntu.com · 09:30"),
                      ("G", "ubuntu 24.04 iso", "google.com · 08:12")]),
           ("Yesterday", [("A", "Big Buck Bunny", "archive.org · 21:05"),
                          ("B", "Blender 4.3", "blender.org · 20:48")]),
           ("Monday, November 30", [("M", "Release notes podcast", "media.example.org · 09:12"),
                                    ("D", "Debian 13 installer images", "debian.org · 08:55")])]

FAVORITES = [("U", "Ubuntu releases", "releases.ubuntu.com"), ("D", "Debian downloads", "debian.org/distrib"),
             ("A", "Internet Archive", "archive.org"), ("B", "Blender downloads", "blender.org/download"),
             ("M", "Release notes podcast", "media.example.org"), ("W", "Wikipedia", "en.m.wikipedia.org")]


def site_tile(p, cx, cy, letter):
    """The site's own small icon when it has one; a letter tile stands in for it here."""
    c = p.c
    p.r(cx - 14, cy - 14, 28, 28, c["btn"], rx=8)
    p.t(cx, cy + 5, letter, 13, c["dim"], "middle", bold=True)


def page_row(p, X, y, letter, title, sub, trail, h=64):
    c = p.c
    site_tile(p, X + 32, y + h / 2, letter)
    p.t(X + 60, y + 27, title, 15, maxw=PW - 120)
    p.t(X + 60, y + 47, sub, 12.5, c["dim"], maxw=PW - 120)
    if trail:
        p.g(trail, X + PW - 30, y + h / 2, c["dim"], 0.75 if trail == "close" else 0.8)
    return y + h


def note_bar(p, X, y_bottom, text, action=None):
    """A short note (snackbar) for a few seconds after an action, with its way back."""
    c = p.c
    x, w, h = X + 12, PW - 24, 48
    y = y_bottom - h
    p.r(x, y, w, h, c["tip"], rx=8)
    p.t(x + 16, y + 30, text, 14, c["tiptext"], maxw=w - (90 if action else 32))
    if action:
        p.t(x + w - 16, y + 30, action, 14, c["acc"] if c["name"] == "dark" else "#9cc0ff", "end", bold=True)
    return y


def history_list(p, X, y, groups, trail="close"):
    c = p.c
    for day, rows in groups:
        p.t(X + 16, y + 26, day, 13, c["acc"], bold=True)
        y += 36
        for letter, title, sub in rows:
            y = page_row(p, X, y, letter, title, sub, trail)
    return y


def title_row(p, X, Y, title, sub=None, lead="arrow", fill=None, fg=None, right=0, home=False):
    """The top app bar. A pushed screen (Android's own top app bar, as Files by Google, File Manager+ and every
    browser's History and Settings): ← Navigate up and its title; it has no bottom button row (MODE "pushed").
    Selection mode: ✕ and the count. The Downloads home: its title alone, no ←."""
    global MODE
    c = p.c
    y0 = Y + SB
    if home:
        lead = None
        MODE = "home"
    else:
        MODE = "pushed"
    p.r(X, y0, PW, TITLE, fill or c["hdr"])
    tx = X + 20
    if lead:   # ← (back to the screen it came from), or selection mode's ✕ (leave selection)
        p.g(lead, X + 26, y0 + TITLE / 2, fg or c["text"], 0.9)
        tx = X + 56
    maxw = X + PW - 16 - right - tx
    if sub:
        p.t(tx, y0 + 22, title, 17, fg, bold=True, maxw=maxw)
        p.t(tx, y0 + 41, sub, 12.5, c["dim"], maxw=maxw)
    else:
        p.t(tx, y0 + 34, title, 20, fg, bold=True, maxw=maxw)
    return y0 + TITLE


def bottom(p, X, Y, above, inc=False, fill=None):
    """The bottom block's ground: `above` dp of the tab's own things over the button row; returns its top."""
    c = p.c
    bar = c["inc"] if inc else c["hdr"]
    row_y = Y + PH - NAV - (0 if MODE == "pushed" else EROW)
    top = row_y - above
    if MODE == "pushed" and not above:   # a pushed screen with nothing at its foot: the content runs to the edge
        return top
    p.r(X, top, PW, Y + PH - top - 24, fill or bar)
    p.r(X, row_y, PW, Y + PH - row_y - 24, bar)
    p.r(X, Y + PH - 40, PW, 40, bar, rx=24)
    p.l(X, top, X + PW, top, c["line"], 0.8)
    return top


def button_row(p, X, Y, mid="dl", tabs=TABS_N, back=True, fwd=False, inc=False, tabs_on=False, queue="qstop"):
    """Edge's button row: five slots sharing the width (72 dp each on a 360 dp phone, Edge's 64 x 52 dp button centred
    in each), 24 dp icons, no labels. ‹ Back · › Forward · the middle (Downloads, or + New download on the Downloads
    tab) · the tab button with the count · ☰ [101]."""
    c = p.c
    fg = c["inctext"] if inc else c["text"]
    off = c["incoff"] if inc else c["off"]
    slot = PW / 5
    cx = [X + slot * i + slot / 2 for i in range(5)]
    if MODE == "pushed":   # a pushed screen has no button row: Back is ← at its top and Android's own Back
        row_y = Y + PH - NAV
        return dict(row=row_y, cx=cx, cy=row_y)
    row_y = Y + PH - NAV - EROW
    cy = row_y + EROW / 2
    if mid == "new":   # the Downloads home (2026-12-10; downloads-bar.png): five plain equal slots like a
        # page's, + New download · Start / Stop queue (▶ while stopped, ■ while running) · Browser · Tabs · ☰
        p.g("plus", cx[0], cy, fg, 0.85)
        p.g("qplay" if queue == "qstart" else "qsquare", cx[1], cy, fg)
        p.g("globe", cx[2], cy, fg, 0.95)
    else:
        p.g("back", cx[0], cy, fg if back else off, 0.9)
        p.g("fwd", cx[1], cy, fg if fwd else off, 0.9)
    if mid != "new":
        p.g("dl", cx[2], cy, fg, 0.95)
    if tabs_on:        # on the Tabs page the tab button is shown pressed
        p.r(cx[3] - 26, cy - 18, 52, 36, c["incpill"] if inc else c["chipsel"], rx=18)
    p.r(cx[3] - 11, cy - 11, 22, 22, stroke=fg, rx=5, sw=1.9)
    n = str(tabs) if tabs <= 99 else "∞"
    p.t(cx[3], cy + 4.5, n, 12 if len(n) < 2 else 10.5, fg, "middle", bold=True)
    p.g("menu", cx[4], cy, fg)
    return dict(row=row_y, cx=cx, cy=cy)


def downloads_title(p, X, Y, status=FOOTER, queue="qstop", search_dim=False):
    """The Downloads tab's title row: "Downloads" over the status line [9], Search alone at its right end; Start / Stop
    queue is the bottom row's second slot (2026-12-10), drawn by the queue state given here."""
    c = p.c
    title_row(p, X, Y, "Downloads", sub=status, right=48, home=True)
    sx, sy = X + PW - 28, Y + SB + TITLE / 2
    p.g("search", sx, sy, c["off"] if search_dim else c["text"], 0.9)   # Search downloads (dimmed: nothing to search)
    p.search_at = (sx, sy)
    p.queue = queue
    return (sx, sy)


def downloads_tab_bottom(p, X, Y, note=None, tabs=TABS_N, back=True):
    """The Downloads tab's bottom: Search where Edge keeps its search field [32] beside the labelled Browse [41], then
    the button row with + New download in Edge's middle slot [8, 103]. A note with Undo floats above it."""
    c = p.c
    top = bottom(p, X, Y, 0)
    o = button_row(p, X, Y, mid="new", tabs=tabs, back=back, queue=getattr(p, "queue", "qstop"))
    o.update(top=top, fy=o["row"], browse=o["cx"][2])
    if note:
        o["note"] = note_bar(p, X, top - 8, *note)
    return o


def downloads_tab(p, X, Y, rows=ROWS, badges=True, banner=False, note=None, tabs=TABS_N, back=True,
                  status=FOOTER, queue="qstop", pressed=None):
    status_bar(p, X, Y, notif=True)
    q = downloads_title(p, X, Y, status, queue)
    main_list(p, X, Y, rows=rows, badges=badges, banner=banner, pressed=pressed)
    o = downloads_tab_bottom(p, X, Y, note, tabs, back)
    o["q"] = q
    return o


def action_bottom(p, X, Y, items, fill=None, tabs=TABS_N, back=True, mid="dl"):
    """A tab's own commands as icons over words, at the bottom over the button row, in thumb reach [104]."""
    c = p.c
    top = bottom(p, X, Y, 58, fill=fill)
    action_row(p, X, top, items, fill=fill or c["hdr"])
    o = button_row(p, X, Y, mid=mid, tabs=tabs, back=back)
    o["top"] = top
    return o


def field_bottom(p, X, Y, hint, btn=None, dim=False, tabs=TABS_N + 1):
    """A search field where Edge keeps its own, with the tab's one command beside it, over the button row."""
    c = p.c
    top = bottom(p, X, Y, 64)
    fy = top + 8
    bw = tw(btn[1], 14) * 1.15 + 64 if btn else 0
    p.r(X + 8, fy, PW - 16 - (bw + 8 if btn else 0), EPILL, c["field"], c["line"], rx=24)
    p.g("search", X + 30, fy + 24, c["off"] if dim else c["dim"], 0.8)
    p.t(X + 48, fy + 29, hint, 14, c["off"] if dim else c["faint"])
    if btn:
        bx = X + PW - 8 - bw
        p.r(bx, fy, bw, EPILL, c["btn"], rx=24)
        p.g(btn[0], bx + 26, fy + 24, c["off"] if dim else c["text"], 0.85)
        p.t(bx + 44, fy + 29, btn[1], 14, c["off"] if dim else c["text"], bold=True)
    o = button_row(p, X, Y, tabs=tabs)
    o.update(top=top, fy=fy)
    return o


def tip_at(p, X, cx, y_bottom, lines):
    """A tooltip centred over a button at cx, kept inside the screen."""
    w = max(tw(s, 12.5) for s in lines) + 24
    right = min(X + PW - 8, max(X + 8 + w, cx + w / 2))
    tooltip(p, right, y_bottom, lines)


def history_tab(p, X, Y, groups=HISTORY, sub="7 pages", dim=False):
    y = history_list(p, X, Y + SB + TITLE + 4, groups) if groups else None
    status_bar(p, X, Y)
    title_row(p, X, Y, "History", sub=sub, right=44)
    sx, sy = X + PW - 30, Y + SB + TITLE / 2   # Search history in the top app bar, as on Downloads (Chrome, Firefox)
    p.g("search", sx, sy, p.c["off"] if dim else p.c["text"], 0.9)
    top = bottom(p, X, Y, 58)
    action_row(p, X, top, [("sweep", "Clear history…", dim)], fill=p.c["hdr"])
    return dict(top=top, fy=top, end=y, search=(sx, sy))


def history(c):
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "☰ ▸ History: by day, ← back"))
    groups = [(d, [r for r in rows if r[1] != "Blender 4.3"]) for d, rows in HISTORY]
    o = history_tab(p, X, Y, groups, "6 pages")
    note_bar(p, X, o["top"] - 8, "“Blender 4.3” removed", "Undo")
    p.badge(X + 150, Y + SB + 14, 49)
    p.badge(X + PW - 30, Y + SB + TITLE + 4 + 36 + 10, 49)
    p.badge(X + PW - 14, o["top"] - 56, 53)
    p.badge(o["search"][0] - 16, o["search"][1] - 16, 49)
    p.badge(X + PW / 2 + 50, o["fy"] + 6, 50)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "🔍 Search history: the field takes the top bar"))
    found = [(d, [r for r in rows if "buntu" in r[1] or "buntu" in r[2]]) for d, rows in HISTORY]
    y = history_list(p, X, Y + SB + TITLE + 4, [g for g in found if g[1]])
    p.t(X + PW / 2, y + 30, "3 of 7 pages hold “ubuntu”", 12.5, c["faint"], "middle", italic=True)
    status_bar(p, X, Y)
    search_top(p, X, Y, "ubuntu")
    keyboard(p, X, Y)
    p.badge(X + PW - 14, Y + SB + 6, 49)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Clear history… asks how far back"))
    history_tab(p, X, Y)
    scrim(p, X, Y)
    dy, _ = dialog(p, X, Y, "Clear history?", ["Takes visited pages out of History.",
                                               "Favorites, downloads and site", "logins stay."],
                   [("Last hour", "2 pages", True), ("Today", "3 pages", False), ("Everything", "7 pages", False)],
                   [("Cancel", "filled"), ("Clear", "text")])
    p.badge(X + PW - 30, dy + 6, 50)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "History with nothing in it"))
    cy = Y + 300
    p.r(X + PW / 2 - 28, cy - 40, 56, 56, stroke=c["faint"], rx=14, sw=1.6)
    p.g("history", X + PW / 2, cy - 12, c["faint"], 1.2)
    p.t(X + PW / 2, cy + 46, "No pages yet", 17, c["text"], "middle", bold=True)
    p.t(X + PW / 2, cy + 74, "Pages you visit show here,", 14, c["dim"], "middle")
    p.t(X + PW / 2, cy + 94, "newest first. Incognito pages don't.", 14, c["dim"], "middle")
    p.badge(X + PW / 2 + 74, cy + 40, 49)
    history_tab(p, X, Y, [], "none yet", dim=True)
    gesture_bar(p, X, Y)
    save(p, "history")


def favorites_screen(p, X, Y, rows):
    y = Y + SB + TITLE + 4
    for letter, title, sub in rows:
        y = page_row(p, X, y, letter, title, sub, "edit")
    o = plain_tab(p, X, Y, "Favorites", sub=f"{len(rows)} pages" if rows else "none yet", tabs=TABS_N + 1)
    o["end"] = y
    o["top"] = o["row"]
    return o


def favorites(c):
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "☰ ▸ Favorites: tap to open, ✎ to edit"))
    o = favorites_screen(p, X, Y, FAVORITES)
    y = o["end"]
    p.t(X + 16, y + 34, "While browsing, ☰ ▸ Add to favorites keeps", 12.5, c["faint"], italic=True)
    p.t(X + 16, y + 52, "the page you're on here.", 12.5, c["faint"], italic=True)
    p.badge(X + PW - 24, Y + SB + 26, 51)
    p.badge(X + PW - 14, Y + SB + TITLE + 14, 51)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "✎ Edit favorite: rename or remove"))
    favorites_screen(p, X, Y, FAVORITES)
    scrim(p, X, Y)
    dx, dw = X + 24, PW - 48
    dy = Y + SB + HDR + 20
    h = 260
    p.r(dx, dy, dw, h, c["sheet"], rx=24)
    p.t(dx + 24, dy + 44, "Edit favorite", 18, bold=True)
    field(p, dx + 20, dy + 72, dw - 40, "Name", "Ubuntu releases", bg=c["sheet"])
    p.l(dx + 20 + 14 + tw("Ubuntu releases", 14.5) + 2, dy + 85, dx + 20 + 14 + tw("Ubuntu releases", 14.5) + 2,
        dy + 111, c["acc"], 1.6)
    p.t(dx + 24, dy + 152, "releases.ubuntu.com", 13, c["dim"], maxw=dw - 48)
    p.t(dx + 24, dy + 172, "The address of the page it opens", 12, c["faint"], maxw=dw - 48)
    by = dy + h - 60
    button(p, dx + 12, by, "Remove", "text", w=92)
    button(p, dx + dw - 20 - 80, by, "Save", "filled", w=80)
    button(p, dx + dw - 20 - 80 - 8 - 84, by, "Cancel", "text", w=84)
    p.badge(dx + dw - 6, dy + 6, 51)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Favorites with nothing in it"))
    favorites_screen(p, X, Y, [])
    cy = Y + 300
    p.r(X + PW / 2 - 28, cy - 40, 56, 56, stroke=c["faint"], rx=14, sw=1.6)
    p.g("star", X + PW / 2, cy - 12, c["faint"], 1.2)
    p.t(X + PW / 2, cy + 46, "No favorites yet", 17, c["text"], "middle", bold=True)
    p.t(X + PW / 2, cy + 74, "While browsing, choose", 14, c["dim"], "middle")
    p.t(X + PW / 2, cy + 94, "☰ ▸ Add to favorites to keep the page here.", 14, c["dim"], "middle")
    p.badge(X + PW / 2 + 90, cy + 40, 51)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "Remove: a note with Undo"))
    o = favorites_screen(p, X, Y, FAVORITES[1:])
    note_bar(p, X, o["top"] - 8, "“Ubuntu releases” removed", "Undo")
    p.badge(X + PW - 14, o["top"] - 56, 53)
    gesture_bar(p, X, Y)
    save(p, "favorites")


def browser_tooltips(c):
    """Long press on the icon-only buttons of History, Found on this page and Favorites [38]."""
    p = new_pic(c, 3)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "History: long press on ✕"))
    history_tab(p, X, Y)
    tooltip(p, X + PW - 50, Y + SB + TITLE + 4 + 36 + 32 + 25, ["Remove from history",
                                                                "take this page out (Undo brings it back)"])
    p.badge(X + 150, Y + SB + 14, 49)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Found on this page: long press on ✕"))
    page_with_bar(p, X, Y)
    scrim(p, X, Y)
    f = found_sheet(p, X, Y, badges=False)
    xx, xy = f["x"][0]
    tooltip(p, X + PW - 8, xy - 16, ["Remove from this list", "take “Ubuntu 24.04 release video” off this list"])
    p.badge(X + PW - 12, xy + 26, 106)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Favorites: long press on ✎"))
    favorites_screen(p, X, Y, FAVORITES)
    tooltip(p, X + PW - 50, Y + SB + TITLE + 4 + 32 + 25, ["Edit favorite", "rename this favorite or remove it"])
    p.badge(X + PW - 24, Y + SB + 26, 51)
    gesture_bar(p, X, Y)
    save(p, "browser-tooltips")


# --------------------------------------------------------------------------------------------------------
# tabs in the browser (tabs.png, tabs-more.png) [54–61]

ALL_TABS = [("U", "Ubuntu 24.04.2 LTS", "releases.example.org · 5 found", True),     # only web pages are tabs now
            ("A", "Big Buck Bunny", "archive.org · 2 found", True),
            ("G", "ubuntu 24.04 iso", "www.google.com", True)]


INC_TABS = [("V", "Video page", "videos.example.net · 1 found", True),
            ("F", "Forum thread", "forum.example.com", True)]


def tint(c):
    """The incognito tint for the bars, as browser_top draws them."""
    return dict(c, hdr=c["inc"], text=c["inctext"], dim=c["incdim"], frame=c["incdim"], off=c["incdim"],
                chipsel=c["incpill"])


def tab_icon(p, cx, cy, icon, col=None):
    c = p.c
    if isinstance(icon, tuple):
        kind, v = icon
        if kind == "g":
            p.r(cx - 14, cy - 14, 28, 28, c["btn"], rx=8)
            p.g(v, cx, cy, col or c["text"], 0.72)
        else:
            p.ftile(cx, cy, v)
    else:
        site_tile(p, cx, cy, icon)


def tab_row(p, X, y, icon, title, sub, current=False, incognito=False, closable=True, h=64):
    """One open tab: its kind's icon (a site's, Downloads', Settings'…), the title, a line, ✕ to close it [55, 57, 97]."""
    c = p.c
    if current:   # the tab in sight: a tinted card and a bar at its left
        p.r(X + 8, y + 3, PW - 16, h - 6, c["incpill"] if incognito else c["chipsel"], rx=12)
        p.r(X + 8, y + 14, 4, h - 28, c["inc"] if incognito else c["acc"], rx=2)
    col_t = c["inctext"] if current and incognito else c["text"]
    col_s = c["incdim"] if current and incognito else c["dim"]
    tab_icon(p, X + 36, y + h / 2, icon)
    p.t(X + 62, y + 27, title, 15, col_t, bold=current, maxw=PW - 124)
    p.t(X + 62, y + 47, sub, 12.5, col_s, maxw=PW - 124)
    if closable:
        p.g("close", X + PW - 34, y + h / 2, col_t if current else c["dim"], 0.75)
    return y + h


# --------------------------------------------------------------------------------------------------------
# Browse in Edge for Android's arrangement (2026-12-03: "rebase ... on Edge for Android, toolbar on the bottom").
# Measured from Edge 158.0.4370.33's own layouts (APK resources): the button row is 52 dp tall with five equal slots,
# each button 64 x 52 dp holding a 24 dp icon; the address bar is 48 dp tall, fully rounded, 8 dp from the edges;
# its text is 14 sp; sheets have a 32 x 4 dp handle 12 dp from their top.

HOST = "releases.example.org"
PAGE = -HDR          # web_page's offset: with no bar at the top, the page starts under the status bar


def wrap(s, size, maxw):
    out, cur = [], ""
    for w in [w_ for w_ in s.split(" ") if w_]:   # split on spaces only: a no-break space keeps 9,3 MB/s together
        t = (cur + " " + w).strip()
        if tw(t, size) > maxw and cur:
            out.append(cur)
            cur = w
        else:
            cur = t
    return out + [cur]


def strip_row(p, X, y, glyph, text, actions, inc=False):
    """A strip just above the address bar saying which mode the tab is in, with its way out [65]."""
    c = p.c
    fg = c["inctext"] if inc else c["text"]
    p.r(X, y, PW, STRIP, c["inc"] if inc else c["chipsel"])
    p.g(glyph, X + 24, y + STRIP / 2, fg, 0.8)
    right = X + PW - 10
    xs = []
    for a in reversed(actions):
        w = tw(a, 13) + 24
        right -= w
        p.r(right, y + 5, w, STRIP - 10, stroke=c["incdim"] if inc else c["frame"], rx=(STRIP - 10) / 2, sw=1.2)
        p.t(right + w / 2, y + STRIP / 2 + 4.5, a, 13, fg, "middle", bold=True)
        xs.append(right + w / 2)
        right -= 6
    p.t(X + 44, y + STRIP / 2 + 4.5, text, 13, fg, bold=True, maxw=right - X - 50)
    return xs


def edge_bar(p, X, Y, url=HOST, blocked=12, tabs=TABS_N, inc=False, found=5, strip=None, fwd=False, note=None, fs=1.0):
    """A web tab's bottom: [Found on this page] over [note] over [strip] over the address bar over the button row
    ‹ › Downloads [tabs] ☰ [62–65, 101]. Sizes as in layout.md's Sizes. Returns the places of its parts."""
    global MODE
    MODE = "web"
    c = p.c
    bar = c["inc"] if inc else c["hdr"]
    fg = c["inctext"] if inc else c["text"]
    status_bar(p, X, Y, fill=bar if inc else c["bg"], notif=True)
    if inc:
        p.r(X, Y + 4, 80, 22, bar)
        p.t(X + 22, Y + 19, "9:41", 12, fg, bold=True)
        small_icon(p, X + 58, Y + 6, 16, fg)
    row_y = Y + PH - NAV - EROW
    pill_y = row_y - 4 - EPILL
    top = pill_y - 6
    if strip:
        top -= STRIP
    p.r(X, top, PW, Y + PH - top - 24, bar)
    p.r(X, Y + PH - 40, PW, 40, bar, rx=24)
    p.l(X, top, X + PW, top, c["line"], 0.8)
    if strip:
        strip_row(p, X, top, *strip, inc=inc)
    pm = pill_y + EPILL / 2
    p.r(X + 8, pill_y, PW - 16, EPILL, c["incfield"] if inc else c["field"], None if inc else c["line"], rx=EPILL / 2)
    if url is None:   # a blank tab: the field waits for an address
        p.g("search", X + 30, pm, c["incdim"] if inc else c["dim"], 0.75)
        p.t(X + 48, pm + 5, "Search or URL", 14, c["incdim"] if inc else c["faint"])
    else:
        p.r(X + 12, pm - 13, 44, 26, c["incpill"] if inc else c["chipsel"], rx=13)
        p.g("shield", X + 26, pm, fg, 0.68)
        p.t(X + 36, pm + 4, str(blocked), 11.5 * fs, fg, bold=True)
        p.t(X + 66 + 4 * (fs - 1), pm + 5 * fs, url, 14 * fs, fg, maxw=PW - 66 - 50)
        p.g("retry", X + PW - 32, pm, fg, 0.8)
    o = button_row(p, X, Y, mid="dl", tabs=tabs, fwd=fwd, inc=inc)
    out = dict(top=top, pill=pill_y, row=row_y, cx=o["cx"], cy=o["cy"])
    above = top
    if note:   # the note never hides Found on this page: that goes up above it
        above = note_bar(p, X, top - 8, *note)
    if found is not None:   # the app's own find: the 40 dp circle at its home, 12 dp from the right, 8 dp above
        fx, fy = X + PW - 12 - 20, above - 8 - 20   # the bars (or above a note) [22, 34]
        found_fab(p, fx, fy, found, fs=fs)
        out["found"] = (fx, fy)
    return out


def page(p, X, Y, dy=0, pressed=False):
    web_page(p, X, Y, pressed=pressed, dy=PAGE + dy)


TAB_TILES = [("plus", "New tab", 56), ("maskplus", "New incognito tab", 59), ("favs", "Favorites", 48),
             ("history", "History", 49)]


PAGE_TILES = [[("star", "Add to favorites", 47), ("search", "Find in page", 67), ("share", "Share", 69),
               ("desktop", "Desktop site", 68)],
              [("reader", "Reader view", 70), ("translate", "Translate", 71), ("pdf", "Save as PDF", 72),
               ("print", "Print", 72)],
              [("fullscreen", "Full screen", 81)]]


APP_ROWS = [("File", "chev"), ("Tasks", "chev"), ("Help", "chev"), None, ("Trash",), ("Settings",),
            ("About Herb's Download Manager",), None, ("Exit",)]


MENU_GH = 72


def menu_sheet(p, X, Y, kind="web", saved=False, desktop=False, badges=True, sub=None):
    """☰ on every tab: Edge's menu sheet [66, 105]. The tab row of the grid (New tab, New incognito tab, Favorites,
    History) on every tab; a web tab adds its page's tiles (dimmed on a blank tab); then the app's menu as text.
    A submenu (Tasks, Delete) takes the sheet's place, with ← to go back."""
    c = p.c
    if sub:
        title, items = sub
        h = 24 + 44 + menu_height(items) + 12
        top = Y + PH - INSET - h
        p.r(X, top, PW, Y + PH - top, c["sheet"], rx=24)
        p.r(X + PW / 2 - 16, top + 12, 32, 4, c["faint"], rx=2)
        y = top + 24
        p.g("back", X + 28, y + 20, c["text"], 0.8)
        p.t(X + 50, y + 26, title, 16, bold=True)
        y += 44
        p.l(X + 16, y - 2, X + PW - 16, y - 2, c["line"])
        menu_rows(p, X, y, items)
        return top
    grid = [TAB_TILES]
    if kind in ("web", "blank"):
        grid += [[(("staron", "Remove from favorites", 47) if saved and t[1] == "Add to favorites" else t) for t in r]
                 for r in PAGE_TILES]
    dims = {t[1] for r in PAGE_TILES for t in r} if kind == "blank" else set()
    h = 28 + MENU_GH * len(grid) + 12 + sum(12 if r is None else 40 for r in APP_ROWS) + 12
    top = Y + PH - INSET - h
    p.r(X, top, PW, Y + PH - top, c["sheet"], rx=24)
    p.r(X + PW / 2 - 16, top + 12, 32, 4, c["faint"], rx=2)
    y = top + 26
    cw = (PW - 16) / 4
    for r in grid:
        for i, (ic, lab, ref) in enumerate(r):
            cx = X + 8 + cw * i + cw / 2
            on = ic == "desktop" and desktop
            col = c["off"] if lab in dims else c["text"]
            p.r(cx - 22, y + 2, 44, 36, c["chipsel"] if on else c["btn"], rx=12)
            p.g(ic, cx, y + 20, col, 0.85)
            if on:
                p.circ(cx + 19, y + 5, 7, c["acc"])
                p.g("check", cx + 19, y + 5, "#ffffff", 0.55)
            for j, ln in enumerate(wrap(lab, 11, cw - 6)):
                p.t(cx, y + 53 + 13 * j, ln, 11, col, "middle")
            if badges and ref and kind == "web":
                p.badge(cx - 24, y + 2, ref)
        y += MENU_GH
    p.l(X + 16, y + 4, X + PW - 16, y + 4, c["line"])
    y += 12
    for it in APP_ROWS:
        if it is None:
            p.l(X + 16, y + 6, X + PW - 16, y + 6, c["line"])
            y += 12
            continue
        p.t(X + 24, y + 26, it[0], 15)
        if len(it) > 1:
            p.g(it[1], X + PW - 30, y + 20, c["dim"], 0.8)
        if badges and it[0] == "Trash" and kind == "app":
            p.badge(X + 24 + tw("Trash", 15) + 18, y + 14, 40)
        if badges and it[0] == "File":
            p.badge(X + 14, y + 6, 2)
        y += 40
    if badges:
        p.badge(X + PW / 2 + 30, top + 14, 105)
    return top


def shortcuts(p, X, y, inc=False):
    """The new tab page: Favorites, then the most visited sites from History, as tiles with names [83]."""
    c = p.c
    for head, tiles in (("Favorites", [("U", "Ubuntu"), ("D", "Debian"), ("A", "Archive"), ("B", "Blender")]),
                        ("Most visited", [("R", "Releases"), ("G", "Google"), ("A", "Archive"), ("M", "Media")])):
        p.t(X + 20, y + 20, head, 13, c["acc"], bold=True)
        y += 32
        cw = (PW - 24) / 4
        for i, (letter, name) in enumerate(tiles):
            cx = X + 12 + cw * i + cw / 2
            p.r(cx - 24, y, 48, 48, c["surf"], c["line"], rx=14)
            p.t(cx, y + 30, letter, 17, c["dim"], "middle", bold=True)
            p.t(cx, y + 66, name, 11.5, c["text"], "middle", maxw=cw - 6)
        y += 84
    return y


def edit_bar(p, X, Y, text=None, inc=False):
    """Typing an address: the field rides on the keyboard (the button row goes under it, as in Edge)."""
    c = p.c
    ky = keyboard(p, X, Y)
    py = ky - 8 - EPILL
    pm = py + EPILL / 2
    p.r(X, py - 8, PW, EPILL + 16, c["inc"] if inc else c["hdr"])
    p.r(X + 8, py, PW - 16, EPILL, c["incfield"] if inc else c["field"], c["acc"], rx=EPILL / 2, sw=1.6)
    p.g("search", X + 30, pm, c["incdim"] if inc else c["dim"], 0.75)
    if text:
        p.t(X + 48, pm + 5, text, 14, c["inctext"] if inc else c["text"])
        cx = X + 48 + tw(text, 14) + 1
        p.g("close", X + PW - 32, pm, c["dim"], 0.65)
    else:
        p.t(X + 48, pm + 5, "Search or URL", 14, c["incdim"] if inc else c["faint"])
        cx = X + 47
    p.l(cx, pm - 9, cx, pm + 9, c["inctext"] if inc else c["text"], 1.6)
    return py - 8


def box(p, X, Y, title, lines=(), extra=0, buttons=(), top=None):
    """A dialog near the top, ending at its buttons; returns where its own content (extra dp tall) goes."""
    c = p.c
    dx, dw = X + 24, PW - 48
    dy = top if top is not None else Y + SB + 64
    tl = wrap(title, 18, dw - 48)
    h = 24 + 26 * len(tl) + 4 + 20 * len(lines) + extra + 16 + 40 + 20
    p.r(dx, dy, dw, h, c["sheet"], rx=24)
    y = dy + 24
    for ln in tl:
        p.t(dx + 24, y + 20, ln, 18, bold=True)
        y += 26
    y += 4
    for ln in lines:
        p.t(dx + 24, y + 16, ln, 14, c["dim"], maxw=dw - 48)
        y += 20
    ey = y
    y += extra + 16
    bx = dx + dw - 20
    for lab, kind in reversed(buttons):
        w = tw(lab, 14) + 36
        bx -= w
        button(p, bx, y, lab, kind, w=w)
        bx -= 8
    return dx, ey, dw, dy + h


def checkbox(p, x, y, on, label, sub=None, maxw=240):
    c = p.c
    if on:
        p.r(x, y, 20, 20, c["acc"], rx=4)
        p.g("check", x + 10, y + 10, on_acc(p), 0.75)
    else:
        p.r(x, y, 20, 20, stroke=c["dim"], rx=4, sw=1.6)
    p.t(x + 32, y + 15, label, 14.5, maxw=maxw)
    if sub:
        p.t(x + 32, y + 34, sub, 12, c["dim"], maxw=maxw)


def sheet_list(p, X, Y, head, items, head_sub=None, thumb=None):
    """A long-press menu: a sheet whose head names what was pressed, then its commands, each with an icon [73, 74]."""
    c = p.c
    h = 28 + 64 + 8 + 48 * len(items) + 8
    top = Y + PH - INSET - h
    p.r(X, top, PW, Y + PH - top, c["sheet"], rx=24)
    p.r(X + PW / 2 - 16, top + 12, 32, 4, c["faint"], rx=2)
    y = top + 28
    tx = X + 24
    if thumb:
        p.r(X + 20, y + 6, 52, 52, c["surf"], c["line"], rx=8)
        p.g("image", X + 46, y + 32, c["dim"], 1.1)
        tx = X + 86
    p.t(tx, y + 26, head, 15, bold=True, maxw=X + PW - 20 - tx)
    if head_sub:
        p.t(tx, y + 46, head_sub, 12.5, c["dim"], maxw=X + PW - 20 - tx)
    y += 64
    p.l(X + 16, y + 4, X + PW - 16, y + 4, c["line"])
    y += 8
    for ic, lab in items:
        p.g(ic, X + 36, y + 24, c["text"], 0.85)
        p.t(X + 64, y + 29, lab, 15)
        y += 48
    return top


def page_with_bar(p, X, Y, dy=0, pressed=False, **kw):
    page(p, X, Y, dy=dy, pressed=pressed)
    return edge_bar(p, X, Y, **kw)


def found_sheet(p, X, Y, badges=True, removed=False, room=0):
    """Found on this page: the desktop extension's list [44], with Delete all and ✕ on each item, as there [106]."""
    c = p.c
    cards = [("HLS", "Ubuntu 24.04 release video", "1080p · 12 min · cdn.example.org", "1080p"),
             ("MP3", "Release notes podcast", "48 min · 44 MB · media.example.org", None)]
    files = [(True, "ubuntu-24.04.2-desktop-amd64.iso", "4.0 GB · releases.example.org"),
             (True, "SHA256SUMS", "1 KB · releases.example.org"),
             (False, "ubuntu-24.04.2-live-server-amd64.iso", "2.6 GB · releases.example.org")]
    if removed:   # after ✕ on the first card
        cards = cards[1:]
    sh = 64 + 30 + 100 * len(cards) + 34 + 54 * len(files) + 60 + room
    top = Y + PH - INSET - sh
    ys = sheet_top(p, X, top, f"Found on this page ({len(cards) + len(files)})")
    p.t(X + PW - 20, ys - 18, "Delete all", 14, c["acc"], "end", bold=True)
    xs = []
    y = ys
    p.t(X + 20, y + 16, "Played on this page", 13, c["acc"], bold=True)
    y += 30
    for badge_, name, facts, q in cards:
        p.r(X + 16, y, 64, 44, c["btn"], rx=6)
        p.g("play" if badge_ != "MP3" else "list", X + 48, y + 22, c["dim"], 0.8)
        p.r(X + 90, y + 2, tw(badge_, 10) + 10, 16, c["chipsel"], rx=4)
        p.t(X + 95, y + 14, badge_, 10, c["text"], bold=True)
        p.t(X + 90 + tw(badge_, 10) + 16, y + 15, name, 14, maxw=PW - 160 - tw(badge_, 10))
        p.t(X + 90, y + 36, facts, 12, c["dim"], maxw=PW - 136)
        p.g("close", X + PW - 26, y + 10, c["dim"], 0.6)
        xs.append((X + PW - 26, y + 10))
        if q:
            p.r(X + 16, y + 52, 70, 32, stroke=c["line"], rx=8, sw=1.2)
            p.t(X + 25, y + 73, q, 13)
            p.g("down", X + 73, y + 68, c["text"], 0.7)
        button(p, X + PW - 16 - 96 - 6 - 110, y + 52, "Add to queue", "outlined", w=110, h=32)
        button(p, X + PW - 16 - 96, y + 52, "Download", "filled", w=96, h=32)
        y += 100
    p.t(X + 20, y + 16, "Files on this page", 13, c["acc"], bold=True)
    p.r(X + PW - 128, y, 112, 26, stroke=c["line"], rx=8, sw=1.2)
    p.t(X + PW - 118, y + 18, "At least: any", 12)
    p.g("down", X + PW - 28, y + 13, c["text"], 0.6)
    y += 34
    for on, name, sub in files:
        checkbox(p, X + 20, y + 10, on, "")
        p.t(X + 56, y + 20, name, 14, maxw=PW - 100)
        p.t(X + 56, y + 40, sub, 12, c["dim"], maxw=PW - 100)
        p.g("close", X + PW - 26, y + 26, c["dim"], 0.6)
        xs.append((X + PW - 26, y + 26))
        y += 54
    foot = y + 2 + room
    y += room
    p.l(X, y + 2, X + PW, y + 2, c["line"])
    p.t(X + 20, y + 34, "2 selected", 14, bold=True)
    button(p, X + PW - 16 - 96 - 6 - 110, y + 12, "Add to queue", "outlined", w=110, h=36)
    button(p, X + PW - 16 - 96, y + 12, "Download", "filled", w=96, h=36)
    if badges:
        p.badge(X + PW - 14, ys - 52, 44)
        p.badge(X + PW - 104, ys - 40, 106)
        p.badge(X + PW - 12, xs[0][1] + 26, 106)
    return dict(top=top, ys=ys, x=xs, foot=foot)


def found_fab(p, cx, cy, n, fs=1.0):
    """Found on this page folded (long press) into a round button: the find glyph with the count in a chip, past 99
    read as 99+; with none found, outlined and dimmed with no chip."""
    c = p.c
    if n:
        p.circ(cx, cy, 20, c["acc"])
    else:
        p.circ(cx, cy, 19.4, c["bg"], c["line"], 1.2)
    p.o.append(f'<g transform="translate({cx - 11.4},{cy - 11.4}) scale(0.95)" fill="none" '
               f'stroke="{on_acc(p) if n else c["off"]}" stroke-width="2.4" stroke-linecap="round">'
               '<line x1="3" y1="7" x2="9" y2="7"/><line x1="3" y1="12" x2="8" y2="12"/>'
               '<line x1="3" y1="17" x2="11" y2="17"/><circle cx="15.5" cy="11.5" r="4"/>'
               '<line x1="18.5" y1="14.5" x2="21.5" y2="17.5"/></g>')
    if n:
        s = str(n) if n < 100 else "99+"
        h = max(16, 10.5 * fs + 5)                   # the badge grows with the font scale; the circle doesn't
        w = max(h, tw(s, 10.5 * fs) * 1.1 + 8)
        p.r(cx + 14 - w / 2, cy - 14 - h / 2, w, h, c["chipsel"], c["bg"], rx=h / 2, sw=1.5)
        p.t(cx + 14, cy - 14 + 3.7 * fs, s, 10.5 * fs, c["text"], "middle", bold=True)


def browser(c):
    p = Pic(px(5) + PW + 30 + 220, PH + 90, c)   # six phones and the circle's other counts beside them
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "A page's tab: the bars at the bottom, as Edge"))
    o = page_with_bar(p, X, Y)
    cx, cy = o["cx"], o["cy"]
    p.badge(X + 14, o["row"] + 4, 62)
    p.badge(X + PW - 16, o["pill"] + 2, 63)
    p.badge(X + 16, o["pill"] + 2, 43)
    fx, fy = o["found"]
    p.badge(fx - 36, fy, 64)
    p.badge(cx[2] + 16, cy - 16, 42)
    p.badge(cx[3] + 16, cy - 16, 54)
    p.badge(cx[4] + 16, cy - 16, 66)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "The shield: ads blocked on this page"))
    page(p, X, Y)
    edge_bar(p, X, Y, found=None)
    scrim(p, X, Y)
    o = edge_bar(p, X, Y, found=None)
    dx, dw, dh = X + 16, PW - 32, 232
    dy = o["top"] - 8 - dh
    p.r(dx, dy, dw, dh, c["sheet"], c["line"], rx=16)
    p.g("shield", dx + 26, dy + 30, c["text"], 1.0)
    p.t(dx + 46, dy + 30, "Ad blocker", 16, bold=True)
    p.t(dx + 46, dy + 48, "uBlock Origin's filter lists", 12, c["dim"])
    p.t(dx + 20, dy + 100, "12", 34, bold=True)
    p.t(dx + 72, dy + 92, "blocked on this page", 14)
    p.t(dx + 72, dy + 110, "ads, trackers, pop-ups", 12, c["dim"])
    p.l(dx + 16, dy + 132, dx + dw - 16, dy + 132, c["line"])
    p.t(dx + 20, dy + 160, "Block ads on releases.example.org", 14, maxw=dw - 90)
    p.r(dx + dw - 64, dy + 146, 44, 24, c["acc"], rx=12)
    p.circ(dx + dw - 32, dy + 158, 9, "#ffffff")
    p.t(dx + 20, dy + 192, "Off: this site loads its ads; remembered", 12, c["dim"], maxw=dw - 40)
    p.t(dx + 20, dy + 210, "for this site only.", 12, c["dim"])
    p.badge(dx + dw - 6, dy + 6, 43)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Found on this page: ✕ on each, Delete all"))
    page_with_bar(p, X, Y)
    scrim(p, X, Y)
    found_sheet(p, X, Y)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "Delete all: the list empties, with Undo"))
    o = page_with_bar(p, X, Y, found=0, note=("Found list emptied", "Undo"))
    fx, fy = o["found"]
    p.badge(X + PW - 14, o["top"] - 56, 106)
    p.badge(fx - 36, fy, 64)
    gesture_bar(p, X, Y)
    X = px(4)
    phone(p, X, Y, cap(c, "✕ on one item: removed, with Undo"))
    page_with_bar(p, X, Y)
    scrim(p, X, Y)
    f = found_sheet(p, X, Y, badges=False, removed=True, room=56)
    note_bar(p, X, f["foot"] - 6, "Removed from the list", "Undo")
    p.badge(X + PW - 14, f["foot"] - 54, 106)
    gesture_bar(p, X, Y)
    X = px(5)
    phone(p, X, Y, cap(c, "Long press on Delete all"))
    page_with_bar(p, X, Y)
    scrim(p, X, Y)
    f = found_sheet(p, X, Y, badges=False)
    tooltip(p, X + PW - 8, f["ys"] - 42, ["Delete all", "take every item off this list (they stay",
                                          "off until Reload or another page)"])
    p.badge(X + PW - 14, f["ys"] - 40, 106)
    gesture_bar(p, X, Y)
    # Beside the phones (drawn over the page around them): the circle's other counts, on a bit of page.
    o, p.o = p.o, p.late
    x0 = X + PW + 50
    for y, n, what, how in ((250, 0, "none found", "outlined, dimmed, no badge"),
                            (470, 120, "past 99", "the badge reads 99+")):
        p.r(x0, y, 190, 120, c["bg"], c["line"], rx=14)
        p.r(x0 + 14, y + 18, 96, 10, c["line"], rx=4, op=0.6)
        p.r(x0 + 14, y + 38, 70, 10, c["line"], rx=4, op=0.6)
        p.path(f"M{x0},{y + 86} H{x0 + 190} V{y + 106} A14 14 0 0 1 {x0 + 176},{y + 120} H{x0 + 14} "
               f"A14 14 0 0 1 {x0},{y + 106} Z", c["hdr"])
        p.l(x0, y + 86, x0 + 190, y + 86, c["line"], 0.8)
        found_fab(p, x0 + 158, y + 56, n)
        p.badge(x0 + 118, y + 56, 64)
        p.t(x0 + 95, y + 142, what, 13, c["dim"], "middle")
        p.t(x0 + 95, y + 160, how, 12, c["dim"], "middle")
    p.t(x0 + 95, Y + PH + 40, cap(c, "Found: other counts"), 15, c["dim"], "middle")
    p.o = o
    save(p, "browser")


def browser_download(c):
    p = new_pic(c, 1)
    X, Y = px(0), PY
    phone(p, X, Y, cap(c, "A page starts a download: New download"))
    page_with_bar(p, X, Y, pressed=True)
    scrim(p, X, Y)
    top = Y + ADD_TOP - 20
    ys = sheet_top(p, X, top, "New download")
    add_sheet_body(p, X, ys, "https://releases.example.org/24.04/ubuntu-24.04.2-desktop-amd64.iso", badges=False,
                   origin="From releases.example.org, with its cookies")
    p.badge(X + PW - 14, top + 30, 45)
    gesture_bar(p, X, Y)
    save(p, "browser-download")


def browser_menu(c):
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "☰ on a page's tab: the page's tiles too"))
    page_with_bar(p, X, Y)
    scrim(p, X, Y)
    menu_sheet(p, X, Y)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "☰ ▸ Add to favorites: added"))
    o = page_with_bar(p, X, Y, note=("Added to favorites", "Undo"))
    p.badge(X + PW - 14, o["top"] - 56, 53)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "A saved page, with Desktop site on"))
    page_with_bar(p, X, Y)
    scrim(p, X, Y)
    top = menu_sheet(p, X, Y, saved=True, desktop=True, badges=False)
    p.badge(X + 8 + (PW - 16) / 8 - 24, top + 26 + MENU_GH + 2, 47)
    p.badge(X + 8 + (PW - 16) * 7 / 8 - 24, top + 26 + MENU_GH + 2, 68)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "☰ on a blank tab: the page's tiles dimmed"))
    edge_bar(p, X, Y, url=None, blocked=0, found=0)
    scrim(p, X, Y)
    top = menu_sheet(p, X, Y, kind="blank", badges=False)
    p.badge(X + PW - 14, top + 26 + MENU_GH + 10, 66)
    gesture_bar(p, X, Y)
    save(p, "browser-menu")


INC_STRIP = ("mask", "Incognito · not kept in History", ["Close all"])


def incognito(c):
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "☰ ▸ New incognito tab: a tab of its own"))
    o = edge_bar(p, X, Y, url=None, blocked=0, inc=True, tabs=1, found=0, strip=INC_STRIP)
    cy = Y + SB + 110
    p.circ(X + PW / 2, cy, 34, c["surf"])
    p.g("mask", X + PW / 2, cy + 2, c["dim"], 2.0)
    p.t(X + PW / 2, cy + 66, "You're browsing incognito", 17, c["text"], "middle", bold=True)
    lines = ["Pages you open here don't go into", "History, and don't come back after a restart.", "",
             "Close all deletes their cookies and site data:", "you're signed out of every site used here.", "",
             "Downloads still go to your list, and", "favorites you add are kept."]
    for i, ln in enumerate(lines):
        if ln:
            p.t(X + PW / 2, cy + 98 + 20 * i, ln, 14, c["dim"], "middle")
    p.badge(X + 14, o["top"] + 6, 52)
    p.badge(X + PW - 14, o["top"] + 6, 65)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Browsing incognito"))
    o = page_with_bar(p, X, Y, inc=True, tabs=2, strip=INC_STRIP)
    p.badge(X + PW - 14, o["top"] + 6, 52)
    p.badge(o["cx"][3] + 16, o["cy"] - 16, 59)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Close all: back to your own tab"))
    o = page_with_bar(p, X, Y, note=("Incognito tabs closed; cookies deleted", None))
    p.badge(X + PW - 14, o["top"] - 58, 53)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "☰ while incognito: the same items"))
    page_with_bar(p, X, Y, inc=True, tabs=2, strip=INC_STRIP)
    scrim(p, X, Y)
    top = menu_sheet(p, X, Y, badges=False)
    p.badge(X + 8 + (PW - 16) * 3 / 8 - 26, top + 30, 59)
    gesture_bar(p, X, Y)
    save(p, "incognito")


def tabs_pic(c):
    p = new_pic(c, 5)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "A page's tab: the tab button counts 3"))
    o = page_with_bar(p, X, Y)
    p.badge(o["cx"][3] + 16, o["cy"] - 16, 54)
    fx, fy = o["found"]
    p.badge(fx - 36, fy, 58)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Tabs: your tabs"))
    o = modes_page(p, X, Y)
    y0 = o["top"]
    p.nb(X + 14, y0 + 10, 24)
    p.badge(X + PW - 62, y0 + 64 + 46, 58)
    p.badge(o["rx"] + 14, o["by"] - 18, 56)
    p.badge(o["cx"][3] + 20, o["cy"] - 16, 55)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Incognito tabs: only those"))
    o = modes_page(p, X, Y, inc=True, current=None)
    p.badge(X + PW - 18, Y + SB + 6, 59)
    p.badge(o["lx"] + 14, o["by"] - 18, 59)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "Close all: back to Downloads, with Undo"))
    o = downloads_tab(p, X, Y, badges=False, tabs=0, back=False, note=("3 tabs closed", "Undo"))
    p.badge(X + PW - 14, o["note"] - 4, 57)
    gesture_bar(p, X, Y)
    X = px(4)
    phone(p, X, Y, cap(c, "✕ on a tab: closed, with Undo"))
    o = modes_page(p, X, Y, rows=[r for r in ALL_TABS if r[1] != "Big Buck Bunny"], n=2,
                   note=("Tab closed", "Undo"))
    p.badge(X + PW - 14, o["by"] + 30, 57)
    gesture_bar(p, X, Y)
    save(p, "tabs")


def tabs_more(c):
    p = new_pic(c, 3)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Tabs: long press on a tab's ✕"))
    o = modes_page(p, X, Y)
    xy = o["top"] + 64 * 2 + 32        # Big Buck Bunny's ✕
    tooltip(p, X + PW - 54, xy - 4, ["Close tab", "close “Big Buck Bunny”", "(Undo brings it back)"])
    p.badge(X + PW - 34, xy + 18, 57)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Incognito tabs, none open"))
    modes_page(p, X, Y, inc=True, rows=[], n=0)
    p.badge(X + PW - 18, Y + SB + 6, 59)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Tabs with no page open"))
    modes_page(p, X, Y, rows=[], n=0, current=None)
    p.nb(X + PW / 2 + 80, Y + SB + 236, 24)
    gesture_bar(p, X, Y)
    save(p, "tabs-more")


# --------------------------------------------------------------------------------------------------------
# Approved 2026-12-06 (tabs-modes.png, tabs-modes-more.png) [111–115]: Tabs shows one mode at a time, with no switch
# at the top; holding the tab button switches normal ↔ incognito; Close all, New tab, Leave and New incognito tab are
# 40 dp circles like Found on this page folded. tabs.png and tabs-more.png draw their pages the same way.

PAD = 72            # room after the list's end: the circles (40 dp + 10 over the bars) and a gap, so nothing ends under them
MANY_TABS = ALL_TABS[:3] + [(t[0], t, s_, True) for t, s_ in ((
    ("Debian downloads", "cdimage.example.org · 3 found"), ("Fedora Workstation", "fedora.example.org · 2 found"),
    ("Podcast episode 212", "pod.example.net · 1 found"), ("Conference talks", "videos.example.net · 8 found"),
    ("Release notes", "releases.example.org"), ("Wallpapers", "images.example.com · 24 found"),
    ("Driver package", "vendor.example.com · 1 found"), ("Recipe video", "food.example.net · 1 found")))] + \
    []
MODE_HINT = "Tap a tab to show it. Hold the tab button for incognito tabs. Your tabs come back after a restart."
INC_HINT = "Tap a tab to show it. Hold the tab button to go back to your tabs."


def on_acc(p):
    """Text and glyphs on the accent fill: white on light's #3a6fc4 (4.9:1), near-black on dark's #6d9be3, where white
    gives only 2.8:1 (convention 15)."""
    return "#ffffff" if p.c["name"] == "light" else "#1b1b1b"


def round_btn(p, cx, cy, glyph, filled=False, inc=False, dim=False):
    """A command folded like Found on this page: a 40 dp circle with a 22 dp glyph, floating over the list's foot
    [113]. Filled (accent, or violet for incognito) for the one that adds; outlined for the one that ends."""
    c = p.c
    if filled:
        p.circ(cx, cy, 20, c["incpill"] if inc else c["acc"])
        p.g(glyph, cx, cy, "#ffffff" if inc else on_acc(p), 0.8)
    else:
        p.circ(cx, cy, 19.4, c["bg"], c["line"] if dim else (c["incdim"] if inc else c["frame"]), 1.2)
        p.g(glyph, cx, cy, c["off"] if dim else c["text"], 0.8)


def finger(p, cx, cy, ring):
    """A finger holding a button: a soft fingertip and a dashed ring for the hold (drawn over everything)."""
    o, p.o = p.o, p.late
    p.circ(cx, cy, 30, stroke=ring, sw=2, dash=True)
    p.o.append(f'<ellipse cx="{cx + 6}" cy="{cy + 10}" rx="15" ry="19" fill="#9a9a9a" opacity="0.55"/>')
    p.o = o


def tab_square(p, cx, cy, n, fg, pill):
    p.r(cx - 26, cy - 18, 52, 36, pill, rx=18)
    p.r(cx - 11, cy - 11, 22, 22, stroke=fg, rx=5, sw=1.9)
    p.t(cx, cy + 4.5, str(n), 12, fg, "middle", bold=True)


def modes_page(p, X, Y, inc=False, rows=None, current=1, n=None, note=None, hint=True, scrolled=False):
    """Tabs in one mode: no switch at the top. Normal: the list right under the status bar, Downloads first. Incognito:
    the status bar, a strip and the bars in the violet tint, only incognito tabs. The two round commands float over the
    list's foot just above the bars (above a note while one shows); the tab button shows pressed."""
    global MODE
    MODE = "web"
    c = p.c
    rows = rows if rows is not None else (INC_TABS if inc else ALL_TABS)
    n = n if n is not None else (len(rows) if inc else TABS_N)
    if inc:
        bar = c["inc"]
        status_bar(p, X, Y, fill=bar, notif=True)
        p.r(X, Y + 4, 80, 22, bar)
        p.t(X + 22, Y + 19, "9:41", 12, c["inctext"], bold=True)
        small_icon(p, X + 58, Y + 6, 16, c["inctext"])
        strip_row(p, X, Y + SB, "mask", "Incognito · not kept in History", [], inc=True)
        y = Y + SB + STRIP + 6
    else:
        status_bar(p, X, Y, fill=c["bg"], notif=True)
        y = Y + SB + 6
    if scrolled:   # scrolled to its end: the hint ends PAD dp over the bars, clear of the circles
        lines = len(wrap(INC_HINT if inc else MODE_HINT, 12, PW - 40))
        y = Y + PH - NAV - EROW - PAD - (28 + 18 * (lines - 1) + 6) - 64 * len(rows)
    top = y
    for i, (icon, title, sub, closable) in enumerate(rows):
        y = tab_row(p, X, y, icon, title, sub, current=(i == current), incognito=inc, closable=closable)
    hint_y = y
    if scrolled:   # the status bar stays over what scrolled up under it
        status_bar(p, X, Y, fill=c["bg"], notif=True)
    if hint and rows:
        for j, ln in enumerate(wrap(INC_HINT if inc else MODE_HINT, 12, PW - 40)):
            p.t(X + PW / 2, y + 28 + 18 * j, ln, 12, c["faint"], "middle", italic=True)
    if not rows and not inc:   # every page closed: Tabs says so (Downloads is the home, never a tab)
        cy = Y + SB + 170
        p.circ(X + PW / 2, cy, 34, c["surf"])
        p.r(X + PW / 2 - 14, cy - 14, 28, 28, stroke=c["dim"], rx=6, sw=2.4)
        p.t(X + PW / 2, cy + 66, "No open tabs", 17, c["text"], "middle", bold=True)
        for i, ln in enumerate(["+ New tab opens a page; Downloads is", "always there, from the middle button."]):
            p.t(X + PW / 2, cy + 96 + 20 * i, ln, 14, c["dim"], "middle")
    elif not rows:     # incognito with none open: what the first hold shows
        cy = Y + SB + STRIP + 170
        p.circ(X + PW / 2, cy, 34, c["surf"])
        p.g("mask", X + PW / 2, cy + 2, c["dim"], 2.0)
        p.t(X + PW / 2, cy + 66, "No incognito tabs", 17, c["text"], "middle", bold=True)
        for i, ln in enumerate(["New incognito tabs aren't kept in History;", "closing them deletes their cookies.",
                                "", "Hold the tab button to go back to your tabs."]):
            if ln:
                p.t(X + PW / 2, cy + 96 + 20 * i, ln, 14, c["dim"], "middle")
    bottom(p, X, Y, 0, inc=inc)
    o = button_row(p, X, Y, tabs=n, inc=inc, tabs_on=True)
    above = o["row"]
    if note:
        above = note_bar(p, X, o["row"] - 8, *note)
    by = above - 10 - 20
    lx, rx = X + 32, X + PW - 32
    round_btn(p, lx, by, "exit" if inc else "closeall", inc=inc, dim=not rows)
    round_btn(p, rx, by, "plus", filled=True, inc=inc)
    o.update(top=top, end=hint_y, by=by, lx=lx, rx=rx)
    return o


def tabs_modes(c):
    p = new_pic(c, 5)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Tabs: your tabs only, no switch"))
    o = modes_page(p, X, Y)
    p.badge(X + PW - 14, o["top"] + 4, 111)
    p.badge(X + PW - 14, o["end"] + 14, 112)
    p.badge(o["lx"] + 26, o["by"] - 20, 113)
    p.badge(o["rx"] - 26, o["by"] - 20, 113)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Hold the tab button: violet, a tick"))
    o = modes_page(p, X, Y)
    tx, ty = o["cx"][3], o["cy"]
    tab_square(p, tx, ty, TABS_N, c["inctext"], c["inc"])
    finger(p, tx, ty, c["incpill"] if c["name"] == "light" else c["incdim"])
    p.badge(tx - 34, ty - 34, 112)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Or on any tab: hold it on a page"))
    o = page_with_bar(p, X, Y)
    tx, ty = o["cx"][3], o["cy"]
    tab_square(p, tx, ty, TABS_N, c["inctext"], c["inc"])
    finger(p, tx, ty, c["incpill"] if c["name"] == "light" else c["incdim"])
    p.badge(tx - 30, ty - 34, 112)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "…incognito tabs: none open yet"))
    o = modes_page(p, X, Y, inc=True, rows=[], current=None, n=0, note=("Incognito tabs · hold again to go back", None))
    p.badge(X + PW - 14, Y + SB + 4, 114)
    p.badge(X + PW - 14, o["row"] - 52, 115)
    gesture_bar(p, X, Y)
    X = px(4)
    phone(p, X, Y, cap(c, "Incognito, two open: only those"))
    o = modes_page(p, X, Y, inc=True, current=None)
    p.badge(X + PW - 14, Y + SB + 4, 114)
    p.badge(X + PW - 14, o["top"] + 4, 111)
    p.badge(o["cx"][3] + 36, o["cy"] - 14, 54)
    gesture_bar(p, X, Y)
    save(p, "tabs-modes")


def tabs_modes_more(c):
    p = new_pic(c, 6)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Hold again: back to your tabs"))
    o = modes_page(p, X, Y, note=("Your tabs", None))
    tx, ty = o["cx"][3], o["cy"]
    finger(p, tx, ty, c["frame"])
    p.badge(tx + 36, ty - 14, 112)
    p.badge(X + PW - 14, o["row"] - 52, 115)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, f"{len(MANY_TABS)} tabs, at the list's end: clear of the circles"))
    o = modes_page(p, X, Y, rows=MANY_TABS, n=len(MANY_TABS), scrolled=True)
    p.badge(X + PW - 14, o["by"] - 34, 113)
    gesture_bar(p, X, Y)
    tips = ((False, "lx", ["Close all", "close every page tab", "(Undo brings them back)"],
             "Close all's tooltip (long press)"),
            (False, "rx", ["New tab", "open a blank page, ready", "for an address"], "New tab's tooltip"),
            (True, "lx", ["Close incognito tabs", "close every incognito tab and", "delete their cookies (no Undo)"],
             "Close incognito tabs' tooltip"),
            (True, "rx", ["New incognito tab", "open a blank page that isn't", "kept in History"],
             "New incognito tab's tooltip"))
    for i, (inc, side, lines, caption) in enumerate(tips):
        X = px(i + 2)
        phone(p, X, Y, cap(c, caption))
        o = modes_page(p, X, Y, inc=inc, current=None if inc else 1)
        tip_at(p, X, o[side], o["by"] - 26, lines)
        p.badge(o[side] + (36 if side == "lx" else -36), o["by"], 113)
        gesture_bar(p, X, Y)
    save(p, "tabs-modes-more")


# --------------------------------------------------------------------------------------------------------
# Firefox's browser features in Browse (rows 66–95)

def find_bar(p, X, Y, text="ubuntu", n="2 of 7", none=False):
    """Find in page: the field, n of m, ▲ ▼ and ✕, riding on the keyboard in place of the address bar [67]."""
    c = p.c
    ky = keyboard(p, X, Y)
    h = EPILL + 16
    y = ky - h
    pm = y + h / 2
    p.r(X, y, PW, h, c["hdr"])
    p.l(X, y, X + PW, y, c["line"], 0.8)
    p.r(X + 8, y + 8, PW - 16 - 124, EPILL, c["field"], c["acc"], rx=EPILL / 2, sw=1.6)
    p.g("search", X + 28, pm, c["dim"], 0.7)
    p.t(X + 46, pm + 5, text, 14)
    p.l(X + 46 + tw(text, 14) + 1, pm - 9, X + 46 + tw(text, 14) + 1, pm + 9, c["text"], 1.6)
    p.t(X + PW - 132 - 14, pm + 4.5, n, 13, c["red"] if none else c["dim"], "end")
    bx = X + PW - 124
    for i, g in enumerate(("up", "dn", "close")):
        p.g(g, bx + 20 + 40 * i, pm, c["off"] if none and g != "close" else c["text"], 0.8 if g != "close" else 0.65)
    return y


def reader_page(p, X, Y, dark=False):
    c = p.c
    y = Y + SB + 30
    p.t(X + 24, y + 8, "Ubuntu 24.04.2 LTS released", 21, bold=True)
    p.t(X + 24, y + 32, "releases.example.org · 4 minutes to read", 12.5, c["dim"])
    y += 56
    for para in ((0.95, 0.9, 0.97, 0.6), (0.92, 0.96, 0.88, 0.94, 0.4), (0.9, 0.95, 0.7)):
        for wv in para:
            p.r(X + 24, y, (PW - 48) * wv, 9, c["line"], rx=4)
            y += 20
        y += 16


def find_reader(c):
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "☰ ▸ Find in page"))
    page(p, X, Y)
    status_bar(p, X, Y, fill=c["bg"], notif=True)
    hl = "#f3d36b" if c["name"] == "light" else "#8a7424"
    for (x0, y0, w, cur) in ((X + 20, Y + SB + 14, 74, False), (X + 20, Y + SB + 76, 120, True), (X + 140, Y + SB + 98, 80, False)):
        p.r(x0 - 2, y0, w, 22 if y0 == Y + SB + 14 else 14, c["badge"] if cur else hl, rx=3, op=0.55)
    y = find_bar(p, X, Y)
    p.badge(X + 14, y + 6, 67)
    tooltip(p, X + PW - 8, y + 12, ["Next result", "the next “ubuntu” on the page"])
    X = px(1)
    phone(p, X, Y, cap(c, "☰ ▸ Reader view: the page's text alone"))
    reader_page(p, X, Y)
    o = edge_bar(p, X, Y, strip=("reader", "Reader view", ["Aa", "Close"]))
    p.badge(X + 14, o["top"] + 6, 70)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Aa: its font, size and colours"))
    reader_page(p, X, Y)
    edge_bar(p, X, Y, strip=("reader", "Reader view", ["Aa", "Close"]))
    scrim(p, X, Y)
    ys = sheet_top(p, X, Y + PH - INSET - 300, "Reader view text")
    p.t(X + 20, ys + 14, "Font", 13, c["dim"])
    for i, (lab, on) in enumerate((("Sans serif", True), ("Serif", False))):
        x0 = X + 20 + i * 162
        p.r(x0, ys + 24, 156, 40, c["chipsel"] if on else c["sheet"], c["line"], rx=20)
        p.t(x0 + 78, ys + 49, lab, 14, bold=on, anchor="middle")
    p.t(X + 20, ys + 92, "Text size", 13, c["dim"])
    p.r(X + 20, ys + 102, 44, 40, c["btn"], rx=20)
    p.g("minus", X + 42, ys + 122, c["text"], 0.8)
    p.t(X + PW / 2, ys + 128, "100%", 16, bold=True, anchor="middle")
    p.r(X + PW - 64, ys + 102, 44, 40, c["btn"], rx=20)
    p.g("plus", X + PW - 42, ys + 122, c["text"], 0.8)
    p.t(X + 20, ys + 170, "Colours", 13, c["dim"])
    for i, (lab, fill, ink) in enumerate((("Light", "#ffffff", "#1f1f1f"), ("Sepia", "#f4ecd8", "#5b4636"), ("Dark", "#1c1b22", "#eeeeee"))):
        x0 = X + 20 + i * 108
        p.r(x0, ys + 180, 102, 40, fill, c["acc"] if i == 0 else c["line"], rx=20, sw=2 if i == 0 else 1)
        p.t(x0 + 51, ys + 205, lab, 14, ink, "middle", bold=i == 0)
    p.badge(X + PW - 14, ys - 52, 70)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "Find in page: nothing matches"))
    page(p, X, Y)
    status_bar(p, X, Y, fill=c["bg"], notif=True)
    y = find_bar(p, X, Y, text="sha512", n="0 of 0", none=True)
    p.badge(X + 14, y + 6, 67)
    save(p, "find-reader")


DE = dict(title="Ubuntu 24.04.2 LTS veröffentlicht", sub="eine Seite auf Deutsch", button_text="64-Bit laden (4,0 GB)")


def translate(c):
    p = new_pic(c, 3)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "☰ ▸ Translate: from, to, and the download"))
    web_page(p, X, Y, dy=PAGE, **DE)
    edge_bar(p, X, Y, url="releases.example.de")
    scrim(p, X, Y)
    ys = sheet_top(p, X, Y + PH - INSET - 330 - 26, "Translate this page?")
    field(p, X + 20, ys + 10, PW - 40, "From", "German (the page's language)", trailing="down", bg=c["sheet"])
    field(p, X + 20, ys + 80, PW - 40, "To", "English (the phone's language)", trailing="down", bg=c["sheet"])
    for i, ln in enumerate(["German needs a one-time download of about", "32 MB from Mozilla (free, no account); after",
                            "that it translates on the phone, and nothing", "on the page is sent anywhere."]):
        p.t(X + 20, ys + 160 + 20 * i, ln, 13, c["dim"])
    button(p, X + PW - 20 - 110 - 8 - 92, ys + 248, "Not now", "text", w=92)
    button(p, X + PW - 20 - 110, ys + 248, "Translate", "filled", w=110)
    p.badge(X + PW - 14, ys - 52, 71)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "The first time: German downloads"))
    web_page(p, X, Y, dy=PAGE, **DE)
    o = edge_bar(p, X, Y, url="releases.example.de", strip=("translate", "Downloading German · 12 of 32 MB", ["Cancel"]))
    p.r(X, o["top"] + 37, PW * 0.4, 3, c["acc"])
    p.badge(X + 14, o["top"] + 6, 71)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Translated, with Show original"))
    web_page(p, X, Y, dy=PAGE, title="Ubuntu 24.04.2 LTS released", sub="translated from German on the phone",
             button_text="Download 64-bit (4.0 GB)")
    o = edge_bar(p, X, Y, url="releases.example.de", strip=("translate", "Translated from German", ["Show original"]))
    p.badge(X + 14, o["top"] + 6, 71)
    gesture_bar(p, X, Y)
    save(p, "translate")


def long_press(c):
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Long press on a link"))
    page_with_bar(p, X, Y, pressed=True)
    scrim(p, X, Y)
    top = sheet_list(p, X, Y, "Download 64-bit (4.0 GB)", [
        ("plus", "Open in new tab"), ("maskplus", "Open in incognito tab"), ("dl", "Download with Herb's DM"),
        ("copy", "Copy link"), ("text", "Copy link text"), ("share", "Share link")],
        head_sub="releases.example.org/24.04/ubuntu-24.04.2-desktop-amd64.iso")
    p.badge(X + PW - 14, top + 30, 73)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Long press on a picture"))
    page_with_bar(p, X, Y)
    scrim(p, X, Y)
    top = sheet_list(p, X, Y, "release-poster.jpg", [
        ("plus", "Open in new tab"), ("dl", "Download with Herb's DM"), ("copy", "Copy picture"),
        ("copy", "Copy picture address"), ("share", "Share picture")],
        head_sub="cdn.example.org/img/release-poster.jpg", thumb=True)
    p.badge(X + PW - 14, top + 30, 74)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Selected text: Android's text bar"))
    o = page_with_bar(p, X, Y)
    ty = Y + SB + 24 + 8          # the title's baseline
    p.r(X + 90, ty - 18, 128, 24, c["acc"], rx=2, op=0.3)
    for hx in (X + 90, X + 218):
        p.l(hx, ty - 18, hx, ty + 8, c["acc"], 2)
        p.circ(hx, ty + 13, 6, c["acc"])
    bw = 300
    bx, by = X + (PW - bw) / 2, ty - 18 - 8 - 44 + 60
    by = ty + 30
    p.r(bx, by, bw, 44, c["sheet"], c["line"], rx=10)
    x = bx + 14
    for w in ("Copy", "Search", "Share", "Select all"):
        p.t(x, by + 28, w, 14, bold=True)
        x += tw(w, 14) + 22
    p.g("more", bx + bw - 18, by + 22, c["text"], 0.7)
    p.badge(bx + bw - 4, by + 2, 75)
    p.t(X + PW / 2, by + 70, "Android's own bar; Search uses the search", 12, c["faint"], "middle", italic=True)
    p.t(X + PW / 2, by + 88, "engine in Settings, in a new tab", 12, c["faint"], "middle", italic=True)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "Open in new tab: opened behind"))
    o = page_with_bar(p, X, Y, tabs=TABS_N + 1, note=("New tab opened", "Show"))
    p.badge(X + PW - 14, o["top"] - 58, 76)
    p.badge(o["cx"][3] + 16, o["cy"] - 16, 54)
    gesture_bar(p, X, Y)
    save(p, "long-press")


def prompts(c):
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "A page's drop-down list"))
    page_with_bar(p, X, Y)
    scrim(p, X, Y)
    dy, _ = dialog(p, X, Y, "Version", [], [("Ubuntu 24.04.2 LTS", "", True), ("Ubuntu 24.10", "", False),
                                         ("Ubuntu 22.04.5 LTS", "", False), ("Ubuntu 20.04.6 LTS", "", False)],
                   [("Cancel", "text")])
    p.badge(X + PW - 30, dy + 6, 77)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "A page asks: confirm box"))
    page_with_bar(p, X, Y)
    scrim(p, X, Y)
    dx, ey, dw, _ = box(p, X, Y, "releases.example.org asks", ["Leave this page? The form you filled", "in isn't sent yet."],
                        extra=40, buttons=[("OK", "text"), ("Cancel", "filled")])
    checkbox(p, dx + 24, ey + 14, False, "Don't let this page ask again", maxw=dw - 80)
    p.badge(X + PW - 30, Y + SB + 70, 78)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "A site's login box"))
    web_page(p, X, Y, dy=PAGE, title="Index of /private", sub="files.example.org", button_text="Sign in")
    edge_bar(p, X, Y, url="files.example.org", blocked=0, found=0)
    scrim(p, X, Y)
    dx, ey, dw, _ = box(p, X, Y, "Sign in to files.example.org", ["The site asks for a username", "and password."],
                        extra=148, buttons=[("Cancel", "text"), ("Sign in", "filled")])
    field(p, dx + 20, ey + 20, dw - 40, "Username", "demo")
    field(p, dx + 20, ey + 88, dw - 40, "Password", "••••••••", trailing="eye")
    p.badge(X + PW - 30, Y + SB + 70, 79)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "Choose file: Android's own picker"))
    web_page(p, X, Y, dy=PAGE, title="Upload a file", sub="upload.example.com", button_text="Choose file")
    edge_bar(p, X, Y, url="upload.example.com", blocked=3, found=0)
    scrim(p, X, Y)
    ys = sheet_top(p, X, Y + PH - INSET - 220, "Choose a file from")
    for i, (ic, lab) in enumerate((("folder", "Files"), ("image", "Photos"), ("cam", "Camera"))):
        cx = X + 60 + i * 120
        p.r(cx - 28, ys + 10, 56, 56, c["btn"], rx=16)
        p.g(ic, cx, ys + 38, c["text"], 1.1)
        p.t(cx, ys + 88, lab, 13, anchor="middle")
    p.t(X + 20, ys + 128, "Android's own sheet: Herb's DM hands the", 12, c["faint"], italic=True)
    p.t(X + 20, ys + 146, "page only the file you pick.", 12, c["faint"], italic=True)
    p.badge(X + PW - 14, ys - 52, 80)
    gesture_bar(p, X, Y)
    save(p, "prompts")


def prompts_more(c):
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "A video in full screen"))
    p.r(X, Y, PW, PH, "#000000", rx=24)
    vy = Y + PH / 2 - 101
    p.r(X, vy, PW, 203, "#2b2b2b")
    p.g("play", X + PW / 2, vy + 100, "#9a9a9a", 2.0)
    p.r(X + 16, vy + 180, PW - 32, 4, "#555555", rx=2)
    p.r(X + 16, vy + 180, (PW - 32) * 0.3, 4, "#ffffff", rx=2)
    p.r(X + PW / 2 - 120, Y + 40, 240, 34, "#333333", rx=17)
    p.t(X + PW / 2, Y + 62, "Back leaves full screen", 13, "#eeeeee", "middle")
    p.t(X + PW / 2, Y + PH - 90, "turns sideways with the phone", 12, "#8a8a8a", "middle", italic=True)
    p.badge(X + PW - 14, Y + 40, 81)
    X = px(1)
    phone(p, X, Y, cap(c, "A link to another app"))
    web_page(p, X, Y, dy=PAGE, title="Our office", sub="contact.example.com", button_text="Show on the map", video=False)
    edge_bar(p, X, Y, url="contact.example.com", blocked=2, found=0)
    scrim(p, X, Y)
    box(p, X, Y, "Open in Maps?", ["This link opens another app.", "You leave Herb's DM's browser."],
        buttons=[("Open", "text"), ("Cancel", "filled")])
    p.badge(X + PW - 30, Y + SB + 70, 82)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "A page's login: Android's autofill (my choice, 2026-12-03)"))
    wy = Y + SB + HDR + 24 + PAGE
    p.t(X + 20, wy + 8, "Forum: log in", 20, bold=True)
    p.t(X + 20, wy + 32, "forum.example.com", 12, c["faint"], italic=True)
    for i, (lab, val) in enumerate((("Username", "demo"), ("Password", ""))):
        field(p, X + 20, wy + 62 + 68 * i, PW - 40, lab, val, bg=c["bg"])
    p.r(X + 20, wy + 202, 220, 44, c["btn"], rx=8)
    p.t(X + 130, wy + 230, "Log In", 14, c["text"], "middle", bold=True)
    ky = keyboard(p, X, Y)
    # Android's autofill suggestions over the keyboard (the phone's password manager, not ours) [28]
    p.r(X, ky - 48, PW, 48, c["kbd"])
    p.l(X, ky - 48, X + PW, ky - 48, c["line"], 0.8)
    p.r(X + 8, ky - 40, 210, 32, c["key"], rx=16)
    p.g("key", X + 28, ky - 24, c["dim"], 0.8)
    p.t(X + 44, ky - 19, "demo · forum.example.com", 12.5)
    p.t(X + PW - 12, ky - 19, "Passwords…", 12.5, c["acc"], "end", bold=True)
    p.nb(X + PW - 14, ky - 54, 28)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "A site asks for the location"))
    web_page(p, X, Y, dy=PAGE, title="Find a mirror near you", sub="maps.example.com", button_text="Use my location",
             video=False)
    edge_bar(p, X, Y, url="maps.example.com", blocked=1, found=0)
    scrim(p, X, Y)
    ys = sheet_top(p, X, Y + PH - INSET - 230)
    p.g("loc", X + 34, ys - 14, c["text"], 1.1)
    p.t(X + 56, ys - 18, "Allow maps.example.com to", 17, bold=True)
    p.t(X + 56, ys + 4, "use your location?", 17, bold=True)
    checkbox(p, X + 22, ys + 30, True, "Remember for this site")
    p.t(X + 22, ys + 84, "Settings ▸ Site permissions changes it later.", 12.5, c["dim"])
    button(p, X + PW - 20 - 128 - 8 - 72, ys + 112, "Allow", "text", w=72)
    button(p, X + PW - 20 - 128, ys + 112, "Don't allow", "filled", w=128)
    p.badge(X + PW - 14, ys - 52, 91)
    gesture_bar(p, X, Y)
    save(p, "prompts-more")


def server_login(c):
    """A server's login for a download [28] (spec §9.1, Part III): asked once per failure over any screen, kept in
    memory until the app quits; refused, asked again with the username filled in and the fields in the error colour.
    At the largest text the heading and its text scroll, with a scroll bar, above fields that stay in view."""
    p = new_pic(c, 3)
    Y = PY

    def login_box(X, title, lines, user, refused):
        extra = 148 + (36 if refused else 0)
        dx, ey, dw, _ = box(p, X, Y, title, lines, extra=extra, buttons=[("Cancel", "text"), ("Sign in", "filled")])
        field(p, dx + 20, ey + 20, dw - 40, "Username", user)
        field(p, dx + 20, ey + 88, dw - 40, "Password", "" if refused else "••••••••", trailing="eye")
        if refused:
            for fy in (ey + 20, ey + 88):
                p.r(dx + 20, fy, dw - 40, 52, stroke=c["red"], rx=8, sw=1.6)
            p.t(dx + 34, ey + 158, "That username and password weren't", 12, c["red"])
            p.t(dx + 34, ey + 174, "accepted. Sign in again.", 12, c["red"])
        return dx, ey, dw

    X = px(0)
    phone(p, X, Y, cap(c, "A download meets a server's login"))
    downloads_tab(p, X, Y, badges=False)
    scrim(p, X, Y)
    login_box(X, "files.example.org asks for a username and password",
              ["Sign in to download “report.pdf”. The", "app keeps this sign-in until it quits", "and never saves it."],
              "", False)
    p.nb(X + PW - 30, Y + SB + 70, 28)
    gesture_bar(p, X, Y)

    X = px(1)
    phone(p, X, Y, cap(c, "Refused: asked again, username kept"))
    downloads_tab(p, X, Y, badges=False)
    scrim(p, X, Y)
    login_box(X, "files.example.org asks for a username and password",
              ["Sign in to download “report.pdf” and", "1 more from this site. The app keeps", "this sign-in until it quits and never",
               "saves it."], "demo", True)
    p.nb(X + PW - 30, Y + SB + 70, 28)
    gesture_bar(p, X, Y)

    X = px(2)
    phone(p, X, Y, cap(c, "Largest text, Spanish: the text scrolls"))
    downloads_tab(p, X, Y, badges=False)
    scrim(p, X, Y)
    dx, dw, dy = X + 24, PW - 48, Y + SB + 64
    vh = 250                                    # the scrolling part: heading and text
    h = 24 + vh + 16 + 2 * 76 + 16 + 48 + 20
    p.r(dx, dy, dw, h, c["sheet"], rx=24)
    y = dy + 24
    for ln in ("files.example.org pide", "un nombre de usuario", "y una contraseña"):
        p.t(dx + 24, y + 24, ln, 24, bold=True)
        y += 32
    y += 12
    for ln in ("Inicia sesión para", "descargar “report.pdf”.", "La app recuerda este", "inicio de sesión hasta"):
        p.t(dx + 24, y + 20, ln, 18, c["dim"])
        y += 26
    # the rest of the text is below, under the fields' edge: the scroll bar says so
    p.r(dx + dw - 14, dy + 24, 4, vh, c["line"], rx=2)
    p.r(dx + dw - 14, dy + 24, 4, vh * 0.55, c["dim"], rx=2)
    fy = dy + 24 + vh + 16
    field(p, dx + 20, fy, dw - 40, "Nombre de usuario", "", h=64)
    field(p, dx + 20, fy + 76, dw - 40, "Contraseña", "", h=64, trailing="eye")
    by = fy + 2 * 76 + 8
    button(p, dx + dw - 20 - 150, by, "Iniciar sesión", "filled", w=150, h=48)
    button(p, dx + dw - 20 - 150 - 8 - 100, by, "Cancelar", "text", w=100, h=48)
    p.nb(X + PW - 30, Y + SB + 70, 28)
    gesture_bar(p, X, Y)
    save(p, "server-login")


def new_tab(c):
    p = new_pic(c, 3)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "New tab: favorites and most visited"))
    status_bar(p, X, Y, fill=c["bg"], notif=True)
    shortcuts(p, X, Y + SB + 16)
    y = edit_bar(p, X, Y)
    p.badge(X + PW - 14, Y + SB + 26, 83)
    X = px(1)
    phone(p, X, Y, cap(c, "Typing: History and Favorites match"))
    status_bar(p, X, Y, fill=c["bg"], notif=True)
    y = edit_bar(p, X, Y, text="ubu")
    rows = [("history", "Download Ubuntu Desktop", "ubuntu.com · History"),
            ("history", "Ubuntu 24.04.2 LTS", "releases.example.org · History"),
            ("star", "Ubuntu releases", "releases.ubuntu.com · Favorite"),
            ("search", "ubu", "Search with Google")]
    yy = y - 58 * len(rows)
    for ic, t1, t2 in rows:
        p.g(ic, X + 30, yy + 29, c["dim"], 0.85)
        p.t(X + 60, yy + 25, t1, 15, maxw=PW - 80)
        p.t(X + 60, yy + 44, t2, 12.5, c["dim"], maxw=PW - 80)
        yy += 58
    p.badge(X + PW - 14, y - 58 * len(rows) + 6, 84)
    X = px(2)
    phone(p, X, Y, cap(c, "Pull down to reload"))
    page_with_bar(p, X, Y, dy=70)
    status_bar(p, X, Y, fill=c["bg"], notif=True)
    p.circ(X + PW / 2, Y + SB + 36, 20, c["sheet"], c["line"], sw=1)
    p.g("retry", X + PW / 2, Y + SB + 36, c["acc"], 0.85)
    p.badge(X + PW / 2 + 26, Y + SB + 18, 85)
    gesture_bar(p, X, Y)
    save(p, "new-tab")


def bar_tooltips(c):
    """Long press on the bottom row's ‹ › Downloads ☰, and on ⟳ and the shield in the address bar [38]."""
    p = new_pic(c, 6)
    Y = PY
    tips = [(0, "‹", ["Back", "the page before; from the first, the tab", "that opened this one, or Downloads"]),
            (1, "›", ["Forward", "the page after"]),
            (2, "Downloads", ["Downloads", "the list of downloads; this page stays", "open in its tab"]),
            (4, "☰", ["Main menu", "new tabs, Favorites, History, this page's", "tools, then every command, to Exit"]),
            ("reload", "⟳", ["Reload", "load this page again and look", "through it again"]),
            ("shield", "the shield", ["Ad blocker, 12 blocked", "on this page; tap to turn it off", "for this site"])]
    for i, (k, name, lines) in enumerate(tips):
        X = px(i)
        phone(p, X, Y, cap(c, f"Long press on {name}"))
        o = page_with_bar(p, X, Y, fwd=(k == 1), found=None)
        if isinstance(k, int):
            tip_at(p, X, o["cx"][k], o["cy"] - 22, lines)
            p.badge(o["cx"][k] + 16, o["cy"] - 16, 38)
        else:
            bx = X + PW - 32 if k == "reload" else X + 34
            tip_at(p, X, bx, o["pill"] - 6, lines)
            p.badge(bx + 14, o["pill"] + 4, 38)
        gesture_bar(p, X, Y)
    save(p, "bar-tooltips")


def home_tooltips(c):
    """Long press on ← of a pushed screen, and on the Downloads home's own slots: Search and Browse [29]; + and the queue are in main-end.png, ☰ in
    bar-tooltips.png. The tab button has none: its hold switches to incognito tabs (PR #177)."""
    p = new_pic(c, 3)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Long press on Search (top app bar)"))
    o = downloads_tab(p, X, Y, badges=False)
    sx, sy = p.search_at
    lines = ["Search downloads", "show only the downloads whose name,", "link or description holds a text"]
    tooltip(p, min(X + PW - 8, sx + 60), sy + 34 + 14 + 18 * len(lines), lines)
    p.nb(sx - 14, sy - 16, 29)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Long press on Browser (the globe)"))
    o = downloads_tab(p, X, Y, badges=False)
    tip_at(p, X, o["cx"][2], o["cy"] - 22, ["Browser", "the page last in sight, or a new tab", "to find files on a page"])
    p.nb(o["cx"][2] + 16, o["cy"] - 16, 29)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Long press on ← (a pushed screen)"))
    trash_screen(p, X, Y, picked=set())
    lines = ["Navigate up", "back to Downloads"]
    tooltip(p, X + 16 + max(tw(s_, 12.5) for s_ in lines) + 24, Y + SB + TITLE + 4 + 14 + 18 * len(lines), lines)
    p.nb(X + 44, Y + SB + 12, 29)
    gesture_bar(p, X, Y)
    save(p, "home-tooltips")


def browse_more(c):
    """HTTPS-Only mode's page and a link no app opens."""
    p = new_pic(c, 2)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "HTTPS-Only mode: no secure version"))
    o = edge_bar(p, X, Y, url="mirror.example.net", blocked=0, found=0)
    cy = Y + 170
    p.circ(X + PW / 2, cy, 34, c["surf"])
    p.g("lock", X + PW / 2, cy, c["dim"], 1.8)
    p.t(X + PW / 2, cy + 70, "Secure site not available", 19, c["text"], "middle", bold=True)
    for i, ln in enumerate(["mirror.example.net has no secure (https)", "version. HTTPS-Only mode is on in Settings.",
                            "", "Others on this network could see or change", "what you send to it."]):
        if ln:
            p.t(X + PW / 2, cy + 102 + 20 * i, ln, 13.5, c["dim"], "middle")
    by = cy + 220
    button(p, X + PW / 2 - 60, by, "Go back", "filled", w=120)
    button(p, X + PW / 2 - 100, by + 52, "Continue to HTTP site", "text", w=200)
    p.badge(X + PW / 2 + 70, by + 4, 93)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "A link no app on the phone opens"))
    web_page(p, X, Y, dy=PAGE, title="Join the chat", sub="chat.example.com", button_text="Open in the chat app",
             pressed=True, video=False)
    o = edge_bar(p, X, Y, url="chat.example.com", blocked=2, found=0,
                 note=("No app on this phone opens this link", None))
    p.badge(X + PW - 14, o["top"] - 56, 82)
    gesture_bar(p, X, Y)
    save(p, "browse-more")


def set_rows(p, X, y, rows):
    c = p.c
    for r in rows:
        lab, val = r[0], r[1]
        ref = r[2] if len(r) > 2 else None
        if val is None:
            p.t(X + 16, y + 26, lab, 13, c["acc"], bold=True)
            if ref:   # on the group's heading
                p.badge(X + 16 + tw(lab, 13) + 18, y + 21, ref)
            y += 36
            continue
        if isinstance(val, tuple):   # a switch with a line under it
            on, desc = val
            p.t(X + 16, y + 28, lab, 15)
            p.t(X + 16, y + 47, desc, 12, c["dim"], maxw=PW - 96)
            p.r(X + PW - 64, y + 20, 44, 24, c["acc"] if on else c["btn"], rx=12)
            p.circ(X + PW - 32 if on else X + PW - 52, y + 32, 9, "#ffffff")
            y += 62
        else:
            p.t(X + 16, y + 24, lab, 15)
            p.t(X + 16, y + 43, val, 12.5, c["dim"], maxw=PW - 40)
            y += 53
        if ref:
            p.badge(X + PW - 14, y - 40, ref)
    return y




def settings_browser(c):
    p = new_pic(c, 3)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Settings, scrolled to Browser"))
    set_rows(p, X, Y + SB + TITLE + 4, [
        ("Network", None), ("Only on Wi-Fi", (False, "Downloads wait while on mobile data")),
        ("Browser", None, 86), ("Search engine", "Google", 87), ("Text size", "100%, as the phone's", 88),
        ("Passwords", "Filled and saved by the phone's password manager", 89),
        ("Site permissions", "Answers for 2 sites", 92),
        ("HTTPS-Only mode", (False, "Loads sites only over a secure connection"), 93),
        ("Clear browsing data", "Cookies, cache, open tabs…", 95)])
    plain_tab(p, X, Y, "Settings")
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Settings ▸ Site permissions"))
    y = Y + SB + TITLE + 4
    for i, ln in enumerate(["A site asks before it uses your location,", "camera, microphone or notifications."]):
        p.t(X + 16, y + 22 + 18 * i, ln, 13, c["dim"])
    y += 58
    for letter, t1, t2 in (("M", "maps.example.com", "Location: allowed"),
                           ("V", "meet.example.com", "Camera, microphone: not allowed")):
        y = page_row(p, X, y, letter, t1, t2, "close")
    for i, ln in enumerate(["✕ forgets the answer (Undo brings it back);", "the site asks again next time."]):
        p.t(X + PW / 2, y + 28 + 18 * i, ln, 12.5, c["faint"], "middle", italic=True)
    plain_tab(p, X, Y, "Site permissions", sub="2 sites · in Settings")
    p.badge(X + PW - 24, Y + SB + 26, 92)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "Clear browsing data: what goes"))
    plain_tab(p, X, Y, "Settings")
    scrim(p, X, Y)
    dx, ey, dw, _ = box(p, X, Y, "Clear browsing data?", ["Favorites, History and downloads stay."],
                        extra=5 * 50, buttons=[("Clear data", "text"), ("Cancel", "filled")])
    for i, (on, lab, sub) in enumerate(((True, "Cookies and site data", "Signs you out of most sites"),
                                        (True, "Cached pictures and files", "Frees 120 MB"),
                                        (False, "Open tabs", "3 page tabs (not incognito)"),
                                        (False, "Site permissions", "Answers for 2 sites"),
                                        (False, "Translation languages", "German, 32 MB"))):
        checkbox(p, dx + 22, ey + 10 + 50 * i, on, lab, sub, maxw=dw - 80)
    p.badge(X + PW - 30, Y + SB + 70, 95)
    gesture_bar(p, X, Y)
    save(p, "settings-browser")


def settings_browser_more(c):
    p = new_pic(c, 2)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Search engine"))
    plain_tab(p, X, Y, "Settings")
    scrim(p, X, Y)
    dy, _ = dialog(p, X, Y, "Search engine", ["For words typed in the address bar"],
                   [("Google", "", True), ("DuckDuckGo", "", False), ("Bing", "", False),
                    ("Startpage", "", False), ("Ecosia", "", False), ("Wikipedia", "", False)], [("Cancel", "text")])
    p.badge(X + PW - 30, dy + 6, 87)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Settings ▸ Browser ▸ Text size"))
    plain_tab(p, X, Y, "Settings")
    scrim(p, X, Y)
    dx, ey, dw, _ = box(p, X, Y, "Text size", ["100% is the phone's own size."],
                        extra=132, buttons=[("As the phone's", "text"), ("Done", "filled")])
    p.t(dx + 24, ey + 34, "A sample line at 120%", 16.8)
    sx0, sx1 = dx + 30, dx + dw - 30
    frac = (120 - 50) / 150
    p.r(sx0, ey + 70, sx1 - sx0, 4, c["line"], rx=2)
    p.r(sx0, ey + 70, (sx1 - sx0) * frac, 4, c["acc"], rx=2)
    p.circ(sx0 + (sx1 - sx0) * frac, ey + 72, 10, c["acc"])
    p.t(sx0 + (sx1 - sx0) * frac, ey + 54, "120%", 12, c["acc"], "middle", bold=True)
    p.t(sx0, ey + 102, "50%", 12, c["dim"], "middle")
    p.t(sx1, ey + 102, "200%", 12, c["dim"], "middle")
    p.t(dx + 24, ey + 126, "Pages change as you drag; Done keeps it.", 12, c["faint"], italic=True)
    p.badge(X + PW - 30, Y + SB + 70, 88)
    gesture_bar(p, X, Y)
    save(p, "settings-browser-more")


# --------------------------------------------------------------------------------------------------------
# Format (spec Part III §15, 2026-12-06: "Simplify the extension download as MP4 and MP3 only"): a found
# video saved as MP4, or its sound alone as MP3

FORMATS = ["MP4 video", "MP3 audio"]


def picker(p, x, y, label, w=None, h=32):
    """An outlined picker: its choice and ▾ [44, 108]; returns its width."""
    c = p.c
    w = w or tw(label, 13) + 44
    p.r(x, y, w, h, stroke=c["line"], rx=8, sw=1.2)
    p.t(x + 12, y + h / 2 + 5, label, 13)
    p.g("down", x + w - 16, y + h / 2, c["text"], 0.7)
    return w


def format_sheet(p, X, Y, fmt="MP4 video", menu=False):
    """Found on this page with a streamed video's card: Quality (left) and Format (right) on their own row, then
    Add to queue and Download; a sound format takes the Quality picker away [108]. The sound card has no Format."""
    c = p.c
    video_h, sound_h = 136, 100
    files = [(True, "ubuntu-24.04.2-desktop-amd64.iso", "4.0 GB · releases.example.org"),
             (False, "SHA256SUMS", "1 KB · releases.example.org")]
    sh = 64 + 30 + video_h + sound_h + 34 + 54 * len(files) + 60
    top = Y + PH - INSET - sh
    ys = sheet_top(p, X, top, "Found on this page (4)")
    p.t(X + PW - 20, ys - 18, "Delete all", 14, c["acc"], "end", bold=True)
    y = ys
    p.t(X + 20, y + 16, "Played on this page", 13, c["acc"], bold=True)
    y += 30

    def head(y, badge_, name, facts, glyph):
        p.r(X + 16, y, 64, 44, c["btn"], rx=6)
        p.g(glyph, X + 48, y + 22, c["dim"], 0.8)
        p.r(X + 90, y + 2, tw(badge_, 10) + 10, 16, c["chipsel"], rx=4)
        p.t(X + 95, y + 14, badge_, 10, c["text"], bold=True)
        p.t(X + 90 + tw(badge_, 10) + 16, y + 15, name, 14, maxw=PW - 160 - tw(badge_, 10))
        p.t(X + 90, y + 36, facts, 12, c["dim"], maxw=PW - 136)
        p.g("close", X + PW - 26, y + 10, c["dim"], 0.6)

    def buttons(y):
        button(p, X + PW - 16 - 96 - 6 - 110, y, "Add to queue", "outlined", w=110, h=32)
        button(p, X + PW - 16 - 96, y, "Download", "filled", w=96, h=32)

    head(y, "HLS", "Ubuntu 24.04 release video", "Video stream · 1080p · 12 min · cdn.example.org", "play")
    sound = fmt.endswith("audio")
    if not sound:
        picker(p, X + 16, y + 52, "1080p", w=86)
    fw = max(tw(f, 13) for f in FORMATS) + 44          # one width for every choice: the picker doesn't jump as it changes
    fx = X + PW - 16 - fw
    picker(p, fx, y + 52, fmt, w=fw)
    fy = y + 52
    buttons(y + 92)
    y += video_h
    head(y, "MP3", "Release notes podcast", "48 min · 44 MB · media.example.org", "list")
    buttons(y + 52)
    y += sound_h
    p.t(X + 20, y + 16, "Files on this page", 13, c["acc"], bold=True)
    picker(p, X + PW - 128, y, "At least: any", w=112, h=26)
    y += 34
    for on, name, sub in files:
        checkbox(p, X + 20, y + 10, on, "")
        p.t(X + 56, y + 20, name, 14, maxw=PW - 100)
        p.t(X + 56, y + 40, sub, 12, c["dim"], maxw=PW - 100)
        p.g("close", X + PW - 26, y + 26, c["dim"], 0.6)
        y += 54
    p.l(X, y + 2, X + PW, y + 2, c["line"])
    p.t(X + 20, y + 34, "1 selected", 14, bold=True)
    button(p, X + PW - 16 - 96 - 6 - 110, y + 12, "Add to queue", "outlined", w=110, h=36)
    button(p, X + PW - 16 - 96, y + 12, "Download", "filled", w=96, h=36)
    p.badge(X + PW - 14, ys - 52, 44)
    p.badge(fx + fw - 2, fy - 4, 108)
    if menu:   # the Format menu, dropping from its picker, right edges in line
        mw = 248
        mx, my = X + PW - 16 - mw, fy + 36
        mh = 8 + 48 * len(FORMATS) + 8
        mbg = c["bg"] if c["name"] == "light" else "#353535"
        p.r(mx + 1, my + 3, mw, mh, "#000000", rx=6, op=0.18)
        p.r(mx, my, mw, mh, mbg, c["line"], rx=6, sw=0.8)
        iy = my + 8
        for f in FORMATS:
            if f == fmt:
                p.r(mx, iy, mw, 48, c["chipsel"])
                p.g("check", mx + mw - 26, iy + 24, c["text"], 0.8)
            p.t(mx + 16, iy + 29, f, 14.5)
            iy += 48
    return dict(top=top, fx=fx, fy=fy)


def found_format(c):
    p = new_pic(c, 3)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "A streamed video: Quality and Format"))
    page_with_bar(p, X, Y)
    scrim(p, X, Y)
    format_sheet(p, X, Y)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "Format's menu: MP4 or MP3"))
    page_with_bar(p, X, Y)
    scrim(p, X, Y)
    format_sheet(p, X, Y, menu=True)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "MP3 audio chosen: no Quality"))
    page_with_bar(p, X, Y)
    scrim(p, X, Y)
    format_sheet(p, X, Y, fmt="MP3 audio")
    gesture_bar(p, X, Y)
    save(p, "found-format")


# The helper's pop-up is the page's own drawing (extension/content.js #ask): the same dark colours on a light page
# and a dark one, as the button itself.
WHOLE_WHY = "This video is one whole file: it's saved as the site sent it."
ASK_BG, ASK_BTN, ASK_EDGE, ASK_TEXT, ASK_SOFT = "#1c1c1e", "#2c2c2e", "#a3a3a4", "#ffffff", "#c6c6c7"


def helper_popup(p, X, cx, y, explained=False, beside=None, against=None, quality=None, picture=False, lim=None,
                 dim=(), titles=True, formats=None):
    """The helper's pop-up, opened by a tap or a click on its button [110] (Part I §13): over a video, Quality (a
    stream's or YouTube's, when it offers more than one) and Download as, MP4 and MP3 side by side (the one it can't
    make dimmed [109], `dim`: a whole file other than MP4 can only be saved as it came); over a picture or a sound, a
    plain Download; then a divider, Cancel and Hide. After a tap on a dimmed format, its reason takes Download as's
    place. Each row two equal columns as wide as the widest label,
    10 px each side; returns its box. `lim`: the room it has (left, right), the screen's 8 px in by default.
    `titles=False`: a pop-up taller than its frame drops "Quality" and "Download as" (content.js #ask.compact).
    `formats`: Download as's choices, two to a row (content.js FORMAT_ROWS); a computer's are MP4 and MP3 only."""
    formats = formats or FORMATS
    rows = (len(formats) + 1) // 2
    pad, gap, bh = 6, 6, 36
    col = max([tw(f, 13) for f in formats] + [tw(s, 14) for s in ("Cancel", "Hide")]) + 20 + 4
    w = pad * 2 + col * 2 + gap
    lo, hi = lim or (X + 8, X + PW - 8)
    x = max(lo, min(cx - w / 2, hi - w))  # centred under the button, 8 px from the screen's edges (placeAsk)
    inner = w - 2 * pad
    lines = wrap(WHOLE_WHY, 12, inner) if explained else ["Download as"] if titles else []
    if picture:
        h = pad + bh + gap + 1 + gap + bh + pad
    else:
        h = pad + (16 * len(lines) + gap if lines else 0) + (bh + gap) * rows + 1 + gap + bh + pad
        if quality:
            h += (16 + gap if titles else 0) + bh + gap
    if beside:                                  # (button's left, its middle, frame's top and bottom): left of it
        bl, bm, ft, fb = beside
        x = bl - 6 - w
        y = max(ft + 8, min(bm - h / 2, fb - 8 - h))
    if against:                                 # (frame's left, button's middle, frame's top and bottom): at its left
        fl, bm, ft, fb = against
        x = fl + 8
        y = max(ft + 8, min(bm - h / 2, fb - 8 - h))
    p.r(x + 1, y + 2, w, h, "#000000", rx=8, op=0.35)
    p.r(x, y, w, h, ASK_BG, "#4a4a4c", rx=8)  # a thin light edge: it stands apart on a dark page too
    ty = y + pad
    marks = {}
    if picture:
        # Nothing to choose: Download it as it is.
        p.r(x + pad, ty, inner, bh, ASK_BTN, ASK_EDGE, rx=6)
        p.t(x + w / 2, ty + bh / 2 + 5, "Download", 14, ASK_TEXT, "middle", bold=True)
        marks["Download"] = (x + pad, ty)
        ty += bh + gap
    else:
        if quality:
            # Quality: the page's own drop-down list (a <select>), the stream's choice as in Found on this page.
            if titles:
                p.t(x + pad, ty + 12, "Quality", 12, ASK_SOFT, bold=True)
                ty += 16 + gap
            p.r(x + pad, ty, inner, bh, ASK_BTN, ASK_EDGE, rx=6)
            p.t(x + pad + 10, ty + bh / 2 + 5, quality, 13, ASK_TEXT, bold=True, maxw=inner - 34)
            p.path(f"M{x+w-pad-20},{ty+bh/2-3} l5,6 l5,-6", stroke=ASK_TEXT, sw=1.8)
            marks["Quality"] = (x + pad, ty)
            ty += bh + gap
        for ln in lines:
            p.t(x + pad, ty + 12, ln, 12, ASK_SOFT, bold=True)
            ty += 16
        if lines:
            ty += gap
        for r in range(rows):
            for k in range(min(2, len(formats) - r * 2)):
                f = formats[r * 2 + k]
                bx = x + pad + k * (col + gap)
                off = f in dim
                p.r(bx, ty, col, bh, ASK_BTN, ASK_EDGE, rx=6, op=0.45 if off else None)
                p.t(bx + col / 2, ty + bh / 2 + 5, f, 13, ASK_TEXT if not off else "#8a8a8c", "middle", bold=True)
                marks[f] = (bx, ty)
            ty += bh + gap
    p.l(x + pad, ty, x + w - pad, ty, "#5a5a5c", 1)
    ty += 1 + gap
    for k, s in enumerate(("Cancel", "Hide")):
        bx = x + pad + k * (col + gap)
        p.r(bx, ty, col, bh, ASK_BTN, ASK_EDGE, rx=6)
        p.t(bx + col / 2, ty + bh / 2 + 5, s, 14, ASK_TEXT, "middle", bold=True)
    return dict(x=x, y=y, w=w, h=h, mp3=next((v for k, v in marks.items() if k.startswith("MP3")), None), marks=marks)


def helper_button(p, bx, by):
    # Herb's DM's own icon (extension/icons/icon-32.png, the app's tile), 30 px in the 44 px button (content.js #dm).
    p.r(bx, by, 44, 44, "#1c1c1e", "#d8d8d8", rx=6, op=0.9)
    app_icon(p, bx + 22, by + 22, 30, shape="rsquare")


def video_page(p, X, Y, button=True):
    """A page in the browser with a video the page plays, and the helper's button on it (Part I §13)."""
    c = p.c
    page_with_bar(p, X, Y)
    vx, vy, vw, vh = X + 20, Y + SB + 234, PW - 40, 180
    p.r(vx, vy - 8, vw, vh + 60, c["bg"])
    p.r(vx, vy, vw, vh, "#202124", rx=8)
    p.g("play", vx + vw / 2, vy + vh / 2, "#9a9a9a", 1.4)
    p.r(vx + 12, vy + vh - 18, vw - 24, 4, "#5a5a5a", rx=2)
    p.r(vx + 12, vy + vh - 18, 70, 4, "#d0d0d0", rx=2)
    # The helper's button on a touch screen: 44 px, level with the video's middle, its near edge 48 px right of it
    # (content.js place(), BESIDE; approved 2026-12-03, design/reviews.md).
    bx, by = vx + vw / 2 + 48, vy + vh / 2 - 22
    if button:
        helper_button(p, bx, by)
    return bx, by


def picture_page(p, X, Y):
    """A page with a picture, and the helper's button on it."""
    c = p.c
    page_with_bar(p, X, Y)
    vx, vy, vw, vh = X + 20, Y + SB + 234, PW - 40, 180
    p.r(vx, vy - 8, vw, vh + 60, c["bg"])
    p.r(vx, vy, vw, vh, "#7d8fa6", rx=8)
    p.path(f"M{vx+30},{vy+vh-30} l70,-80 l50,50 l40,-35 l90,65 Z", "#5f7189")
    p.circ(vx + 240, vy + 50, 18, "#c9d3e0")
    bx, by = vx + vw / 2 + 48, vy + vh / 2 - 22
    helper_button(p, bx, by)
    return bx, by


def helper_formats(c):
    p = new_pic(c, 6)
    Y = PY
    X = px(0)
    q = "Highest"
    phone(p, X, Y, cap(c, "A tap on the helper: Quality, Download as"))
    bx, by = video_page(p, X, Y)
    o = helper_popup(p, X, bx + 22, by + 50, quality=q)
    p.badge(o["x"] + 2, o["y"] + 2, 110)
    gesture_bar(p, X, Y)
    X = px(1)
    phone(p, X, Y, cap(c, "A whole WebM file: a tap on MP3 says why"))
    bx, by = video_page(p, X, Y)
    o = helper_popup(p, X, bx + 22, by + 50, explained=True, dim=("MP3 audio",))
    p.badge(o["x"] + o["w"] - 2, o["mp3"][1] + 18, 109)
    p.badge(o["x"] + 2, o["y"] + 2, 109)
    gesture_bar(p, X, Y)
    X = px(2)
    phone(p, X, Y, cap(c, "A picture: Download, Cancel, Hide"))
    bx, by = picture_page(p, X, Y)
    o = helper_popup(p, X, bx + 22, by + 50, picture=True)
    p.badge(o["x"] + 2, o["y"] + 2, 110)
    gesture_bar(p, X, Y)
    X = px(3)
    phone(p, X, Y, cap(c, "A short framed player, one quality: beside"))
    bx, by = video_page(p, X, Y)
    vy = Y + SB + 234
    o = helper_popup(p, X, bx + 22, by + 50, beside=(bx, by + 22, vy, vy + 180))
    p.badge(o["x"] + 2, o["y"] + 2, 110)
    gesture_bar(p, X, Y)
    X = px(4)
    phone(p, X, Y, cap(c, "Too small around it: the button moves beside"))
    video_page(p, X, Y, button=False)
    # A small frame of its own (MDN's output frame: 300 × 200, a 250 px video): no room above, below or beside.
    fx, fy, fw, fh = X + 30, vy - 8, 300, 200
    p.r(X + 20, vy - 8, PW - 40, 240, c["bg"])
    p.r(fx, fy, fw, fh, c["bg"], c["line"], rx=4)
    p.r(fx + 12, fy + 30, 250, 140, "#6b5a4a", rx=2)
    home = fx + 12 + 125 + 48
    by = fy + 30 + 70 - 22
    o = helper_popup(p, X, home + 22, by + 50, against=(fx, by + 22, fy, fy + fh))
    helper_button(p, o["x"] + o["w"] + 6, by)
    p.badge(o["x"] + 2, o["y"] + 2, 110)
    gesture_bar(p, X, Y)
    X = px(5)
    phone(p, X, Y, cap(c, "A short framed player with Quality shown: the titles drop"))
    bx, by = video_page(p, X, Y)
    # A framed player about 200 px high (Vimeo's frame on a page): Quality, the formats, Cancel and Hide fit in it
    # only without the two titles (content.js #ask.compact), so its pop-up drops them and stays inside the frame.
    fy, fh = vy - 10, 200
    p.r(X + 20, fy, PW - 40, fh, "#202124", rx=8)
    p.g("play", X + PW / 2, fy + fh / 2, "#9a9a9a", 1.4)
    p.r(X + 32, fy + fh - 18, PW - 64, 4, "#5a5a5a", rx=2)
    p.r(X + 32, fy + fh - 18, 70, 4, "#d0d0d0", rx=2)
    by = fy + fh / 2 - 22
    helper_button(p, bx, by)
    o = helper_popup(p, X, bx + 22, by + 50, beside=(bx, by + 22, fy, fy + fh), quality=q, titles=False)
    p.badge(o["x"] + 2, o["y"] + 2, 110)
    gesture_bar(p, X, Y)
    save(p, "helper-formats")


# --------------------------------------------------------------------------------------------------------
# Round 2: the pictures the first draft had not redrawn, and Spanish and large text.

ROW_MENU = [("open", "Open file"), ("share", "Share file"), ("link", "Share link"), None,
            ("listremove", "Remove…"), ("trash", "Move to trash…"), ("emptytrash", "Delete…")]


def row_menu_at(p, X, Y, k):
    """Row k's menu, held down: it opens under the row, or ends just above it where the list has no room below.
    Open file and Share file are dimmed until the file is there. Returns the menu's box."""
    c = p.c
    tops = rows_top(ROWS)
    y0 = Y + SB + TITLE + 50 + SELALL
    top, bot = y0 + tops[k], y0 + tops[k + 1]
    done = ROWS[k][3] == "done"
    w = 214
    h = 8 + sum(9 if it is None else 40 for it in ROW_MENU) + 8
    mx = X + NX - 8
    my = bot + 2 if bot + 2 + h <= Y + PH - NAV - EROW - 8 else top - h - 2
    p.r(mx + 2, my + 3, w, h, "#00000022", rx=10)
    p.r(mx, my, w, h, c["sheet"], c["line"], rx=10, sw=0.8)
    y = my + 8
    for it in ROW_MENU:
        if it is None:
            p.l(mx, y + 4, mx + w, y + 4, c["line"])
            y += 9
            continue
        col = c["off"] if (not done and it[1] in ("Open file", "Share file")) else c["text"]
        p.g(it[0], mx + 26, y + 20, col, 0.85)
        p.t(mx + 52, y + 25, it[1], 15, col)
        y += 40
    return mx, my, w, h


def row_menu(c):
    """Long press opens the download's menu and selects nothing (2026-12-18: "tap to open and tap n hold for
    options"; the menu's items as asked on 2026-12-03: "open file, share file, share link"). Selecting is the
    row's check circle and the Select all row."""
    p = new_pic(c, 2)
    Y = PY
    for i, k in enumerate((5, 3)):
        X = px(i)
        phone(p, X, Y, cap(c, ("Long press on a finished download: its menu",
                               "Long press on an unfinished one: nothing to open yet")[i]))
        downloads_tab(p, X, Y, badges=False, pressed=k)
        mx, my, w, h = row_menu_at(p, X, Y, k)
        if i == 0:
            p.nb(mx + w - 4, my + 4, 3)
            p.nb(mx + w - 4, my + h - 3 * 40 - 4, 32)
            p.nb(X + 150, Y + SB + TITLE + 50 + 14, 34)
        gesture_bar(p, X, Y)
    save(p, "row-menu")


THUMB_ROWS = [("JPG", "harbour-sunset.jpg", "4.8 MB · Finished 10:02", "done", None, None, "#c77b3b"),
              ("MP4", "lecture-recording-week-8.mp4", "1.0 GB · Finished 09:40", "done", None, None, "#3b6c8f"),
              ("MP3", "podcast-episode-211.mp3", "62 MB · Finished yesterday", "done", None, None, "#7a4d9a"),
              ("PDF", "annual-report-2025.pdf", "3.1 MB · Finished Nov 30", "done", None, None, None),
              ("ZIP", "photos-backup-october.zip", "2.1 GB · Finished Nov 29", "done", None, None, None)]


def list_thumbnails(c):
    """Settings ▸ Files ▸ Show thumbnails (on): a finished picture, video or song with a cover shows a 40 dp picture
    in place of its icon; the others keep their icon, centred in the same 40 dp."""
    p = new_pic(c, 3)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Show thumbnails on: pictures in the list"))
    thumbs_screen(p, X, Y, None)
    X = px(2)
    phone(p, X, Y, cap(c, "A picture's thumbnail tapped: selected"))
    thumbs_screen(p, X, Y, 0)
    X = px(1)
    phone(p, X, Y, cap(c, "Settings ▸ Files ▸ Show thumbnails"))
    status_bar(p, X, Y)
    title_row(p, X, Y, "Settings")
    y = Y + SB + TITLE + 4
    p.t(X + 16, y + 26, "Files", 13, c["acc"], bold=True)
    y += 36
    for lab, on, desc in (("Look for checksum files", True, None), ("Keep the server's date", False, None),
                          ("Show thumbnails", True, "Pictures, videos and songs show a small picture")):
        p.t(X + 16, y + 28, lab, 15)
        if desc:
            p.t(X + 16, y + 47, desc, 12, c["dim"], maxw=PW - 96)
        p.r(X + PW - 64, y + 20, 44, 24, c["acc"] if on else c["btn"], rx=12)
        p.circ(X + PW - 32 if on else X + PW - 52, y + 32, 9, "#ffffff")
        y += 62 if desc else 48
    p.nb(X + PW - 74, y - 58, 12)
    gesture_bar(p, X, Y)
    save(p, "list-thumbnails")


def thumbs_screen(p, X, Y, sel):
    """Downloads with thumbnails on; sel is the index of the one selected row, or None."""
    c = p.c
    if sel is None:
        status_bar(p, X, Y, notif=False)
        downloads_title(p, X, Y, "Nothing downloading · Queue stopped", "qstart")
    else:
        status_bar(p, X, Y, c["chipsel"], notif=False)
        title_row(p, X, Y, "1 selected", lead="close", fill=c["chipsel"])
    chips(p, X, Y + SB + TITLE + 8, [("All", 5), ("Downloading", 0), ("Paused", 0), ("Finished", 5)], 0)
    y = Y + SB + TITLE + 50
    p.l(X, y, X + PW, y, c["line"], 0.8)
    y = select_all_row(p, X, y, "none" if sel is None else "some", cx=CK_X, tx=NX)
    for i, (ft, name, line2, st, prog, ctrl, thumb) in enumerate(THUMB_ROWS):
        on = i == sel
        h = row(p, X, y, ft, name, line2, st, prog, ctrl, checked=on)
        if thumb and not on:
            t, x0 = y + h / 2 - 20, X + IC_X - 20   # the picture takes the icon's place, centred like it
            p.r(x0, t, 40, 40, c["chipsel"] if on else c["bg"])
            p.r(x0, t, 40, 40, thumb, rx=8)
            p.path(f"M{x0+2},{t+36} L{x0+16},{t+20} L{x0+26},{t+30} L{x0+32},{t+24} L{x0+38},{t+36} Z", "#ffffff55")
        y += h
    if sel is None:
        p.nb(X + 12, Y + SB + TITLE + 50 + SELALL + 14, 3)
        p.nb(X + 150, Y + SB + TITLE + 50 + 14, 34)
        downloads_tab_bottom(p, X, Y)
    else:
        action_bottom(p, X, Y, SEL_ITEMS_FIN, fill=c["chipsel"], mid="new")
    gesture_bar(p, X, Y)


def full_screen(c):
    """☰ ▸ Full screen (2026-12-03: "a minimal or fullscreen mode on the browser mode to be able to access
    webpage controls without having them obscured by HDM's own ui"): the tile, the page alone with ⤡, and back."""
    p = new_pic(c, 4)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "☰ on a page: Full screen, the last tile"))
    page_with_bar(p, X, Y, found=None)
    scrim(p, X, Y)
    top = menu_sheet(p, X, Y, kind="web", badges=False)
    fy = top + 26 + MENU_GH * 3
    p.r(X + 8 + 2, fy + 2, (PW - 16) / 4 - 4, MENU_GH - 6, stroke=c["acc"], rx=12, sw=1.6)
    p.nb(X + (PW - 16) / 4 + 6, fy + 4, 27)
    gesture_bar(p, X, Y)
    for k in (1, 2):
        X = px(k)
        phone(p, X, Y, cap(c, ("Full screen: the page alone, ⤡ to come back", "Long press on ⤡")[k - 1]))
        p.r(X, Y, PW, PH, c["bg"], rx=24)
        web_page(p, X, Y, dy=PAGE - 30)
        for i in range(6):
            p.r(X + 20, Y + 560 + 22 * i, (PW - 40) * (0.9 - 0.08 * (i % 3)), 10, c["surf"], rx=4)
        bx, by = X + PW - 30, Y + PH * 0.42
        p.circ(bx, by, 20, c["tip"] + "aa")
        p.g("exitfull", bx, by, c["tiptext"], 0.9)
        if k == 1:
            p.t(bx - 30, by + 40, "drag up or down", 11, c["faint"], "end", italic=True)
            p.nb(bx - 22, by - 22, 27)
        else:   # its tooltip, the label over what it does (my convention 9)
            tooltip(p, X + PW - 8, by - 30, ["Leave full screen", "show the address bar and the buttons again"],
                    point=bx)
            p.nb(bx - 22, by + 18, 29)
    X = px(3)
    phone(p, X, Y, cap(c, "⤡, Back or a swipe from an edge: bars back"))
    page_with_bar(p, X, Y)
    gesture_bar(p, X, Y)
    save(p, "full-screen")


FOUND_FILES = [("PNG", "donate.png", "51 KB · commons.example.org", "#4f8fc0", True),
               ("GIF", "donate.gif", "223 KB · commons.example.org", None, False),
               ("PDF", "brochure-2026.pdf", "1.4 MB · commons.example.org", None, False)]


def found_files(c):
    """Found on this page ▸ Files on this page: a checkbox, a 40 dp thumbnail (else the type's icon), the type's badge
    before the name, size · server, ✕; the At least filter [22]."""
    p = new_pic(c, 1)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Found on this page: files with thumbnails"))
    page_with_bar(p, X, Y, found=None)
    scrim(p, X, Y)
    h = 64 + 52 + 64 * len(FOUND_FILES) + 70
    ys = sheet_top(p, X, Y + PH - INSET - h)
    p.t(X + 20, ys - 18, f"Found on this page ({len(FOUND_FILES)})", 19, bold=True)
    p.t(X + PW - 20, ys - 18, "Delete all", 14, c["acc"], "end", bold=True)
    p.t(X + 20, ys + 30, "Files on this page", 13.5, c["acc"], bold=True)
    p.r(X + PW - 150, ys + 10, 130, 32, stroke=c["frame"], rx=16, sw=1)
    p.t(X + PW - 136, ys + 31, "At least: any", 13)
    p.g("chev", X + PW - 34, ys + 26, c["dim"], 0.6)
    y = ys + 52
    for ft, name, sub, thumb, on in FOUND_FILES:
        p.r(X + 16, y + 22, 20, 20, c["acc"] if on else "none", c["acc"] if on else c["dim"], rx=3, sw=2)
        if on:
            p.g("check", X + 26, y + 32, "#ffffff", 0.6)
        if thumb:
            p.r(X + 48, y + 12, 40, 40, thumb, rx=8)
        else:
            p.r(X + 48, y + 12, 40, 40, c["btn"], rx=8)
            p.ftile(X + 68, y + 30, ft)
        bw = tw(ft, 10.5) + 12
        p.r(X + 98, y + 14, bw, 18, c["chipsel"], rx=4)
        p.t(X + 104, y + 27, ft, 10.5, bold=True)
        p.t(X + 104 + bw, y + 28, name, 15, maxw=PW - 150 - bw)
        p.t(X + 98, y + 48, sub, 12.5, c["dim"], maxw=PW - 150)
        p.g("close", X + PW - 30, y + 32, c["dim"], 0.75)
        y += 64
    p.t(X + 20, y + 40, "1 selected", 14, bold=True)
    button(p, X + PW - 236, y + 18, "Add to queue", "outlined", w=116)
    button(p, X + PW - 112, y + 18, "Download", "filled", w=96)
    p.nb(X + PW - 100, ys - 40, 22)
    gesture_bar(p, X, Y)
    save(p, "found-files")


# Spanish (the app's own es.json words) and the phone's largest text (font scale 2.0): nothing cut, nothing over
# anything; rows and bars grow, words wrap.
WORDS = {
    "en": dict(dl="Downloads", status="2 active · 9.3\u00a0MB/s · 2 waiting",
               chips=[("All", 12), ("Downloading", 2), ("Paused", 4)],
               rows=[("ubuntu-24.04.2-desktop-amd64.iso", "1.9\u00a0GB / 4.0\u00a0GB · 6.2\u00a0MB/s · 6\u00a0min left", "pause"),
                     ("Big Buck Bunny 1080p.mp4", "84\u00a0MB / 690\u00a0MB · 3.1\u00a0MB/s · 3\u00a0min left", "pause"),
                     ("blender-4.3-linux-x64.tar.xz", "Waiting · 380\u00a0MB", "play")],
               trashhint="Files stay here until you delete them permanently or empty the trash. Restore puts a file "
                         "back in its folder and its download back in the list.",
               trash="Trash", trashsub="3\u00a0files · 4.1\u00a0GB",
               trashrows=[("photos-backup-october.zip", "2.1\u00a0GB · from Download · deleted Nov 30"),
                          ("screen-recording-draft.mp4", "1.9\u00a0GB · from Download · deleted Nov 29"),
                          ("notes-backup.tar", "120\u00a0MB · from Backups · deleted Nov 20")],
               trashcmd=[("retry", "Restore"), ("emptytrash", "Delete permanently"), ("deletesweep", "Empty trash")],
               sel="2\u00a0selected", selall="Select all", deselall="Deselect all",
               selcmd=[("play", "Resume"), ("pause", "Pause"), ("listremove", "Remove"), ("trash", "Trash"),
                       ("emptytrash", "Delete"), ("more", "More")]),
    "es": dict(dl="Descargas", status="2 activas · 9,3\u00a0MB/s · 2\u00a0en\u00a0espera",
               chips=[("Todas", 12), ("Descargando", 2), ("En pausa", 4)],
               rows=[("ubuntu-24.04.2-desktop-amd64.iso", "1,9\u00a0GB / 4,0\u00a0GB · 6,2\u00a0MB/s · faltan 6\u00a0min", "pause"),
                     ("Big Buck Bunny 1080p.mp4", "84\u00a0MB / 690\u00a0MB · 3,1\u00a0MB/s · faltan 3\u00a0min", "pause"),
                     ("blender-4.3-linux-x64.tar.xz", "En espera · 380\u00a0MB", "play")],
               trashhint="Los archivos se quedan aquí hasta que los elimines definitivamente o vacíes la papelera. "
                         "Restaurar devuelve un archivo a su carpeta y su descarga a la lista.",
               trash="Papelera", trashsub="3\u00a0archivos · 4,1\u00a0GB",
               trashrows=[("photos-backup-october.zip", "2,1\u00a0GB · de Download · eliminado el 30 nov"),
                          ("screen-recording-draft.mp4", "1,9\u00a0GB · de Download · eliminado el 29 nov"),
                          ("notes-backup.tar", "120\u00a0MB · de Backups · eliminado el 20 nov")],
               trashcmd=[("retry", "Restaurar"), ("emptytrash", "Eliminar definitivamente"),
                         ("deletesweep", "Vaciar papelera")],
               sel="2\u00a0seleccionadas", selall="Seleccionar todo", deselall="Deseleccionar todo",
               selcmd=[("play", "Reanudar"), ("pause", "Pausar"), ("listremove", "Quitar"), ("trash", "Papelera"),
                       ("emptytrash", "Eliminar"), ("more", "Más")]),
}


def wrapc(s, size, maxw):
    """wrap(), and a word wider than the line (a file name) breaks after a '-', '.' or '_', else anywhere."""
    out = []
    for ln in wrap(s, size, maxw):
        while tw(ln, size) > maxw:
            cut = len(ln) - 1
            while cut > 1 and tw(ln[:cut], size) > maxw:
                cut -= 1
            soft = max(ln.rfind(ch, 0, cut) for ch in "-._ ")
            cut = soft + 1 if soft > cut // 2 else cut
            out.append(ln[:cut])
            ln = ln[cut:]
        out.append(ln)
    return out


def lines_at(p, x, y, s, size, maxw, col=None, bold=False, gap=1.28):
    """Wrapped text from y (its first baseline at y + size); returns the y under its last line."""
    ls = wrapc(s, size * (1.1 if bold else 1.0), maxw)
    for i, ln in enumerate(ls):
        p.t(x, y + size + size * gap * i, ln, size, col, bold=bold)
    return y + size * 0.35 + size * gap * len(ls)


def big_top(p, X, Y, title, sub, f, lead="arrow", fill=None, right=None):
    """A top app bar that grows with the text: the title and its line wrap instead of being cut."""
    c = p.c
    y0 = Y + SB
    tx = X + (56 if lead else 20)
    maxw = X + PW - 16 - tx - (right or 0)
    ts = (20 if not sub else 17) * f
    under = lead and f > 1 and tw(title.replace(" ", "\u00a0"), ts * 1.1) > maxw   # too wide beside ←/✕: the title goes
    ty = y0 + 6                                                          # under it whole, the bar grows
    if under:   # and if it still won't fit whole, it shrinks to its line (autosize), never breaks
        tx, maxw, ty = X + 16, PW - 28 - (right or 0), y0 + 44
        while tw(title.replace(" ", "\u00a0"), ts * 1.2) > maxw:
            ts -= 1
    h = (ty - y0) + 4 + ts * 1.28 * len(wrap(title, ts * 1.1, maxw))
    if sub:
        h += 12.5 * f * 1.28 * len(wrap(sub, 12.5 * f, maxw))
    h = max(TITLE, h + 12)
    p.r(X, y0, PW, h, fill or c["hdr"])
    if lead:
        p.g(lead, X + 26, y0 + 26, c["text"], 0.9)
    y = lines_at(p, tx, ty, title, ts, maxw, bold=True)
    if sub:
        lines_at(p, tx, y - 4, sub, 12.5 * f, maxw, c["dim"])
    return y0 + h


def big_commands(p, X, Y, cmds, f, fill=None, dim=()):
    """Commands at the foot, icon over word; with no room for a word in its share they go two lines of three."""
    c = p.c
    def fits(n):
        return all(tw(word, 11.5 * f) <= PW / n - 8 for _, w in cmds for word in w.split())
    per = next((n for n in (len(cmds), 3, 2, 1) if n <= len(cmds) and fits(n)), 1)
    if per == len(cmds) and any(tw(w, 11.5 * f) > PW / per - 8 for _, w in cmds) and len(cmds) > 3:
        per = 3
    rows = [cmds[i:i + per] for i in range(0, len(cmds), per)]
    cw = PW / per
    hs = [34 + max(len(wrap(w, 11.5 * f, cw - 8)) for _, w in r) * 11.5 * f * 1.25 + 8 for r in rows]
    top = Y + PH - NAV - sum(hs)
    p.r(X, top, PW, Y + PH - top - 24, fill or c["hdr"])
    p.r(X, Y + PH - 40, PW, 40, fill or c["hdr"], rx=24)
    p.l(X, top, X + PW, top, c["line"], 0.8)
    y = top
    for r, hh in zip(rows, hs):
        for i, (ic, w) in enumerate(r):
            cx = X + (PW - cw * len(r)) / 2 + cw * i + cw / 2   # a shorter last row is centred, as built
            col = c["off"] if w in dim else c["text"]
            p.g(ic, cx, y + 18, col, 0.85)
            for j, ln in enumerate(wrap(w, 11.5 * f, cw - 8)):
                p.t(cx, y + 34 + 11.5 * f + 11.5 * f * 1.25 * j, ln, 11.5 * f, col, anchor="middle")
        y += hh
    return top


def big_select_all(p, X, y, f, state, word, cx=32, tx=60):
    """select_all_row() at any text size: the word wraps rather than cut, and the row grows."""
    c = p.c
    lines = wrap(word, 15 * f * 1.1, PW - tx - 16)
    h = max(SELALL, 16 + 15 * f * 1.28 * len(lines))
    p.r(X, y, PW, h, c["bg"])
    if state == "none":
        p.circ(X + cx, y + h / 2, 13, stroke=c["dim"])
    else:
        p.circ(X + cx, y + h / 2, 14, c["acc"])
        p.g("check" if state == "all" else "minus", X + cx, y + h / 2, on_acc(p), 0.9 if state == "all" else 0.8)
    ty = y + h / 2 - 15 * f * 1.28 * (len(lines) - 1) / 2 + 15 * f * 0.36
    for k, ln in enumerate(lines):
        p.t(X + tx, ty + 15 * f * 1.28 * k, ln, 15 * f, bold=True)
    p.l(X, y + h, X + PW, y + h, c["line"], 0.8)
    return y + h


def big_rows(p, X, y, rows, f, bottom, checked=(), bar=True, circles=False):
    """Rows at any text size: the tick in place of the icon once picked. Downloads (circles=True) keep Pause /
    Resume while selecting."""
    c = p.c
    for i, (name, line2, ctrl) in enumerate(rows):
        if circles:
            nx, right = X + NX, X + PW - (60 if ctrl else 16)
        else:
            nx, right = X + 60, X + PW - (60 if ctrl and not checked else 16)
        h = 16 + 15 * f * 1.28 * len(wrapc(name, 15 * f, right - nx)) + (8 if bar else 2) + 12.5 * f * 1.28 * len(
            wrapc(line2, 12.5 * f, right - nx)) + 12
        if y + h > bottom:
            break
        on = i in checked
        p.r(X, y, PW, h, c["chipsel"] if on else c["bg"])
        if circles and not on:
            p.ftile(X + IC_X, y + h / 2 - 2, name.rsplit(".", 1)[-1].upper()[:3])
        elif circles:
            check_circle(p, X + CK_X, y + h / 2, True)
        elif checked:
            p.circ(X + 32, y + h / 2, 14 if on else 13, c["acc"] if on else "none", None if on else c["dim"])
            if on:
                p.g("check", X + 32, y + h / 2, on_acc(p), 0.9)
        else:
            p.ftile(X + 32, y + h / 2 - 2, name.rsplit(".", 1)[-1].upper()[:3])
        yy = lines_at(p, nx, y + 8, name, 15 * f, right - nx)
        if bar:   # downloads have their bar; the trash's files have none
            p.r(nx, yy + 2, right - nx, 4, c["wait"], rx=2)
        lines_at(p, nx, yy + (6 if bar else 0), line2, 12.5 * f, right - nx, c["dim"])
        if ctrl and (circles or not checked):
            p.circ(X + PW - 32, y + h / 2, 20, c["btn"])
            p.g(ctrl, X + PW - 32, y + h / 2, c["text"], 0.8)
        p.l(nx, y + h, X + PW, y + h, c["line"], 0.8)
        y += h
    return y


def big_chips(p, X, y, items, f):
    c = p.c
    x = X + 12
    h = 32 + (f - 1) * 16
    for i, (label, n) in enumerate(items):
        s_ = f"{label}  {n}"
        w = tw(s_, 13 * f) + 28
        p.r(x, y, w, h, c["chipsel"] if i == 0 else c["chip"], c["line"], rx=8)
        p.t(x + 14, y + h / 2 + 4.5 * f, s_, 13 * f, bold=(i == 0))
        x += w + 8
    p.r(X + PW - 24, y - 2, 24, h + 4, c["bg"], op=0.75)
    return y + h + 10


def spanish_large(c):
    """Downloads, a pushed screen with its commands, and selection mode, each in Spanish and at the largest text."""
    p = new_pic(c, 6)
    Y = PY
    for i, (lang, f, what) in enumerate((("es", 1.0, "dl"), ("es", 2.0, "dl"), ("es", 1.0, "trash"),
                                          ("es", 2.0, "trash"), ("es", 1.0, "sel"), ("es", 2.0, "sel"))):
        W = WORDS[lang]
        X = px(i)
        label = "Spanish" if f == 1.0 else "Spanish at 200%"
        name = {"dl": "Downloads", "trash": "Trash (pushed)", "sel": "selection"}[what]
        phone(p, X, Y, cap(c, f"{label}: {name}"))
        global MODE
        if what == "dl":
            MODE = "home"
            o_top = Y + PH - NAV - EROW
            status_bar(p, X, Y, notif=True)
            y = big_top(p, X, Y, W["dl"], W["status"], f, lead=None, right=48)
            qy = Y + SB + 26
            p.g("search", X + PW - 28, qy, c["text"], 0.9)   # Search alone; Start / Stop queue is in the row
            y = big_chips(p, X, y + 8, W["chips"], f)
            p.l(X, y, X + PW, y, c["line"], 0.8)
            y = big_select_all(p, X, y, f, "none", W["selall"], cx=CK_X, tx=NX)
            big_rows(p, X, y, W["rows"], f, o_top, circles=True)
            bottom(p, X, Y, 0)
            button_row(p, X, Y, mid="new")
            p.nb(X + PW - 16, y - 10, 30)
        elif what == "trash":
            MODE = "pushed"
            status_bar(p, X, Y)
            y = big_top(p, X, Y, W["trash"], W["trashsub"], f)
            y = big_select_all(p, X, y, f, "none", W["selall"])
            top = big_commands(p, X, Y, W["trashcmd"], f, dim={w for _, w in W["trashcmd"][:2]})   # nothing picked
            yr = big_rows(p, X, y, [(n, l2, None) for n, l2 in W["trashrows"]], f, top, bar=False)
            hint = wrap(W["trashhint"], 12.5 * f, PW - 32)
            if yr + 16 + 12.5 * f * 1.4 * len(hint) < top - 8:   # the hint where it fits above the commands
                for k, ln in enumerate(hint):
                    p.t(X + 16, yr + 16 + 12.5 * f + 12.5 * f * 1.4 * k, ln, 12.5 * f, c["faint"], italic=True)
            p.nb(X + PW - 16, top + 8, 30)
        else:
            MODE = "pushed"
            status_bar(p, X, Y, c["chipsel"], notif=True)
            y = big_top(p, X, Y, W["sel"], None, f, lead="close", fill=c["chipsel"])
            top = big_commands(p, X, Y, W["selcmd"], f, fill=c["chipsel"])
            y = big_chips(p, X, y + 8, W["chips"], f)
            y = big_select_all(p, X, y, f, "some", W["selall"], cx=CK_X, tx=NX)
            big_rows(p, X, y, W["rows"], f, top, checked={0, 1}, circles=True)
            p.nb(X + PW - 16, top + 8, 30)
        gesture_bar(p, X, Y)
    save(p, "spanish-large")


def found_move(c):
    """2026-12-18: Found on this page only as the 40 dp circle (the labelled button retired); it can be dragged
    anywhere over the page and snaps back into its home spot when let go near it [22, 34]. Three phones: at rest at
    home; mid-drag, lifted, with home shown as a dashed ring inside its snap reach; let go near home, snapped in."""
    p = new_pic(c, 3, extra_h=22)
    Y = PY
    SNAP = 64                                   # snap reach around home, from the circle's centre (dp)

    def home(X, top):                           # 12 dp from the right, 8 dp above the bars
        return X + PW - 12 - 20, top - 8 - 20

    def lifted(cx, cy, n):                      # the dragged circle: 1.1x and a soft shadow under it
        fid = p.uid()
        p.o.append(f'<defs><filter id="{fid}" x="-80%" y="-80%" width="260%" height="260%">'
                   f'<feDropShadow dx="0" dy="5" stdDeviation="5" flood-color="#000" '
                   f'flood-opacity="{0.6 if c["name"] == "dark" else 0.3}"/></filter></defs>')
        p.o.append(f'<g transform="translate({cx},{cy}) scale(1.1) translate({-cx},{-cy})">')
        p.o.append(f'<g filter="url(#{fid})">')
        p.circ(cx, cy, 20, c["acc"] if n else c["bg"])
        p.o.append('</g>')
        found_fab(p, cx, cy, n)
        p.o.append('</g>')

    def line2(X, s):
        o, p.o = p.o, p.late
        p.t(X + PW / 2, Y + PH + 62, s, 12.5, c["faint"], "middle")
        p.o = o

    # 1. at rest at home
    X = px(0)
    phone(p, X, Y, cap(c, "At rest at home; a tap opens the sheet"))
    o = page_with_bar(p, X, Y, found=68)
    hx, hy = o["found"]
    p.nb(hx - 36, hy, 34)
    p.nb(X + PW - 14, o["top"] - 70, 22)
    gesture_bar(p, X, Y)
    line2(X, "12 dp from the right, 8 dp above the bars")

    # 2. mid-drag: lifted, home shown as a target ring inside its snap reach
    X = px(1)
    phone(p, X, Y, cap(c, "Dragged: lifted, home shown as a target"))
    o = page_with_bar(p, X, Y, found=None)
    hx, hy = home(X, o["top"])
    cid = p.uid()                               # the reach is drawn over the page only, never over the bars
    p.o.append(f'<defs><clipPath id="{cid}"><rect x="{X}" y="{Y + SB}" width="{PW}" height="{o["top"] - Y - SB}"/>'
               f'</clipPath></defs><circle cx="{hx}" cy="{hy}" r="{SNAP}" fill="{c["acc"]}" opacity="0.1" '
               f'clip-path="url(#{cid})"/>')
    p.circ(hx, hy, 21, stroke=c["acc"], sw=1.6, dash=True)
    dx, dy = X + 150, Y + 360
    p.o.append(f'<path d="M{hx},{hy} Q{hx - 10},{dy + 70} {dx + 22},{dy + 22}" fill="none" stroke="{c["faint"]}" '
               f'stroke-width="1.2" stroke-dasharray="2 5" stroke-linecap="round"/>')
    lifted(dx, dy, 68)
    o2, p.o = p.o, p.late                       # the fingertip below and right of the circle, clear of its glyph
    p.o.append(f'<ellipse cx="{dx + 26}" cy="{dy + 34}" rx="14" ry="18" transform="rotate(-25 {dx + 26} {dy + 34})" '
               f'fill="#9a9a9a" opacity="0.55"/>')
    p.o = o2
    p.nb(hx - 30, hy - SNAP + 4, 34)
    gesture_bar(p, X, Y)
    line2(X, "stays inside the page, never over the bars")

    # 3. let go near home: snapped in, the target gone
    X = px(2)
    phone(p, X, Y, cap(c, "Let go near home: it snaps in"))
    o = page_with_bar(p, X, Y, found=68)
    hx, hy = o["found"]
    gx, gy = hx - 62, hy - 46                    # where the finger let go, inside the 64 dp reach
    p.circ(gx, gy, 20, stroke=c["faint"], sw=1.2, dash=True)
    L = ((hx - gx) ** 2 + (hy - gy) ** 2) ** 0.5
    ux, uy = (hx - gx) / L, (hy - gy) / L
    sx, sy = gx + 23 * ux, gy + 23 * uy          # from just outside the ghost
    ex, ey = hx - 27 * ux, hy - 27 * uy          # to 7 dp outside the circle's edge
    k = 7
    hl = (ex - k * (ux * 0.87 - uy * 0.5), ey - k * (uy * 0.87 + ux * 0.5))
    hr = (ex - k * (ux * 0.87 + uy * 0.5), ey - k * (uy * 0.87 - ux * 0.5))
    p.path(f"M{sx:.1f},{sy:.1f} L{ex:.1f},{ey:.1f} M{hl[0]:.1f},{hl[1]:.1f} L{ex:.1f},{ey:.1f} L{hr[0]:.1f},{hr[1]:.1f}",
           stroke=c["dim"], sw=1.6)
    p.nb(hx - 4, hy - 44, 34)
    gesture_bar(p, X, Y)
    line2(X, "a short buzz; let go farther away, it stays there")
    save(p, "found-move")


def found_move_large(c):
    """Found on this page at font scale 1.3 with 99+ found, at home [22, 34]: the circle and its glyph keep their dp
    size; the badge's text grows (sp), and the badge with it. Beside the phone, its corner at twice the size."""
    FS = 1.3
    p = Pic(px(0) + PW + 30 + 260, PH + 90, c)
    Y = PY
    X = px(0)
    phone(p, X, Y, cap(c, "Font scale 1.3: 99+ at home"))
    o = page_with_bar(p, X, Y, found=120, fs=FS)
    hx, hy = o["found"]
    p.nb(hx - 36, hy, 34)
    gesture_bar(p, X, Y)
    o2, p.o = p.o, p.late                        # the corner at 2x, drawn over the page around the phone
    x0, y0, w, h = X + PW + 40, Y + PH - 330, 220, 220
    cid = p.uid()
    p.o.append(f'<defs><clipPath id="{cid}"><rect x="{x0}" y="{y0}" width="{w}" height="{h}" rx="14"/></clipPath></defs>')
    p.o.append(f'<g clip-path="url(#{cid})"><g transform="translate({x0 + w / 2},{y0 + h / 2 - 20}) scale(2) '
               f'translate({-hx},{-hy})">')
    page_with_bar(p, X, Y, found=120, fs=FS)
    p.o.append('</g></g>')
    p.r(x0, y0, w, h, stroke=c["frame"], rx=14, sw=1.2)
    p.t(x0 + w / 2, y0 + h + 22, "its corner at 2x", 13, c["dim"], "middle")
    p.o = o2
    save(p, "found-move-large")


def downloads_bar(c):
    """2026-12-10: + New download and Start / Stop queue the size of the others, ▶ or ■ by the queue's
    state, all aligned and sized like the browser tab's bar. Drawn as strips at the phone's 360 dp: Downloads' top
    app bar (🔍 alone), its bottom bar with the queue stopped and running, and a web page's bar under them; dashed
    lines mark the five 72 dp slots both bars share [4, 20, 33]."""
    LW = 190                           # the labels' column
    BX = 30 + LW                       # the strips' left edge
    W = BX + PW + 30
    gap, bar_h, top_h = 64, EROW, TITLE
    p = Pic(W, 30 + 34 + top_h + 3 * (gap + bar_h) + 134, c)
    fg = c["text"]
    slot = PW / 5
    cxs = [BX + slot * i + slot / 2 for i in range(5)]
    p.t(30, 40, "Downloads bar, proposal" + (" (dark)" if c["name"] == "dark" else ""), 16, fg, bold=True)
    p.t(30, 58, "a 360 dp phone; arrangement only, not final icons or spacing", 11.5, c["dim"])

    def label(y, title, lines):
        p.t(30, y + 16, title, 13, fg, bold=True)
        for i, s_ in enumerate(lines):
            p.t(30, y + 34 + 15 * i, s_, 11.5, c["dim"])

    def names(y, words):   # each slot's accessible name and tooltip title, under the strip (not drawn in the app)
        for cx, w in zip(cxs, words):
            p.t(cx, y, w, 10.5, c["dim"], "middle", italic=True)

    # A. Downloads' top app bar: the title over the status line, Search alone at its end [1, 19]
    y = 30 + 44
    label(y, "Downloads, top app bar", ["Search alone at its end;", "Start / Stop queue moved", "to the bottom bar"])
    p.r(BX, y, PW, top_h, c["hdr"], c["frame"], rx=12, sw=0.8)
    p.t(BX + 20, y + 22, "Downloads", 17, fg, bold=True)
    p.t(BX + 20, y + 41, "Queue stopped · 2 waiting", 12.5, c["dim"])
    sx = BX + PW - 28
    p.g("search", sx, y + top_h / 2, fg, 0.9)
    p.nb(BX + 4, y + 4, 1)
    p.nb(sx + 2, y - 4, 19)

    def slots(y):   # the five shared slots: 72 dp each, 48 dp high, 24 dp icons, no frames
        for i in range(1, 5):
            x = BX + slot * i
            p.o.append(f'<line x1="{x}" y1="{y + 6}" x2="{x}" y2="{y + bar_h - 6}" stroke="{c["faint"]}" '
                       f'stroke-width="0.8" stroke-dasharray="3 3"/>')

    def tray(cx, cy, n=TABS_N):
        p.r(cx - 11, cy - 11, 22, 22, stroke=fg, rx=5, sw=1.9)
        p.t(cx, cy + 4.5, str(n), 12, fg, "middle", bold=True)

    def dl_strip(y, running):
        p.r(BX, y, PW, bar_h, c["hdr"], c["frame"], rx=12, sw=0.8)
        slots(y)
        cy = y + bar_h / 2
        p.g("plus", cxs[0], cy, fg, 0.85)
        if running:   # ■ Stop queue (Material's Filled.Stop): a solid square, 12 of the 24 dp
            p.r(cxs[1] - 6, cy - 6, 12, 12, fg)
        else:         # ▶ Start queue (Material's Filled.PlayArrow): a solid triangle
            p.path(f"M{cxs[1]-4},{cy-7} L{cxs[1]+7},{cy} L{cxs[1]-4},{cy+7} Z", fg, fg, 1.2)
        p.g("globe", cxs[2], cy, fg, 0.95)
        tray(cxs[3], cy)
        p.g("menu", cxs[4], cy, fg)
        return cy

    # B. stopped: ▶
    y += top_h + gap
    bars_top = y
    label(y, "Downloads, bottom bar", ["queue stopped: the slot shows", "Start queue (play)"])
    cy = dl_strip(y, running=False)
    names(y + bar_h + 16, ["New download", "Start queue", "Browser", "Tabs", "Main menu"])
    p.nb(BX + PW - 6, y + 2, 4)
    p.nb(cxs[1] + 16, cy - 16, 33)
    # C. running: ■
    y += bar_h + gap
    label(y, "Downloads, bottom bar", ["queue running: the slot shows", "Stop queue (stop)"])
    cy = dl_strip(y, running=True)
    names(y + bar_h + 16, ["New download", "Stop queue", "Browser", "Tabs", "Main menu"])
    p.nb(cxs[1] + 16, cy - 16, 33)
    # D. a web page's bar, as built, for comparison [20]
    y += bar_h + gap
    label(y, "A web page, bottom bar", ["for comparison, as built;", "the address bar sits above it"])
    p.r(BX, y, PW, bar_h, c["hdr"], c["frame"], rx=12, sw=0.8)
    slots(y)
    cy = y + bar_h / 2
    p.g("back", cxs[0], cy, fg, 0.9)
    p.g("fwd", cxs[1], cy, c["off"], 0.9)
    dx = cxs[2]   # Downloads as built: Material's Outlined.MoveToInbox, a box with a tray at its foot, an arrow into it
    p.path(f"M{dx-9},{cy-9} L{dx+9},{cy-9} L{dx+9},{cy+9} L{dx-9},{cy+9} Z", stroke=fg, sw=1.8)
    p.path(f"M{dx-9},{cy+3} L{dx-4},{cy+3} Q{dx},{cy+7} {dx+4},{cy+3} L{dx+9},{cy+3}", stroke=fg, sw=1.6)
    p.l(dx, cy - 6, dx, cy + 1, fg, 1.8, "round")
    p.path(f"M{dx-3.5},{cy-2.5} L{dx},{cy+1} L{dx+3.5},{cy-2.5}", stroke=fg, sw=1.8)
    tray(cxs[3], cy)
    p.g("menu", cxs[4], cy, fg)
    names(y + bar_h + 16, ["Back", "Forward", "Downloads", "Tabs", "Main menu"])
    p.nb(BX + PW - 6, y + 2, 20)
    for k, s_ in enumerate(["Dashed lines: the five 72 dp slots both bars share (not drawn in the app). Names in italics:",
                            "each slot's accessible name and long-press tooltip. The middle slot switches page and",
                            "Downloads on both bars; the tab button and the Main menu keep their places.",
                            "With nothing waiting, Start queue stays enabled (as today). In selection mode the whole",
                            "row gives way to the selection commands (as today), so neither bar shows."]):
        p.t(30, y + bar_h + 46 + 15 * k, s_, 11.5, c["dim"])
    p.o.extend(p.late)
    name = "downloads-bar" + ("-dark" if c["name"] == "dark" else "")
    with open(os.path.join(OUT, name + ".svg"), "w") as f:
        f.write(p.svg())


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    if os.environ.get("ONLY") == "downloads-bar":
        for c in (LIGHT, DARK):
            downloads_bar(c)
        sys.exit(0)
    if os.environ.get("ONLY") == "found-move":
        for c in (LIGHT, DARK):
            found_move(c)
            found_move_large(c)
        sys.exit(0)
    for c in (LIGHT, DARK):
        main_screen(c)
        vpn(c)
        main_end(c)
        main_empty(c)
        search(c)
        selection(c)
        main_menu(c)
        add_sheet(c)
        add_links(c)
        detail(c)
        detail_info(c)
        settings(c)
        language(c)
        share(c)
        notification(c)
        trash(c)
        browser(c)
        browser_download(c)
        found_format(c)
        helper_formats(c)
        browser_menu(c)
        history(c)
        favorites(c)
        incognito(c)
        browser_tooltips(c)
        tabs_pic(c)
        tabs_more(c)
        tabs_modes(c)
        tabs_modes_more(c)
        find_reader(c)
        translate(c)
        long_press(c)
        prompts(c)
        prompts_more(c)
        server_login(c)
        new_tab(c)
        settings_browser(c)
        settings_browser_more(c)
        bar_tooltips(c)
        home_tooltips(c)
        downloads_bar(c)
        found_move(c)
        found_move_large(c)
        row_menu(c)
        list_thumbnails(c)
        full_screen(c)
        found_files(c)
        spanish_large(c)
        browse_more(c)
        about(c)
        delete(c)
        delete_done(c)
        quit_question(c)
        icon_sheet(c)
