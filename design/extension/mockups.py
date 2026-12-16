#!/usr/bin/env python3
"""Rough mockups of the browser extension's helper on a computer (Part I §13): the button on a page's video or
picture and the pop-up a click opens. Drawn with the Android mockups' pieces (design/android/phone/mockups.py),
since the pop-up is the same page drawing on both; a computer's button is 22 px. Light and dark (NAME.svg, NAME-dark.svg).
Usage: python3 mockups.py OUTDIR
"""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "android", "phone"))
import mockups as m  # noqa: E402

m.Pic.badge = m.Pic.nb  # the orange numbers here are rows of design/android/references.md, not the phone's elements

OUT = sys.argv[1] if len(sys.argv) > 1 else "."
WW, WH = 620, 560       # a browser window
DESK = ["MP4 video", "MP3 audio"]  # Download as on a computer (content.js FORMAT_ROWS)
m.FORMATS = DESK        # every pop-up drawn here is a computer's
TOP = 74                # its tab strip and address bar


def window(p, X, Y, caption):
    c = p.c
    p.r(X, Y, WW, WH, c["bg"], c["frame"], rx=10)
    p.r(X, Y, WW, 36, c["hdr"], rx=10)
    p.r(X, Y + 26, WW, 10, c["hdr"])
    for i, col in enumerate(("#ec6a5e", "#f4bf4f", "#61c554")):
        p.circ(X + 18 + i * 20, Y + 18, 6, col)
    p.r(X + 84, Y + 6, 190, 30, c["bg"], rx=8)
    p.t(X + 98, Y + 26, "Ubuntu 24.04.2 LTS", 12, c["text"], maxw=160)
    p.r(X, Y + 36, WW, TOP - 36, c["bg"])
    p.r(X + 80, Y + 42, WW - 160, 26, c["surf"], rx=13)
    p.t(X + 96, Y + 59, "releases.example.org/24.04", 12, c["dim"])
    p.l(X, Y + TOP, X + WW, Y + TOP, c["line"])
    p.t(X + WW / 2, Y + WH + 28, caption, 13, c["dim"], "middle")
    for i, w in enumerate((380, 300, 340)):
        p.r(X + 30, Y + TOP + 22 + i * 20, w, 10, c["surf"], rx=4)


def button(p, bx, by):
    p.r(bx, by, 22, 22, "#1c1c1e", "#d8d8d8", rx=6, op=0.9)
    # Herb's DM's own icon (extension/icons/icon-32.png), 16 px in the 22 px button (content.js #dm).
    m.app_icon(p, bx + 11, by + 11, 16, shape="rsquare")


def video(p, X, Y):
    vx, vy, vw, vh = X + 30, Y + TOP + 90, 400, 225
    p.r(vx, vy, vw, vh, "#202124", rx=6)
    p.g("play", vx + vw / 2, vy + vh / 2, "#9a9a9a", 1.4)
    p.r(vx + 12, vy + vh - 18, vw - 24, 4, "#5a5a5a", rx=2)
    p.r(vx + 12, vy + vh - 18, 90, 4, "#d0d0d0", rx=2)
    # Level with the middle of the video, its near edge 48 px right of the middle (content.js place()).
    bx, by = vx + vw / 2 + 48, vy + vh / 2 - 11
    button(p, bx, by)
    return bx, by


def picture(p, X, Y):
    vx, vy, vw, vh = X + 30, Y + TOP + 90, 400, 225
    p.r(vx, vy, vw, vh, "#7d8fa6", rx=6)
    p.path(f"M{vx+40},{vy+vh-30} l90,-100 l70,60 l50,-40 l120,80 Z", "#5f7189")
    p.circ(vx + 320, vy + 60, 22, "#c9d3e0")
    bx, by = vx + vw / 2 + 48, vy + vh / 2 - 11
    button(p, bx, by)
    return bx, by


def drop_list(p, o, choices, chosen):
    """The Quality list as the browser draws a page's <select>: its own colours, under the control."""
    qx, qy = o["marks"]["Quality"]
    w = o["w"] - 12
    h = 24 * len(choices) + 8
    y = qy + 38
    c = p.c
    p.r(qx + 1, y + 2, w, h, "#000000", rx=6, op=0.25)
    p.r(qx, y, w, h, c["sheet"], c["line"], rx=6)
    for i, s in enumerate(choices):
        ry = y + 4 + i * 24
        if s == chosen:
            p.r(qx + 4, ry, w - 8, 24, c["acc"], rx=4)
        p.t(qx + 12, ry + 16, s, 13, "#ffffff" if s == chosen else c["text"])


def tooltip(p, x, y, text):
    """The browser's own hover text, under the pointer."""
    c = p.c
    w = m.tw(text, 12) + 16
    p.r(x, y, w, 24, c["tip"], rx=4)
    p.t(x + 8, y + 16, text, 12, c["tiptext"])
    p.path(f"M{x-14},{y-22} l0,16 l4,-4 l3,7 l2,-1 l-3,-7 l5,0 Z", "#ffffff", "#000000", 1)


def helper_menu(c):
    n = 4
    p = m.Pic(30 + n * (WW + 40), WH + 90, c)
    X, Y = 30, 30
    lim = lambda: (X + 8, X + WW - 8)  # noqa: E731
    m.PW = WW
    window(p, X, Y, m.cap(c, "A click on the helper over a video: Quality, Download as"))
    bx, by = video(p, X, Y)
    o = m.helper_popup(p, X, bx + 11, by + 28, quality="Highest", lim=lim(), formats=DESK)
    p.badge(o["x"] + 2, o["y"] + 2, 110)
    qx, qy = o["marks"]["Quality"]
    tooltip(p, qx + 60, qy + 46, "Quality to download")
    X += WW + 40
    window(p, X, Y, m.cap(c, "Quality's list open"))
    bx, by = video(p, X, Y)
    o = m.helper_popup(p, X, bx + 11, by + 28, quality="1080p · 4.2 Mb/s", lim=lim(), formats=DESK)
    drop_list(p, o, ["Highest", "1080p · 4.2 Mb/s", "720p · 2.5 Mb/s", "480p · 1.1 Mb/s"],
              "1080p · 4.2 Mb/s")
    X += WW + 40
    window(p, X, Y, m.cap(c, "A whole WebM file: a click on MP3 says why; hover texts"))
    bx, by = video(p, X, Y)
    o = m.helper_popup(p, X, bx + 11, by + 28, explained=True, dim=("MP3 audio",), lim=lim(), formats=DESK)
    p.badge(o["x"] + 2, o["y"] + 2, 109)
    mx, my = o["marks"]["MP4 video"]
    tooltip(p, mx + 30, my + 48, "Save the video as MP4")
    X += WW + 40
    window(p, X, Y, m.cap(c, "A click on the helper over a picture: Download"))
    bx, by = picture(p, X, Y)
    o = m.helper_popup(p, X, bx + 11, by + 28, picture=True, lim=lim())
    p.badge(o["x"] + 2, o["y"] + 2, 110)
    p.o.extend(p.late)
    name = "helper-menu" + ("-dark" if c["name"] == "dark" else "")
    with open(os.path.join(OUT, name + ".svg"), "w") as f:
        f.write(p.svg())


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    for c in (m.LIGHT, m.DARK):
        helper_menu(c)
