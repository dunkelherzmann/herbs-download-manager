#!/usr/bin/env python3
"""Rough mockups of the five features approved on 2026-12-07 (ideas seen in another download manager; nothing of
its code or look): Settings in pages with Open at login, Check for updates, retry rounds and the sites list; the
update window and its states; the main window's footer during retry rounds and with an update waiting.

Draws with ../mockups.py's helpers and greys, light (NAME.svg) and dark (NAME-dark.svg). Orange "P" numbers point
to the rows of README.md here; plain numbers to ../references.md.
Usage: python3 mockups.py OUTDIR
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
import mockups as base  # noqa: E402  (../mockups.py)
from mockups import (LIGHT, DARK, Pic, tw, glyph, tbutton, button, field, popup, checkbox, segbar, menu,  # noqa: E402
                     window, tip, dialog_window, sidebar, table_header, list_rows, toolbar_buttons, right_group,
                     W, H, HDR, FOOT, SIDE, TB)

OUT = sys.argv[1] if len(sys.argv) > 1 else "."
ICON = "../../../icon/icon.svg"


def wrap(s, size, width):
    words, lines, cur = s.split(" "), [], ""
    for wd in words:
        trial = (cur + " " + wd).strip()
        if tw(trial, size) > width and cur:
            lines.append(cur)
            cur = wd
        else:
            cur = trial
    return lines + [cur]


def icon(p, x, y, s):
    p.raw(f'<image href="{ICON}" x="{x}" y="{y}" width="{s}" height="{s}"/>')


def link_button(p, x, y, label):
    """A footer button drawn as the footer's Undo is: a light chip, the label in the accent colour."""
    w = tw(label, 12) + 18
    p.r(x, y + 4, w, 18, p.c["btn"], rx=5)
    p.t(x + w / 2, y + 17, label, 12, p.c["acc"], "middle")
    return w


# ---------------------------------------------------------------- Settings in pages

PAGES = ["General", "Downloads", "Connections", "Queue", "Streamed Video", "Browser"]
SW = 700
SEG = 104


def settings_page(c, page, sites=True, tips=True, badges=True):
    """Each page's window ends at its last line (the Mac's preference windows change height per page)."""
    h = settings_body(c, page, sites, False, False, 1000)[1]
    return settings_body(c, page, sites, tips, badges, h)[0]


def settings_body(c, page, sites, tips, badges, h):
    w = SW
    p, x, top = dialog_window(c, w, h, "Settings")
    if tips:
        p.w += 270      # room at the right for hover texts, which may run past the window's edge as tooltips do
    if not badges:
        p.nobadge = True
    lx, fx = x + 262, x + 272
    # the pages: a segmented row, as the Download window's tabs
    sy = top + 14
    tx = x + (w - SEG * len(PAGES)) / 2
    p.r(tx, sy, SEG * len(PAGES), 26, c["btn"], rx=6)
    for i, t in enumerate(PAGES):
        if t == page:
            p.r(tx + 2 + i * SEG, sy + 2, SEG - 4, 22, c["bg"], c["frame"], rx=5, sw=0.6)
        elif i and PAGES[i - 1] != page:
            p.l(tx + i * SEG, sy + 6, tx + i * SEG, sy + 20, c["line"])
        p.t(tx + SEG / 2 + i * SEG, sy + 17.5, t, 12.5, anchor="middle", bold=t == page)
    p.badge(19, x + 90, top - 14)
    p.badge("P1", tx + SEG * len(PAGES) + 4, sy)
    p.l(x, sy + 40, x + w, sy + 40, c["line"])
    y = sy + 56
    ys = {}

    def head(s):
        nonlocal y
        y += 4
        p.t(x + 24, y + 14, s.upper(), 11, c["dim"], bold=True)
        y += 22

    def row(label, draw, hgt=24, key=None):
        nonlocal y
        if label:
            p.t(lx, y + 16, label, 13, anchor="end")
        ys[key or label] = y
        draw(y)
        y += hgt + 10

    def dimline(s):
        nonlocal y
        p.t(fx, y + 4, s, 11.5, c["dim"])
        y += 20

    if page == "General":
        row("Start:", lambda yy: checkbox(p, fx, yy + 5, False, "Open at login"), 18, "login")
        row("Notifications:", lambda yy: checkbox(p, fx, yy + 5, True, "Show a notification when a download "
                                                   "finishes"), 18)
        row("Clipboard:", lambda yy: checkbox(p, fx, yy + 5, False, "Watch the clipboard for links"), 18)
        y += 8
        row("Updates:", lambda yy: (checkbox(p, fx, yy + 5, True, "Check for updates"),
                                    button(p, fx + 170, yy - 1, "Check Now", w=100)), 24, "updates")
        dimline("Last checked today at 09:14 · up to date (0.2.31)")
        p.badge("P2", fx + 20 + tw("Open at login") + 24, ys["login"] + 12)
        p.badge("P3", fx + 20 + tw("Check for updates") + 22, ys["updates"] + 12)
        if tips:
            tip(p, fx + 150, ys["login"] - 2, "Opens Herb's DM in the background when you log in, with its icon in "
                "the Dock", width=560)
            tip(p, fx + 280, ys["updates"] + 24, "Check Now: ask GitHub at once whether a newer version is out",
                width=420)
    elif page == "Downloads":
        row("Save downloads to:", lambda yy: (p.t(fx, yy + 16, "~/Downloads", 13),
                                              button(p, fx + 100, yy - 1, "Choose…", w=84),
                                              button(p, fx + 192, yy - 1, "Use Downloads", w=120)))
        row("When a file exists:", lambda yy: popup(p, fx, yy, 200, "Ask"))
        row("", lambda yy: checkbox(p, fx, yy + 5, False, "Keep the server's date for finished files"), 18)
        row("", lambda yy: checkbox(p, fx, yy + 5, True, "Look for checksum files next to the link"), 18)
    elif page == "Connections":
        row("Connections per download:", lambda yy: popup(p, fx, yy, 70, "32"))
        row("Connections per server:", lambda yy: popup(p, fx, yy, 70, "32"))
        row("Speed limit:", lambda yy: (checkbox(p, fx, yy + 5, False, "Limit to"),
                                        field(p, fx + 80, yy, 70, "", placeholder="500"),
                                        popup(p, fx + 156, yy, 80, "KB/s")))
        row("Retries per source:", lambda yy: popup(p, fx, yy, 70, "5"))
        row("Server limits:", lambda yy: (p.t(fx, yy + 16, "2 servers limit connections", 13, c["dim"]),
                                          button(p, fx + 200, yy - 1, "Forget", w=70)))
    elif page == "Queue":
        row("Downloads at once:", lambda yy: popup(p, fx, yy, 70, "3"), key="once")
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
        head("Failed downloads")
        row("", lambda yy: checkbox(p, fx, yy + 5, True, "Retry failed downloads"), 18, "retry")
        row("Rounds:", lambda yy: popup(p, fx, yy, 70, "3"))
        row("Wait between rounds:", lambda yy: popup(p, fx, yy, 120, "5 minutes"), key="wait")
        p.badge("P4", fx + 20 + tw("Retry failed downloads") + 22, ys["retry"] + 12)
        if tips:
            tip(p, fx + 200, ys["retry"] - 2, "When the queue is done, downloads that failed for a reason that may "
                "pass (the network, a busy server) go back in the queue, up to this many times", width=520)
    elif page == "Streamed Video":
        row("Video stream quality:", lambda yy: popup(p, fx, yy, 120, "Highest"))
        row("Audio language:", lambda yy: popup(p, fx, yy, 160, "The stream's own"))
        row("Subtitles:", lambda yy: popup(p, fx, yy, 120, "None"))
    elif page == "Browser":
        row("Take over downloads from:", lambda yy: popup(p, fx, yy, 190, "All sites except these"), key="from")
        lw, lh = 330, 150
        ys["list"] = y
        p.r(fx, y, lw, lh, c["bg"], c["frame"], rx=4)
        if sites:
            for i, s in enumerate(["example.com", "files.example.org", "video.example.net"]):
                ry = y + 4 + i * 24
                if i == 0:
                    p.r(fx + 3, ry, lw - 6, 22, c["sel"], rx=4)
                elif i % 2:
                    p.r(fx + 1, ry, lw - 2, 22, c["stripe"])
                p.t(fx + 10, ry + 15.5, s, 12.5)
        else:
            p.t(fx + lw / 2, y + lh / 2 - 2, "No sites yet: every site's", 12.5, c["dim"], "middle")
            p.t(fx + lw / 2, y + lh / 2 + 15, "downloads are taken over", 12.5, c["dim"], "middle")
        y += lh + 6
        ys["pm"] = y
        p.r(fx, y, 26, 22, c["btn"], c["frame"] if c["name"] == "light" else None, rx=4, sw=0.6)
        glyph(p, "plus", fx + 13, y + 11, c["text"], 0.8)
        p.r(fx + 28, y, 26, 22, c["btn"], c["frame"] if c["name"] == "light" else None, rx=4, sw=0.6)
        glyph(p, "minus", fx + 41, y + 11, c["text"] if sites else c["faint"], 0.8)
        p.t(fx + 64, y + 15.5, "example.com covers its subdomains; www. is ignored", 11.5, c["dim"])
        y += 36
        row("Browser extension:", lambda yy: button(p, fx, yy - 1, "Show Extension Folder", w=170), key="ext")
        p.t(fx, y + 2, "Chrome, Edge, Brave and Vivaldi load it unpacked;", 11.5, c["dim"])
        p.t(fx, y + 18, "Firefox as a temporary add-on.", 11.5, c["dim"])
        y += 30
        p.badge("P5", fx + 200, ys["from"])
        p.badge("P5", fx + lw, ys["list"])
        if tips and sites:
            tip(p, fx + lw + 12, ys["list"] + 6, "Take over downloads from: All sites except these sends the browser's "
                "downloads to Herb's DM from every site but the listed ones; Only these sites, from the listed ones "
                "only", 
                width=370)
        elif tips:
            tip(p, fx + 182, ys["pm"] + 30, "Add a site: example.com also covers its subdomains", width=360)
    return p, y + 10 - top + TB


def settings_pages(c):
    """The whole set: every page, small, in the order of the segmented row."""
    s = 0.58
    inners = [settings_page(c, pg, tips=False, badges=False) for pg in PAGES]
    pw = (SW + 40) * s
    rowh = [max(q.h for q in inners[:3]) * s, max(q.h for q in inners[3:]) * s]
    pad, head = 22, 30
    p = Pic(int(3 * pw + 4 * pad), int(sum(rowh) + 2 * head + 3 * pad - 10), c)
    for i, page in enumerate(PAGES):
        col, rw = i % 3, i // 3
        x = pad + col * (pw + pad)
        y = pad + rw * (rowh[0] + head + pad)
        changed = {"General": "new: Open at login, Updates; two rows from Downloads",
                   "Downloads": "four of today's six rows",
                   "Connections": "today's, without Downloads at once",
                   "Queue": "Downloads at once, Scheduler, new: Failed downloads",
                   "Streamed Video": "today's three rows",
                   "Browser": "new: the sites list; the extension folder as today"}[page]
        p.t(x + 12, y + 14, f"{i + 1}. {page}", 14, bold=True)
        p.t(x + 12 + tw(f"{i + 1}. {page}", 14) + 14, y + 14, changed, 12, c["dim"])
        inner = inners[i]
        p.raw(f'<svg x="{x:.1f}" y="{y + head - 8:.1f}" width="{pw:.1f}" height="{inner.h * s:.1f}" '
              f'viewBox="0 0 {inner.w} {inner.h}">{inner.inner()}</svg>')
    return p


# ---------------------------------------------------------------- the update window

UW, UH = 540, 420
NOTES = ["• ftp:// links download like any other link",
         "• Settings in pages, one per subject",
         "• Failed downloads can go back in the queue for more rounds",
         "• The browser's downloads can skip chosen sites",
         "• Open at login",
         "• Fixed: the Delete alert's bubbles speak of one file or several"]


def update_window(p, x, y, flatpak=False, system="mac"):
    c = p.c
    top = window(p, x, y, UW, UH, "Software Update", system=system)
    cx = x + UW / 2
    icon(p, cx - 32, top + 16, 64)
    p.t(cx, top + 104, "Herb's Download Manager 0.2.40 is out", 15, anchor="middle", bold=True)
    if flatpak:
        text = ("You have 0.2.31. The new .flatpak downloads from GitHub, is checked against the SHA-256 GitHub "
                "publishes and is saved to Downloads: double-click it to install it with GNOME Software.")
    else:
        text = ("You have 0.2.31. It downloads from GitHub and is checked against the SHA-256 GitHub publishes "
                "before it replaces this copy.")
    yy = top + 126
    for ln in wrap(text, 12.5, UW - 70):
        p.t(cx, yy, ln, 12.5, c["dim"], "middle")
        yy += 18
    yy += 6
    p.t(x + 24, yy + 12, "WHAT'S NEW", 11, c["dim"], bold=True)
    bx, by, bw, bh = x + 20, yy + 20, UW - 40, 128
    p.r(bx, by, bw, bh, c["field"], c["frame"], rx=5)
    for i, ln in enumerate(NOTES[:6]):
        p.t(bx + 10, by + 20 + i * 18, ln, 12)
    p.r(bx + bw - 8, by + 4, 4, 70, c["faint"], rx=2)        # its scroll bar: there is more below
    yb = top + UH - TB - 46
    if flatpak:
        bx_ = x + UW - 20
        bx_ -= button(p, bx_ - 100, yb, "Download", w=100, default=True) + 8
        button(p, bx_ - 76, yb, "Later", w=76)
        p.badge("P6", x + UW - 10, top + 6)
        return top, yb, bx_ - 76
    button(p, x + 20, yb, "Skip This Version", w=140)
    bx_ = x + UW - 20
    bx_ -= button(p, bx_ - 90, yb, "Update", w=90, default=True) + 8
    button(p, bx_ - 76, yb, "Later", w=76)
    p.badge("P6", x + UW - 10, top + 6)
    return top, yb, x + 20


def update_available(c):
    p = Pic(UW + 40, UH + 40 + 60, c)
    top, yb, sx = update_window(p, 20, 20)
    tip(p, sx, yb + 32, "Skip This Version: don't tell me about 0.2.40 again; a later version is still offered",
        width=300)
    return p


def update_flatpak(c):
    p = Pic(UW + 40, UH + 40 + 60, c)
    top, yb, lx_ = update_window(p, 20, 20, flatpak=True, system="linux")
    tip(p, 20 + UW - 20, yb + 32, "Download: save the checked .flatpak of 0.2.40 to Downloads and show it "
        "(Enter)", "end", width=300)
    return p


def update_progress(c):
    """The update window while it works, and the alert when the check fails."""
    ph = 296
    aw = 420
    p = Pic(UW + aw + 80, ph + 40 + 40, c)
    x, y = 20, 20
    top = window(p, x, y, UW, ph, "Software Update")
    icon(p, x + 20, top + 18, 48)
    p.t(x + 84, top + 38, "Updating Herb's Download Manager to 0.2.40", 14, bold=True)
    p.t(x + 84, top + 58, "12.4 of 38.0 MB", 12.5, c["dim"])
    segbar(p, x + 84, top + 70, UW - 104, 8, 12.4 / 38.0, "run")
    sy = top + 100
    steps = [("Downloading", "now"), ("Checking SHA-256", "next"), ("Replacing", "next"), ("Restarting", "next")]
    for i, (s, st) in enumerate(steps):
        ly = sy + i * 22
        if st == "now":
            p.ci(x + 92, ly + 11, 4.5, c["acc"])
        else:
            p.ci(x + 92, ly + 11, 4, None, c["faint"], 1.2)
        p.t(x + 104, ly + 15.5, s, 12.5, c["text"] if st == "now" else c["dim"], bold=st == "now")
    p.t(x + 84, sy + 4 * 22 + 18, "2 running downloads pause before the restart and go on after it.", 12, c["dim"])
    yb = top + ph - TB - 44
    button(p, x + UW - 20 - 80, yb, "Cancel", w=80)
    p.badge("P7", x + UW - 10, top + 6)
    tip(p, x + UW - 20, yb + 30, "Cancel: stop updating; this copy stays as it is (Esc)", "end", width=420)

    # the failure alert, as every alert: icon, bold, explanation, buttons (the default filled, at the right)
    ax, ay = x + UW + 40, y + 10
    lines = wrap("The downloaded file's SHA-256 doesn't match the one GitHub publishes, so it was thrown away and "
                 "this copy is unchanged.", 12, aw - 50)
    ah = 134 + 18 * len(lines)
    p.r(ax + 2, ay + 4, aw, ah, "#00000022", rx=12)
    p.r(ax, ay, aw, ah, c["sheet"], c["frame"], rx=12)
    icon(p, ax + aw / 2 - 22, ay + 12, 44)
    p.t(ax + aw / 2, ay + 76, "The update couldn't be checked", 13.5, anchor="middle", bold=True)
    yy = ay + 96
    for ln in lines:
        p.t(ax + aw / 2, yy, ln, 12, c["dim"], "middle")
        yy += 18
    total = 150 + 8 + 64
    bx = ax + (aw - total) / 2
    button(p, bx, yy + 2, "Show Release Page", w=150)
    button(p, bx + 158, yy + 2, "OK", w=64, default=True)
    p.badge("P7", ax + aw - 10, ay + 6)
    p.badge(21, ax + 10, ay + 6)
    return p


# ---------------------------------------------------------------- the main window

RETRY_ROWS = [
    ("ubuntu-24.04-desktop-amd64.iso", "", "Finished", "5.9 GB", "", "", "32", "3 of 3", "Today 09:12", "done", 1,
     None),
    ("Big Buck Bunny.mp4", "for the demo", "Failed · retry 2 of 3 in 4:12", "120 MB / 1.0 GB", "", "", "", "1 of 1",
     "Today 09:05", "fail", .12, None),
    ("photos-2026.zip", "Anna's trip", "Finished", "1.0 GB", "", "", "8", "2 of 2", "Today 08:51", "done", 1, None),
    ("setup-tools.dmg", "", "Failed · retry 2 of 3 in 4:12", "31 MB / 88 MB", "", "", "", "1 of 1", "Today 08:50",
     "fail", .35, None),
    ("podcast-ep12.mp3", "", "Finished", "48 MB", "", "", "4", "1 of 1", "Yesterday 22:14", "done", 1, None),
    ("report.pdf", "tax 2026", "Finished", "2.4 MB", "", "", "4", "1 of 1", "Yesterday 18:02", "done", 1, None),
    ("README.md", "", "Finished", "4 KB", "", "", "1", "1 of 1", "Yesterday 17:40", "done", 1, None),
    ("archive-part2.rar", "", "Finished", "1.9 GB", "", "", "32", "3 of 3", "2 Dec 11:30", "done", 1, None),
]
# Status widened for "Failed · retry 2 of 3 in 4:12" (taken from Note, Size, Time Left and Date Added)
RETRY_COLS = [("Name", 236), ("Note", 86), ("Status", 196), ("Size", 112), ("Speed", 64), ("Time Left", 64),
              ("Connections", 84), ("Mirrors", 58), ("Date Added", 99)]
RETRY_SIDE = [(a, g, {"Downloading": 0, "Paused": 0, "Finished": 6, "Unfinished": 2}.get(a, n), t)
              for a, g, n, t in base.SIDE_ITEMS]


def main_custom(c, rows, cols, side, dis, sel, menu_open=False):
    p = Pic(W + 40, H + 40, c)
    x0, y0 = 20, 20
    top = window(p, x0, y0, W, H, "Herb's Download Manager")
    p.badge(1, x0 + W / 2 + 108, y0 + 14)
    p.r(x0, top, W, HDR, c["bar"])
    p.l(x0, top + HDR, x0 + W, top + HDR, c["line"])
    _, xs = toolbar_buttons(p, x0 + 12, top + 8, dis, True, top + 4)
    right_group(p, x0 + W - 12, top + 8, xs, False, menu_open, False, True, top + 4)
    body = top + HDR + 1
    foot_y = y0 + H - FOOT
    saved = base.SIDE_ITEMS, base.COLS
    base.SIDE_ITEMS, base.COLS = side, cols
    try:
        sidebar(p, x0, body, foot_y - body)
        lx, lw = x0 + SIDE + 1, W - SIDE - 1
        table_header(p, lx, body, lw, cols)
        list_rows(p, lx, body + 27, lw, rows, sel=sel)
    finally:
        base.SIDE_ITEMS, base.COLS = saved
    p.r(x0, foot_y, W, FOOT, c["bar"])
    p.l(x0, foot_y, x0 + W, foot_y, c["line"])
    p.badge(8, x0 + 30, foot_y + 1)
    return p, x0, y0, body, foot_y, xs, lx


def main_retry(c):
    p, x0, y0, body, foot_y, xs, lx = main_custom(c, RETRY_ROWS, RETRY_COLS, RETRY_SIDE, {"pause", "startq"}, (3,))
    text = "1 selected  ·  0 active  ·  Queue done  ·  2 failed  ·  round 2 of 3 in 4:12"
    p.t(x0 + 12, foot_y + 17, text, 12, c["dim"])
    bx = x0 + 12 + tw(text, 12) + 14
    rw = link_button(p, bx, foot_y, "Retry Now")
    link_button(p, bx + rw + 6, foot_y, "Stop")
    p.badge("P8", bx + rw + 60, foot_y + 1)
    status_x = lx + 236 + 86
    p.badge("P8", status_x + 190, body + 27 + 34 + 6)
    tip(p, status_x + 10, body + 27 + 3 * 34 + 30, "Failed: the connection was reset. Retry 2 of 3 starts in 4:12, "
        "when the queue's failed downloads go back in it", width=330)
    tip(p, bx, foot_y - 32, "Retry Now: start round 2 of 3 now instead of waiting", width=420)
    p.r(x0, y0, W, H, None, c["frame"], rx=10)
    return p


def main_update(c):
    p, x0, y0, body, foot_y, xs, lx = main_custom(c, base.ROWS, base.COLS, base.SIDE_ITEMS, {"startq"}, (0,),
                                                  menu_open=True)
    text = "1 selected  ·  2 active  ·  10.7 MB/s  ·  Queue running, 1 waiting"
    p.t(x0 + 12, foot_y + 17, text, 12, c["dim"])
    nx = x0 + 12 + tw(text, 12) + 6
    note = "·  Version 0.2.40 is out"
    p.t(nx, foot_y + 17, note, 12, c["text"])
    ux = nx + tw(note, 12) + 10
    link_button(p, ux, foot_y, "Update…")
    p.badge("P9", ux + 86, foot_y + 1)
    tip(p, ux, foot_y - 32, "Update…: show what's new in 0.2.40 and update")
    # ☰ open on Help: Check for Updates… under the guide
    hdr_bottom = body
    items = [("File", "", ">"), ("Edit", "", ">"), ("Tasks", "", ">"), ("View", "", ">"), ("Window", "", ">"),
             ("Help", "", ">"), "-", ("Settings…", "⌘,"), ("About Herb's Download Manager", ""), "-",
             ("Hide Herb's DM", "⌘H"), ("Quit Herb's DM", "⌘Q")]
    mx = xs["menu"] + 32 - 260
    _, ys, _ = menu(p, mx, hdr_bottom - 4, items, w=260, hl="Help")
    _, ys2, _ = menu(p, mx - 296, ys["Help"] - 5, [("Herb's Download Manager Help", "⌘?"), "-",
                                                    ("Check for Updates…", "")], w=300, hl="Check for Updates…")
    p.badge(4, mx + 250, hdr_bottom)
    p.badge("P9", mx - 6, ys2["Check for Updates…"] + 11)
    tip(p, mx - 296, ys2["Check for Updates…"] + 30, "Check for Updates: ask GitHub now whether a newer version is "
        "out", width=300)
    p.r(x0, y0, W, H, None, c["frame"], rx=10)
    return p


def main():
    os.makedirs(OUT, exist_ok=True)
    pics = {
        "settings-general": lambda c: settings_page(c, "General"),
        "settings-queue": lambda c: settings_page(c, "Queue"),
        "settings-browser": lambda c: settings_page(c, "Browser"),
        "settings-browser-empty": lambda c: settings_page(c, "Browser", sites=False),
        "settings-pages": settings_pages,
        "update-available": update_available,
        "update-progress": update_progress,
        "update-flatpak": update_flatpak,
        "main-retry": main_retry,
        "main-update": main_update,
    }
    for name, f in pics.items():
        for c, suffix in ((LIGHT, ""), (DARK, "-dark")):
            with open(os.path.join(OUT, f"{name}{suffix}.svg"), "w") as fh:
                fh.write(f(c).svg())


if __name__ == "__main__":
    main()
