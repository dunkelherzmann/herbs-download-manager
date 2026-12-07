#!/usr/bin/env python3
"""Rough mockups of the five features approved on 2026-12-07 (ideas seen in another download manager; nothing of
its code or look): Settings in pages with Open at login, Check for updates, retries and the sites list; the
Software Update window and its alerts; the main window's footer while failed downloads wait for a retry and with an
update waiting.

Draws with ../mockups.py's helpers and greys, light (NAME.svg) and dark (NAME-dark.svg). Orange "P" numbers point
to the rows of README.md here; plain numbers to ../references.md.
Usage: python3 mockups.py OUTDIR
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
import mockups as base  # noqa: E402  (../mockups.py)
from mockups import (LIGHT, DARK, Pic, tw, glyph, button, field, popup, checkbox, segbar, menu,  # noqa: E402
                     tip, sidebar, table_header, list_rows, toolbar_buttons, right_group, win_buttons,
                     W, H, HDR, FOOT, SIDE, TBH)

OUT = sys.argv[1] if len(sys.argv) > 1 else "."
ICON = "../../../icon/icon.svg"

# the words that differ per system (../layout.md, Words per system)
WORDS = {
    "mac": dict(where="in the Dock", folder="Show in Finder", ret="Return", cmd="⌘"),
    "linux": dict(where="in the status area, or minimized where the desktop shows no status icons", folder="Show in Folder", ret="Enter", cmd="Ctrl+"),
    "windows": dict(where="in the notification area", folder="Show in Folder", ret="Enter", cmd="Ctrl+"),
}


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


def frame(p, x, y, w, h, title, system="mac", fixed=True):
    """A window with the smallest native title bar showing its name. A fixed-size dialog on Linux and Windows has
    only the close button; the Mac keeps its three lights (zoom dimmed by the system)."""
    c = p.c
    tb = TBH[system]
    rx = 10 if system == "mac" else 8
    p.r(x, y, w, h, c["bg"], c["frame"], rx=rx)
    p.raw(f'<path d="M{x} {y + tb} v{-tb + rx} a{rx} {rx} 0 0 1 {rx} -{rx} h{w - 2 * rx} a{rx} {rx} 0 0 1 {rx} {rx} '
          f'v{tb - rx} Z" fill="{c["title"]}"/>')
    p.l(x, y + tb, x + w, y + tb, c["line"])
    if system == "windows":
        icon(p, x + 9, y + 7, 16)
        p.t(x + 32, y + 19.5, title, 12)
    else:
        p.t(x + w / 2, y + tb / 2 + 4.5, title, 13, bold=True, anchor="middle")
    if system == "mac" or not fixed:
        win_buttons(p, x, y, w, tb, system)
    elif system == "linux":
        cx = x + w - 24
        p.ci(cx, y + tb / 2, 12, c["tile"])
        glyph(p, "x", cx, y + tb / 2, c["text"], 0.8)
    else:
        glyph(p, "x", x + w - 23, y + tb / 2, c["text"], 0.9)
    return y + tb


def tip_w(s, width):
    """The width tip() gives a hover text (the same wrapping)."""
    words, lines, cur = s.split(" "), [], ""
    for wd in words:
        trial = (cur + " " + wd).strip()
        if tw(trial, 12) * 1.08 > width - 18 and cur:
            lines.append(cur)
            cur = wd
        else:
            cur = trial
    lines.append(cur)
    return min(width, max(tw(ln, 12) * 1.08 for ln in lines) + 18), 8 + 16 * len(lines)


def tip_in(p, cx, cy, s, win_x, win_w, width=320, above=None):
    """A hover text under its control (above it when given and there's no room below), kept inside its window:
    wrapped to the window's width and moved left only as far as needed."""
    width = min(width, win_w - 24)
    w, h = tip_w(s, width)
    x = min(cx, win_x + win_w - 12 - w)
    y = cy if above is None else above - h - 4
    tip(p, x, y, s, width=width)


def link_button(p, x, y, label):
    """A footer button drawn as the footer's Undo is: a light chip, the label in the accent colour."""
    w = tw(label, 12) + 18
    p.r(x, y + 4, w, 18, p.c["btn"], rx=5)
    p.t(x + w / 2, y + 17, label, 12, p.c["acc"], "middle")
    return w


def popup_dim(p, x, y, w, text, h=24):
    c = p.c
    p.r(x, y, w, h, c["btn"], c["frame"] if c["name"] == "light" else None, rx=5, sw=0.6, op=0.55)
    p.t(x + 8, y + h / 2 + 4.5, text, 12.5, c["faint"])
    glyph(p, "chevdown", x + w - 12, y + h / 2, c["faint"], 0.8)


def alert_card(p, cx, y, w, title, lines, buttons, badge=None):
    """An alert as ../layout.md's Alerts: the icon, the bold question, the explanation, the buttons side by side
    (Cancel first at the left, the default filled). Returns its height."""
    c = p.c
    lines = [ln for s in lines for ln in wrap(s, 12, w - 50)]
    h = 134 + 18 * len(lines)
    x = cx - w / 2
    p.r(x + 2, y + 4, w, h, "#00000033", rx=12)
    p.r(x, y, w, h, c["sheet"], c["frame"], rx=12)
    icon(p, cx - 22, y + 12, 44)
    p.t(cx, y + 76, title, 13.5, anchor="middle", bold=True)
    yy = y + 96
    for ln in lines:
        p.t(cx, yy, ln, 12, c["dim"], "middle")
        yy += 18
    ws = [max(64, tw(b[0]) + 26) for b in buttons]
    bx = cx - (sum(ws) + 8 * (len(ws) - 1)) / 2
    places = {}
    for (lab, kind), bw in zip(buttons, ws):
        button(p, bx, yy + 2, lab, w=bw, default=kind == "default", danger=kind == "danger")
        places[lab] = (bx, yy + 2, bw)
        bx += bw + 8
    if badge:
        p.badge(badge, x + w - 10, y + 6)
    p.badge(21, x + 10, y + 6)
    return h, places


def modal(p, x, top, w, bottom, title, lines, buttons, aw=420, badge=None):
    """An alert near the top of its window, the window dimmed under it."""
    r, ww, hh = 9, w - 2, bottom - top - 1      # the dimming follows the window's rounded bottom corners
    p.raw(f'<path d="M{x + 1} {top} h{ww} v{hh - r} a{r} {r} 0 0 1 -{r} {r} h{-(ww - 2 * r)} '
          f'a{r} {r} 0 0 1 -{r} -{r} Z" fill="{p.c["scrim"]}"/>')
    return alert_card(p, x + w / 2, top + 16, aw, title, lines, buttons, badge)


# ---------------------------------------------------------------- Settings in pages

PAGES = ["General", "Downloads", "Connections", "Queue", "Streamed Video", "Browser"]
SW = 700
SEG = 104


def settings_page(c, page, sites=True, tips=True, badges=True, system="mac", state=""):
    """Each page's window ends at its last line (the Mac's preference windows change height per page)."""
    h = settings_body(c, page, sites, False, False, 1000, system, state)[1]
    return settings_body(c, page, sites, tips, badges, h, system, state)[0]


def settings_body(c, page, sites, tips, badges, h, system, state):
    w = SW
    p = Pic(w + 40, h + 40, c)
    x = 20
    top = frame(p, x, 20, w, h, "Settings", system)
    wd = WORDS[system]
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
    p.badge(19, x + w / 2 + 50, top - 14)
    p.badge("P1", tx + SEG * len(PAGES) + 4, sy)
    p.l(x, sy + 40, x + w, sy + 40, c["line"])
    y = sy + 56
    ys = {}

    def head(s):
        nonlocal y
        y += 4
        p.t(x + 24, y + 14, s.upper(), 11, c["dim"], bold=True)
        y += 22

    def row(label, draw, hgt=24, key=None, dim=False):
        nonlocal y
        if label:
            p.t(lx, y + 16, label, 13, c["faint"] if dim else None, anchor="end")
        ys[key or label] = y
        draw(y)
        y += hgt + 10

    def dimline(s):
        nonlocal y
        p.t(fx, y + 4, s, 11.5, c["dim"])
        y += 20

    if page == "General":
        test = state == "testcopy"
        row("Start:", lambda yy: checkbox(p, fx, yy + 5, False, "Open at login", disabled=test), 18, "login")
        row("Notifications:", lambda yy: checkbox(p, fx, yy + 5, True, "Show a notification when a download "
                                                   "finishes"), 18)
        row("Clipboard:", lambda yy: checkbox(p, fx, yy + 5, False, "Watch the clipboard for links"), 18)
        y += 8
        checking = state == "checking"

        def upd(yy):
            checkbox(p, fx, yy + 5, True, "Check for updates")
            button(p, fx + 170, yy - 1, "Check Now", w=100, disabled=checking)
            if checking:      # a small spinner and the word, beside the dimmed button
                p.ci(fx + 290, yy + 12, 6, None, c["line"], 2)
                p.p(f"M{fx + 290} {yy + 6} a6 6 0 0 1 6 6", stroke=c["acc"], sw=2)
                p.t(fx + 304, yy + 16.5, "Checking…", 12.5, c["dim"])
        row("Updates:", upd, 24, "updates")
        dimline("Last checked today at 09:14 · up to date (0.2.31)")
        p.badge("P2", fx + 20 + tw("Open at login") + 24, ys["login"] + 12)
        p.badge("P3", fx + 20 + tw("Check for updates") + 22, ys["updates"] + 12)
        if tips and test:
            tip_in(p, fx, ys["login"] + 24, "Opens Herb's DM in the background when you log in. Dimmed: a test copy "
                   "can't open at login", x, w, 400)
        elif tips and not checking:
            tip_in(p, fx, ys["login"] + 24, f"Opens Herb's DM in the background when you log in, with its icon "
                   f"{wd['where']}", x, w, 420)
            tip_in(p, fx + 170, ys["updates"] + 28, "Check Now: ask GitHub at once whether a newer version is "
                   "available", x, w, 300)
        elif tips:
            tip_in(p, fx + 20, ys["updates"] + 28, "Asks GitHub once a day whether a newer version is available; "
                   "nothing else is sent", x, w, 400)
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
        on = state != "retry-off"
        row("Simultaneous downloads:", lambda yy: popup(p, fx, yy, 70, "3"), key="once")
        head("Scheduler")
        row("", lambda yy: (checkbox(p, fx, yy + 5, False, "Start the queue at"), field(p, fx + 150, yy, 64, "01:00")))
        row("", lambda yy: (checkbox(p, fx, yy + 5, False, "Stop the queue at"), field(p, fx + 150, yy, 64, "07:00")))

        def days(yy):
            dx = fx
            for d in ("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"):
                checkbox(p, dx, yy + 5, True, d, size=12)
                dx += 20 + tw(d, 12) * 1.08 + 16     # the same gap after every day's name
        row("On:", days)
        row("When the queue is done:", lambda yy: popup(p, fx, yy, 160, "Do nothing"))
        head("Failed downloads")
        row("", lambda yy: checkbox(p, fx, yy + 5, on, "Retry failed downloads"), 18, "retry")
        row("Retry up to:", lambda yy: ((popup if on else popup_dim)(p, fx, yy, 70, "3"),
                                        p.t(fx + 80, yy + 16, "times", 13, None if on else c["faint"])), dim=not on)
        row("Wait between retries:", lambda yy: (popup if on else popup_dim)(p, fx, yy, 120, "5 minutes"),
            key="wait", dim=not on)
        p.badge("P4", fx + 20 + tw("Retry failed downloads") + 22, ys["retry"] + 12)
        if tips and on:
            tip_in(p, fx + 232, ys["retry"] + 20, "Retry failed downloads: when the queue is done, downloads that "
                   "failed for a reason that may pass (the network, a busy server) go back in it, up to the number "
                   "of times set below", x, w, 300)
        elif tips:
            tip_in(p, fx + 130, 0, "Wait between retries: how long after the queue is done the failed "
                   "downloads go back in it. Dimmed: turn on Retry failed downloads first", x, w, 280,
                   above=ys["wait"] + 40)
    elif page == "Streamed Video":
        row("Video stream quality:", lambda yy: popup(p, fx, yy, 120, "Highest"))
        row("Audio language:", lambda yy: popup(p, fx, yy, 160, "The stream's own"))
        row("Subtitles:", lambda yy: popup(p, fx, yy, 120, "None"))
    elif page == "Browser":
        sites = {True: "list", False: "empty"}.get(sites, sites)
        only = sites == "only-empty"
        row("Take over downloads from:", lambda yy: popup(p, fx, yy, 190, "Only these sites" if only else
                                                          "All sites except these"), key="from")
        lw, lh = 330, 150
        ys["list"] = y
        p.r(fx, y, lw, lh, c["bg"], c["frame"], rx=4)
        if sites in ("list", "typing", "invalid"):
            names = ["example.com", "files.example.org", "video.example.net"] if sites == "list" else \
                ["example.com", "video.example.net"]
            for i, s in enumerate(names):
                ry = y + 4 + i * 24
                if i == 0 and sites == "list":
                    p.r(fx + 3, ry, lw - 6, 22, c["sel"], rx=4)
                elif i % 2:
                    p.r(fx + 1, ry, lw - 2, 22, c["stripe"])
                p.t(fx + 10, ry + 15.5, s, 12.5)
            if sites != "list":       # the new row, typed in place
                ry = y + 4 + 2 * 24
                bad = sites == "invalid"
                p.r(fx + 4, ry, lw - 8, 22, c["field"], c["red"] if bad else c["acc"], rx=4, sw=2)
                txt = "not a site" if bad else "files.exam"
                p.t(fx + 10, ry + 15.5, txt, 12.5, c["red"] if bad else None)
                cx_ = fx + 10 + tw(txt, 12.5) + 1
                p.l(cx_, ry + 4, cx_, ry + 18, c["text"], 1.2)
                if bad:
                    p.t(fx + 10, ry + 40, "Not a site: type a name like example.com", 11.5, c["red"])
                ys["new"] = ry
        else:
            first = "No sites yet: no site's" if only else "No sites yet: every site's"
            p.t(fx + lw / 2, y + lh / 2 - 2, first, 12.5, c["dim"], "middle")
            p.t(fx + lw / 2, y + lh / 2 + 15, "downloads are taken over", 12.5, c["dim"], "middle")
        y += lh + 6
        ys["pm"] = y
        pressed = sites == "typing"
        p.r(fx, y, 26, 22, c["sel"] if pressed else c["btn"], c["frame"] if c["name"] == "light" else None, rx=4,
            sw=0.6)
        glyph(p, "plus", fx + 13, y + 11, c["text"], 0.8)
        p.r(fx + 28, y, 26, 22, c["btn"], c["frame"] if c["name"] == "light" else None, rx=4, sw=0.6)
        glyph(p, "minus", fx + 41, y + 11, c["text"] if sites == "list" else c["faint"], 0.8)
        p.t(fx + 64, y + 15.5, "example.com covers its subdomains; www. is ignored", 11.5, c["dim"])
        y += 36
        row("Browser extension:", lambda yy: button(p, fx, yy - 1, "Show Extension Folder", w=170), key="ext")
        p.t(fx, y + 2, "Chrome, Edge, Brave and Vivaldi load it unpacked;", 11.5, c["dim"])
        p.t(fx, y + 18, "Firefox as a temporary add-on.", 11.5, c["dim"])
        y += 30
        p.badge("P5", fx + 200, ys["from"])
        p.badge("P5", fx + lw, ys["list"])
        if tips and only:
            tip_in(p, fx + 28, ys["pm"] + 26, "Remove the selected site. Dimmed: select a site first", x, w, 400)
        elif tips and sites in ("typing", "invalid"):
            pass
        elif tips and sites == "list":
            tip_in(p, fx, ys["from"] + 28, "Take over downloads from: All sites except these sends the browser's "
                   "downloads to Herb's DM from every site but the listed ones; Only these sites, from the listed "
                   "ones only", x, w, 400)
        elif tips:
            tip_in(p, fx, ys["pm"] + 26, "Add a site: example.com also covers its subdomains", x, w, 400)
    return p, y + 10 - top + TBH[system]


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
                   "Connections": "today's, without Simultaneous downloads",
                   "Queue": "Simultaneous downloads, Scheduler, new: Failed downloads",
                   "Streamed Video": "today's three rows",
                   "Browser": "new: the sites list; the extension folder as today"}[page]
        p.t(x + 12, y + 14, f"{i + 1}. {page}", 14, bold=True)
        p.t(x + 12 + tw(f"{i + 1}. {page}", 14) + 14, y + 14, changed, 12, c["dim"])
        inner = inners[i]
        p.raw(f'<svg x="{x:.1f}" y="{y + head - 8:.1f}" width="{pw:.1f}" height="{inner.h * s:.1f}" '
              f'viewBox="0 0 {inner.w} {inner.h}">{inner.inner()}</svg>')
    return p


def settings_browser_add(c):
    """Adding a site: + pressed and the new row typed in place; a name that isn't a site; the Only these sites list
    empty, with − dimmed."""
    states = [("typing", "1. + pressed: the new row is typed in place"),
              ("invalid", "2. Return on a name that isn't a site"),
              ("only-empty", "3. Only these sites, no sites yet")]
    pics = [settings_page(c, "Browser", sites=s, badges=False) for s, _ in states]
    sc = 0.8
    pad, lab = 20, 28
    pw = pics[0].w * sc
    p = Pic(int(3 * pw + 4 * pad), int(max(q.h for q in pics) * sc + lab + 2 * pad), c)
    for i, (q, (_, cap)) in enumerate(zip(pics, states)):
        x = pad + i * (pw + pad)
        p.t(x + 16, pad + 14, cap, 14, bold=True)
        p.raw(f'<svg x="{x:.1f}" y="{pad + lab:.1f}" width="{q.w * sc:.1f}" height="{q.h * sc:.1f}" '
              f'viewBox="0 0 {q.w} {q.h}">{q.inner()}</svg>')
    return p


# ---------------------------------------------------------------- the Software Update window

UW, UH = 540, 420
NOTES = ["• ftp:// links download like any other link",
         "• Settings in pages, one per subject",
         "• Failed downloads can go back in the queue and be retried",
         "• The browser's downloads can skip chosen sites",
         "• Open at login",
         "• Fixed: the Delete alert's bubbles speak of one file or several"]


def update_window(p, x, y, kind="replace", system="mac"):
    """The window when a newer version is found. Returns its top, the buttons' row and each button's place."""
    c = p.c
    top = frame(p, x, y, UW, UH, "Software Update", system)
    cx = x + UW / 2
    icon(p, cx - 32, top + 16, 64)
    p.t(cx, top + 104, "Herb's DM 0.2.40 is available", 15, anchor="middle", bold=True)
    text = {"replace": "You have 0.2.31.",
            "flatpak": "You have 0.2.31. Download saves the checked .flatpak to Downloads.",
            "portable": "You have 0.2.31. Download it from its release page on GitHub."}[kind]
    yy = top + 126
    for ln in wrap(text, 12.5, UW - 70):
        p.t(cx, yy, ln, 12.5, c["dim"], "middle")
        yy += 18
    yy += 6
    p.t(x + 24, yy + 12, "WHAT'S NEW", 11, c["dim"], bold=True)
    bx, by = x + 20, yy + 20
    bh = top + UH - TBH[system] - 66 - by
    p.r(bx, by, UW - 40, bh, c["field"], c["frame"], rx=5)
    for i, ln in enumerate(NOTES):
        if by + 20 + i * 18 < by + bh - 6:
            p.t(bx + 10, by + 20 + i * 18, ln, 12)
    p.r(bx + UW - 48, by + 4, 4, bh * 0.55, c["faint"], rx=2)        # its scroll bar: there is more below
    yb = top + UH - TBH[system] - 46
    places = {"Skip This Version": (x + 20, 140)}
    button(p, x + 20, yb, "Skip This Version", w=140)
    last = {"replace": "Update", "flatpak": "Download", "portable": "Show Release Page"}[kind]
    lw_ = 150 if kind == "portable" else 100
    bx_ = x + UW - 20 - lw_
    button(p, bx_, yb, last, w=lw_, default=True)
    places[last] = (bx_, lw_)
    button(p, bx_ - 84, yb, "Later", w=76)
    places["Later"] = (bx_ - 84, 76)
    p.badge("P6", x + UW - 10, top + 6)
    return top, yb, places


def update_available(c, system="mac"):
    p = Pic(UW + 40, UH + 40, c)
    top, yb, pl = update_window(p, 20, 20, system=system)
    tip_in(p, pl["Skip This Version"][0], 0, "Skip This Version: don't tell me about 0.2.40 again; a later "
           "version is still offered", 20, UW, 300, above=yb)
    return p


def update_portable_linux(c):
    """The portable Linux binary: it can't tell where it was put, so it points to the release page."""
    p = Pic(UW + 40, UH + 40, c)
    top, yb, pl = update_window(p, 20, 20, "portable", system="linux")
    tip_in(p, pl["Show Release Page"][0], 0, "Show Release Page: open the 0.2.40 page on GitHub in the browser "
           "(Enter)", 20, UW, 300, above=yb)
    return p


def update_flatpak(c):
    p = Pic(UW + 40, UH + 40, c)
    top, yb, pl = update_window(p, 20, 20, "flatpak", system="linux")
    tip_in(p, pl["Download"][0], 0, "Download: save the checked .flatpak of 0.2.40 to Downloads and show it "
           "(Enter)", 20, UW, 300, above=yb)
    return p


PH = 270


def progress_window(p, x, y, state="downloading", system="mac"):
    """The window while updating: the bar, the size, the steps (the current one bold)."""
    c = p.c
    top = frame(p, x, y, UW, PH, "Software Update", system)
    icon(p, x + 20, top + 18, 48)
    p.t(x + 84, top + 38, "Updating Herb's DM to 0.2.40", 14, bold=True)
    done = state != "downloading"
    p.t(x + 84, top + 58, "38.0 of 38.0 MB" if done else "12.4 of 38.0 MB", 12.5, c["dim"])
    segbar(p, x + 84, top + 70, UW - 104, 8, 1 if done else 12.4 / 38.0, "run")
    sy = top + 100
    now = {"downloading": 0, "checking": 1, "replacing": 2}[state]
    for i, s in enumerate(["Downloading", "Checking SHA-256", "Replacing", "Restarting"]):
        ly = sy + i * 22
        if i < now:
            glyph(p, "tick", x + 92, ly + 11, c["ok"], 0.8)
        elif i == now:
            p.ci(x + 92, ly + 11, 4.5, c["acc"])
        else:
            p.ci(x + 92, ly + 11, 4, None, c["faint"], 1.2)
        p.t(x + 104, ly + 15.5, s, 12.5, c["text"] if i <= now else c["dim"], bold=i == now)
    yb = top + PH - TBH[system] - 44
    button(p, x + UW - 20 - 80, yb, "Cancel", w=80)
    p.badge("P7", x + UW - 10, top + 6)
    return top, yb


def update_progress(c):
    """The window while it works, and the same window when the downloaded file's SHA-256 doesn't match."""
    p = Pic(3 * UW + 80, PH + 40, c)
    top, yb = progress_window(p, 20, 20)
    tip_in(p, 20 + UW - 100, 0, "Cancel: stop updating; this copy stays as it is (Esc)", 20, UW, 420, above=yb)
    progress_window(p, 40 + UW, 20, "checking")
    x2 = 60 + 2 * UW
    top2, _ = progress_window(p, x2, 20, "checking")
    modal(p, x2, top2, UW, 20 + PH, "The update couldn't be checked",
          ["The downloaded file's SHA-256 doesn't match the one GitHub publishes, so it was thrown away and this "
           "copy is unchanged."], [("Show Release Page", ""), ("OK", "default")], badge="P7")
    return p


def update_pause(c):
    """Asked after Update when downloads run, as Quit asks it: Cancel is the default."""
    p = Pic(UW + 40, UH + 40, c)
    top, yb, pl = update_window(p, 20, 20)
    _, places = modal(p, 20, top, UW, 20 + UH, "Downloads are running. Pause them and update?",
                      ["They go on after Herb's DM restarts."], [("Cancel", "default"), ("Pause and Update", "")],
                      aw=400, badge="P7")
    bx, by, bw = places["Pause and Update"]
    tip_in(p, bx, by + 30, "Pause and Update: pause the 2 running downloads, update and restart; they go on "
           "after it", 20, UW, 360)
    return p


def update_cant_replace(c):
    """The checked download is kept when this copy can't replace itself: a folder it can't write (or the Flatpak),
    and a Mac copy opened where the browser saved it."""
    p = Pic(2 * UW + 60, PH + 40 + 30, c)
    for i, (title, text, system) in enumerate([
            ("Herb's DM 0.2.40 was downloaded and checked",
             "Open it from Downloads to install it over this copy.", "mac"),
            ("Herb's DM 0.2.40 was downloaded and checked",
             "Move the checked 0.2.40 from Downloads to Applications, in place of this copy, and open it.", "mac")]):
        x = 20 + i * (UW + 20)
        top, _ = progress_window(p, x, 20, "replacing")
        _, places = modal(p, x, top, UW, 20 + PH, title, [text], [("OK", ""), (WORDS[system]["folder"], "default")],
                          badge="P7")
        if i == 1:
            bx, by, bw = places["Show in Finder"]
            tip_in(p, bx, by + 30, "Show in Finder: show the checked 0.2.40 in Downloads (Return)", x, UW, 300)
    return p


def update_none(c):
    """Check for Updates… when this is the newest: the window holds only the answer."""
    w, h = 400, 186
    p = Pic(w + 40, h + 40, c)
    top = frame(p, 20, 20, w, h, "Software Update")
    cx = 20 + w / 2
    icon(p, cx - 22, top + 14, 44)
    p.t(cx, top + 80, "Herb's DM 0.2.31 is the newest version", 13.5, anchor="middle", bold=True)
    p.t(cx, top + 100, "Checked just now on GitHub.", 12, c["dim"], "middle")
    button(p, cx - 32, top + 116, "OK", w=64, default=True)
    p.badge("P7", 20 + w - 10, top + 6)
    return p


def systems(c):
    """Linux and Windows: their own title bars (fixed-size windows keep only close) and words, for Settings ▸
    General and for Software Update."""
    s = 0.62
    cols = [lambda sy: settings_page(c, "General", system=sy, badges=False),
            lambda sy: sw_enter(c, sy),
            lambda sy: sw_folder(c, sy)]
    pics = {sy: [f(sy) for f in cols] for sy in ("linux", "windows")}
    colw = [max(pics[sy][i].w for sy in pics) * s for i in range(3)]
    rowh = {sy: max(q.h for q in pics[sy]) * s for sy in pics}
    pad, lab = 20, 30
    p = Pic(int(sum(colw) + 4 * pad), int(sum(rowh.values()) + 2 * lab + 3 * pad), c)
    y = pad
    for sy, name in (("linux", "Linux (GNOME)"), ("windows", "Windows 11")):
        p.t(pad, y + 16, name, 15, bold=True)
        p.t(pad + tw(name, 15) * 1.12 + 16, y + 16, {"linux": "Open at login: “…in the status area, or minimized…” · the Flatpak's Download · Show in Folder "
                                                       "· Enter",
                                              "windows": "Open at login: “…in the notification area” · Show in Folder "
                                                         "· Enter"}[sy], 12.5, c["dim"])
        x = pad
        for i, q in enumerate(pics[sy]):
            p.raw(f'<svg x="{x:.1f}" y="{y + lab:.1f}" width="{q.w * s:.1f}" height="{q.h * s:.1f}" '
                  f'viewBox="0 0 {q.w} {q.h}">{q.inner()}</svg>')
            x += colw[i] + pad
        y += lab + rowh[sy] + pad
    return p


def sw_enter(c, system):
    p = Pic(UW + 40, UH + 40, c)
    p.nobadge = True
    if system == "linux":       # the Flatpak
        top, yb, pl = update_window(p, 20, 20, "flatpak", system=system)
        tip_in(p, pl["Download"][0], 0, "Download: save the checked .flatpak of 0.2.40 to Downloads and show it "
               "(Enter)", 20, UW, 300, above=yb)
        return p
    top, yb, pl = update_window(p, 20, 20, system=system)
    tip_in(p, pl["Update"][0], 0, "Update: download 0.2.40 from GitHub, check it against the SHA-256 GitHub "
           "publishes, replace this copy and restart (Enter)", 20, UW, 300, above=yb)
    return p


def sw_folder(c, system):
    p = Pic(UW + 40, PH + 40, c)
    p.nobadge = True
    top, _ = progress_window(p, 20, 20, "replacing", system)
    modal(p, 20, top, UW, 20 + PH, "Herb's DM 0.2.40 was downloaded and checked",
          ["Open it from Downloads to install it over this copy."],
          [("OK", ""), ("Show in Folder", "default")])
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
    ("podcast-ep12.mp3", "", "Failed (404 Not Found)", "0 B / Unknown", "", "", "", "0 of 1", "Yesterday 22:14",
     "fail", 0, None),
    ("report.pdf", "tax 2026", "Finished", "2.4 MB", "", "", "4", "1 of 1", "Yesterday 18:02", "done", 1, None),
    ("README.md", "", "Finished", "4 KB", "", "", "1", "1 of 1", "Yesterday 17:40", "done", 1, None),
    ("archive-part2.rar", "", "Finished", "1.9 GB", "", "", "32", "3 of 3", "2 Dec 11:30", "done", 1, None),
]
# Status widened for "Failed · retry 2 of 3 in 4:12" (taken from Note, Size, Time Left and Date Added)
RETRY_COLS = [("Name", 236), ("Note", 86), ("Status", 196), ("Size", 112), ("Speed", 64), ("Time Left", 64),
              ("Connections", 84), ("Mirrors", 58), ("Date Added", 99)]
RETRY_SIDE = [(a, g, {"Downloading": 0, "Paused": 0, "Finished": 5, "Unfinished": 3}.get(a, n), t)
              for a, g, n, t in base.SIDE_ITEMS]


def main_custom(c, rows, cols, side, dis, sel, menu_open=False):
    p = Pic(W + 40, H + 40, c)
    x0, y0 = 20, 20
    top = frame(p, x0, y0, W, H, "Herb's Download Manager", fixed=False)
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
    p, x0, y0, body, foot_y, xs, lx = main_custom(c, RETRY_ROWS, RETRY_COLS, RETRY_SIDE, {"pause", "startq"}, (1,))
    text = "1 selected  ·  0 active  ·  Queue done  ·  3 failed, 2 to retry  ·  retry 2 of 3 in 4:12"
    p.t(x0 + 12, foot_y + 17, text, 12, c["dim"])
    bx = x0 + 12 + tw(text, 12) + 14
    rw = link_button(p, bx, foot_y, "Retry Now")
    sw = link_button(p, bx + rw + 6, foot_y, "Stop Retrying")
    p.badge("P8", bx + rw + sw + 18, foot_y + 1)
    status_x = lx + 236 + 86
    p.badge("P8", status_x + 190, body + 27 + 34 + 6)
    tip_in(p, status_x + 10, body + 27 + 2 * 34 - 4, "Failed: the connection was reset. Retry 2 of 3 starts in "
           "4:12, when the queue's failed downloads go back in it", x0, W, 700)
    tip_in(p, bx + rw + 6, 0, "Stop Retrying: no more retries; the 2 downloads stay failed", x0, W, 420,
           above=foot_y)
    p.r(x0, y0, W, H, None, c["frame"], rx=10)
    return p


def main_update(c):
    p, x0, y0, body, foot_y, xs, lx = main_custom(c, base.ROWS, base.COLS, base.SIDE_ITEMS, {"startq"}, (0,),
                                                  menu_open=True)
    # as the footer's notes are drawn (../mockups.py footer()), without the dot
    text = "1 selected  ·  2 active  ·  10.7 MB/s  ·  Queue running, 1 waiting"
    p.t(x0 + 12, foot_y + 17, text, 12, c["dim"])
    nx = x0 + 12 + tw(text, 12) + 16
    note = "Version 0.2.40 is available"
    p.t(nx, foot_y + 17, note, 12, c["text"])
    ux = nx + tw(note, 12) + 10
    link_button(p, ux, foot_y, "Update…")
    p.badge("P9", ux + 86, foot_y + 1)
    tip_in(p, ux, 0, "Update: show what's new in 0.2.40 and update", x0, W, 420, above=foot_y)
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
    tip_in(p, mx - 296, ys2["Check for Updates…"] + 30, "Check for Updates: ask GitHub now whether a newer version "
           "is available", x0, W, 300)
    p.r(x0, y0, W, H, None, c["frame"], rx=10)
    return p


def main():
    os.makedirs(OUT, exist_ok=True)
    pics = {
        "settings-general": lambda c: settings_page(c, "General"),
        "settings-general-checking": lambda c: settings_page(c, "General", state="checking"),
        "settings-general-test-copy": lambda c: settings_page(c, "General", state="testcopy"),
        "settings-queue": lambda c: settings_page(c, "Queue"),
        "settings-queue-off": lambda c: settings_page(c, "Queue", state="retry-off"),
        "settings-browser": lambda c: settings_page(c, "Browser"),
        "settings-browser-empty": lambda c: settings_page(c, "Browser", sites=False),
        "settings-browser-add": settings_browser_add,
        "settings-pages": settings_pages,
        "update-available": update_available,
        "update-pause": update_pause,
        "update-progress": update_progress,
        "update-cant-replace": update_cant_replace,
        "update-none": update_none,
        "update-flatpak": update_flatpak,
        "update-portable-linux": update_portable_linux,
        "systems": systems,
        "main-retry": main_retry,
        "main-update": main_update,
    }
    for name, f in pics.items():
        for c, suffix in ((LIGHT, ""), (DARK, "-dark")):
            with open(os.path.join(OUT, f"{name}{suffix}.svg"), "w") as fh:
                fh.write(f(c).svg())


if __name__ == "__main__":
    main()
