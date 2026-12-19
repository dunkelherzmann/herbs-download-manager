#!/usr/bin/env python3
"""Rough mockups of the misterdownloadmanager features approved on 2026-12-07 (ideas seen in other apps; nothing
of their code or look), desktop and browser extension:
  round 1: Settings ▸ Browser's Take over downloads (sites, file types, browsers), the extension button's hover when
           a rule leaves a download to the browser, the extension's list with This Page · Downloads, Settings ▸
           Connections' Secure DNS;
  round 2: New Download for a torrent, a torrent's details (Info, Files, Peers, Trackers), torrents and unpacking in
           the main list, Settings ▸ Torrents, Settings ▸ Downloads' unpack rows, an archive's password.

Draws with ../pelican-features/mockups.py's and ../mockups.py's helpers and greys, light (NAME.svg) and dark
(NAME-dark.svg). Orange "P" numbers are the rows of README.md here; plain numbers are rows of ../references.md.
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
                     table_header, list_rows, W, H, FOOT, SIDE, TBH)

_spec = importlib.util.spec_from_file_location("pelican", os.path.join(DESKTOP, "pelican-features", "mockups.py"))
pel = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pel)
frame, tip_in, wrap, icon, popup_dim, link_button = pel.frame, pel.tip_in, pel.wrap, pel.icon, pel.popup_dim, \
    pel.link_button

OUT = sys.argv[1] if len(sys.argv) > 1 else "."
ICON = pel.ICON

# ---------------------------------------------------------------- small helpers


def small_btn(p, x, y, g, pressed=False, dim=False, w=26, h=22):
    """A small framed square button (the lists' + and −, the rows' icon buttons)."""
    c = p.c
    p.r(x, y, w, h, c["sel"] if pressed else c["btn"], c["frame"] if c["name"] == "light" else None, rx=4, sw=0.6)
    draw_glyph(p, g, x + w / 2, y + h / 2, c["faint"] if dim else c["text"], 0.8)
    return w


def draw_glyph(p, g, x, y, col, s=1.0):
    """../mockups.py's glyphs, and the few these pictures add."""
    k = s

    def P(d, fill=None, sw=1.6):
        p.raw(f'<g transform="translate({x:.1f},{y:.1f}) scale({k})"><path d="{d}" fill="{fill or "none"}" '
              f'stroke="{col}" stroke-width="{sw}" stroke-linejoin="round" stroke-linecap="round"/></g>')
    if g == "open":          # Open: a box with an arrow leaving its corner
        P("M-1 -6 h-5 v12 h12 v-5 M1 1 l6 -7 M2 -6 h5 v5")
    elif g == "stopshare":   # Stop Sharing: an up arrow with a bar over it
        P("M0 7 v-10 M-4 0 l4 -4 l4 4 M-6 -7 h12")
    elif g == "magnet":
        P("M-6 -6 v5 a6 6 0 0 0 12 0 v-5 M-6 -3 h3 M3 -3 h3 M-3 -6 v5 a3 3 0 0 0 6 0 v-5")
    elif g == "lock":
        P("M-5 -1 h10 v8 h-10 Z M-3 -1 v-3 a3 3 0 0 1 6 0 v3")
    elif g == "spinner":
        p.ci(x, y, 7 * k, None, p.c["line"], 2)
        p.p(f"M{x} {y - 7 * k} a{7 * k} {7 * k} 0 0 1 {7 * k} {7 * k}", stroke=p.c["acc"], sw=2)
    else:
        glyph(p, g, x, y, col, s)


MAGNET = ("magnet:?xt=urn:btih:9f3c41d2a07be5c0e81f44a9b3d6c2e7a5f01b88&dn=Blender+Open+Movies"
          "&tr=udp%3A%2F%2Ftracker.example.org%3A1337%2Fannounce&tr=https%3A%2F%2Ftracker.example.net%2Fannounce"
          "&tr=udp%3A%2F%2Fold.example.com%3A80%2Fannounce")


def char_lines(s, size, width):
    """A link has no spaces: it wraps at the box's edge, character by character."""
    out, cur = [], ""
    for ch in s:
        if tw(cur + ch, size) * 1.12 > width and cur:
            out.append(cur)
            cur = ch
        else:
            cur += ch
    return out + [cur]


def link_box(p, x, y, w, text, size=12.5):
    """A link field that keeps all its text inside: it grows a line at a time. Returns its height."""
    lines = char_lines(text, size, w - 20)
    h = 8 + 17 * len(lines)
    p.r(x, y, w, h, p.c["field"], p.c["frame"], rx=5)
    for i, ln in enumerate(lines):
        p.t(x + 7, y + 17 + 17 * i, ln, size)
    return h


def tri(p, x, y, on):
    """A tri-state checkbox: some of a folder's files ticked."""
    c = p.c
    if on == "some":
        p.r(x, y, 14, 14, c["acc"], rx=3)
        p.l(x + 3.5, y + 7, x + 10.5, y + 7, "#ffffff", 2, "round")
    else:
        checkbox(p, x, y, on)


def scaled(p, x, y, q, s):
    p.raw(f'<svg x="{x:.1f}" y="{y:.1f}" width="{q.w * s:.1f}" height="{q.h * s:.1f}" '
          f'viewBox="0 0 {q.w} {q.h}">{q.inner()}</svg>')


def grid(c, pics, caps, cols, s, pad=20, lab=28):
    """Several pictures, scaled, in a grid, each under its caption."""
    rows = (len(pics) + cols - 1) // cols
    cw = max(q.w for q in pics) * s
    rh = [max(q.h for q in pics[r * cols:(r + 1) * cols]) * s for r in range(rows)]
    p = Pic(int(cols * cw + (cols + 1) * pad), int(sum(rh) + rows * (lab + pad) + pad), c)
    y = pad
    for r in range(rows):
        for i, (q, cap) in enumerate(zip(pics[r * cols:(r + 1) * cols], caps[r * cols:(r + 1) * cols])):
            x = pad + i * (cw + pad)
            p.t(x + 16, y + 14, cap, 14, bold=True)
            scaled(p, x, y + lab, q, s)
        y += rh[r] + lab + pad
    return p


# ---------------------------------------------------------------- Settings pages (seven, with Torrents)

PAGES = ["General", "Downloads", "Connections", "Queue", "Streamed Video", "Browser", "Torrents"]
SEG = 106
SW = SEG * len(PAGES) + 60

SITES = ["example.com", "files.example.org", "video.example.net"]
TYPES = ["pdf", "txt", "ics"]


def settings(c, page, state="", tips=True, badges=True, system="mac", extra=0):
    """Each page's window ends at its last line (or `extra` lower, room for an open menu)."""
    h = settings_body(c, page, state, False, False, 2000, system)[1] + extra
    return settings_body(c, page, state, tips, badges, h, system)[0]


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
    if page == "Torrents":
        p.badge("P21", tx + SEG * len(PAGES) - 4, sy)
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

    def dimline(s, col=None):
        nonlocal y
        p.t(fx, y + 4, s, 11.5, col or c["dim"])
        y += 20

    def listbox(items, sel=None, empty=(), typing=None, bad=None, lw=330, lh=96, pressed=False, key="l"):
        """A list with + and − under it (as lists are in macOS's settings). typing: the new row typed in place."""
        nonlocal y
        ys[key] = y
        p.r(fx, y, lw, lh, c["bg"], c["frame"], rx=4)
        rows = list(items)
        for i, s in enumerate(rows):
            ry = y + 4 + i * 22
            if i == sel:
                p.r(fx + 3, ry, lw - 6, 20, c["sel"], rx=4)
            elif i % 2:
                p.r(fx + 1, ry, lw - 2, 20, c["stripe"])
            p.t(fx + 10, ry + 14.5, s, 12.5)
        if typing is not None:
            ry = y + 4 + len(rows) * 22
            p.r(fx + 4, ry, lw - 8, 20, c["field"], c["red"] if bad else c["acc"], rx=4, sw=2)
            p.t(fx + 10, ry + 14.5, typing, 12.5, c["red"] if bad else None)
            cx_ = fx + 10 + tw(typing, 12.5) + 1
            p.l(cx_, ry + 4, cx_, ry + 16, c["text"], 1.2)
        if not rows and typing is None:
            for i, s in enumerate(empty):
                p.t(fx + lw / 2, y + lh / 2 - 2 + 17 * i - 8 * (len(empty) - 1), s, 12.5, c["dim"], "middle")
        y += lh + 6
        ys[key + "pm"] = y
        small_btn(p, fx, y, "plus", pressed=pressed)
        small_btn(p, fx + 28, y, "minus", dim=sel is None)
        y += 30

    if page == "Browser":
        only_types = state in ("types-empty",)
        typing = state == "types-typing"
        split = state == "types-split"
        no_browsers = state == "no-browsers"
        head("Take over downloads")
        row("From sites:", lambda yy: popup(p, fx, yy, 200, "All sites except these"), key="sites")
        listbox(SITES, sel=None, key="sl")
        p.t(fx + 64, ys["slpm"] + 15.5, "example.com covers its subdomains; www. is ignored", 11.5, c["dim"])
        y += 4
        row("File types:", lambda yy: popup(p, fx, yy, 200, "Only these types" if only_types else
                                            "All types except these"), key="types")
        types = [] if (only_types or typing) else (["pdf", "txt", "ics", "zip", "rar", "7z"] if split else TYPES)
        listbox(types, sel=None if not split else 3, typing="zip rar 7z" if typing else None, pressed=typing,
                empty=("No file types yet:", "no download is taken over"), key="tl", lh=96 if not split else 140)
        p.t(fx + 64, ys["tlpm"] + 15.5, "Typed without the dot; several at once: zip rar 7z", 11.5, c["dim"])
        y += 4

        def browsers(yy):
            if no_browsers:
                p.t(fx, yy + 13, "The extension hasn't run in any browser yet.", 12.5, c["dim"])
                return
            for i, (b, on) in enumerate((("Chrome", True), ("Edge", True), ("Firefox", False))):
                checkbox(p, fx, yy + 2 + i * 24, on, b)
        row("From browsers:", browsers, 18 if no_browsers else 66, key="browsers")
        if not no_browsers:
            p.t(fx, y + 2, "Unticked, that browser keeps its downloads. This is each browser's", 11.5, c["dim"])
            p.t(fx, y + 18, "Take over downloads switch in the extension too.", 11.5, c["dim"])
            y += 30
        y += 6
        row("Browser extension:", lambda yy: button(p, fx, yy - 1, "Show Extension Folder", w=170), key="ext")
        p.t(fx, y + 2, "Chrome, Edge, Brave and Vivaldi load it unpacked;", 11.5, c["dim"])
        p.t(fx, y + 18, "Firefox as a temporary add-on.", 11.5, c["dim"])
        y += 30
        p.badge("P1", fx + 210, ys["sites"])
        p.badge("P2", fx + 210, ys["types"])
        p.badge("P3", fx + 90, ys["browsers"] + 2)
        if tips and state == "":
            tip_in(p, fx, 0, "Add file types: pdf, or several at once: zip rar 7z", x, w, 400, above=ys["tlpm"])
        elif tips and only_types:
            tip_in(p, fx + 340, ys["types"] + 34, "File types: All types except these sends every type but the listed "
                   "ones to Herb's DM; Only these types, the listed ones only", x, w, 250)
    elif page == "Connections":
        dns = state.startswith("dns") or state == ""
        row("Connections per download:", lambda yy: popup(p, fx, yy, 70, "32"))
        row("Connections per server:", lambda yy: popup(p, fx, yy, 70, "32"))
        row("Speed limit:", lambda yy: (checkbox(p, fx, yy + 5, False, "Limit to"),
                                        field(p, fx + 80, yy, 70, "", placeholder="500"),
                                        popup(p, fx + 156, yy, 80, "KB/s")))
        row("Retries per source:", lambda yy: popup(p, fx, yy, 70, "5"))
        row("Server limits:", lambda yy: (p.t(fx, yy + 16, "2 servers limit connections", 13, c["dim"]),
                                          button(p, fx + 200, yy - 1, "Forget", w=70)))
        custom = state == "dns-custom"
        row("Secure DNS:", lambda yy: popup(p, fx, yy, 200, "Custom…" if custom else "Off"), key="dns")
        if custom:
            field(p, fx, y - 4, 300, "https://dns.example.com/dns-query")
            p.r(fx, y - 4, 300, 24, None, c["red"], rx=5, sw=2)
            y += 26
            p.t(fx, y + 6, "Couldn't reach dns.example.com: it stays Off", 11.5, c["red"])
            y += 22
        p.badge("P10", fx + 210, ys["dns"])
        if custom:
            p.badge("P11", fx + 310, ys["dns"] + 34)
        if state == "dns-menu":
            items = [("Off", "", "t"), "-", ("Cloudflare (1.1.1.1)", ""), ("Google (8.8.8.8)", ""),
                     ("Quad9 (9.9.9.9)", ""), "-", ("Custom…", "")]
            _, mys, mw = menu(p, fx, ys["dns"] + 26, items, w=200, hl="Off")
            if tips:
                tip_in(p, fx + 210, mys["Off"], "Off: names are looked up by the system, as other apps do. The others "
                       "ask that provider over HTTPS, so the network can't see or change the names you download from",
                       x, w, 330)
        elif tips and state == "":
            tip_in(p, lx - 90, ys["dns"] + 28, "Not used for downloads that go through a proxy: the proxy looks up "
                   "their names", x, w, 420)
    elif page == "Downloads":
        on = state != "unpack-off"
        row("Save downloads to:", lambda yy: (p.t(fx, yy + 16, "~/Downloads", 13),
                                              button(p, fx + 100, yy - 1, "Choose…", w=84),
                                              button(p, fx + 192, yy - 1, "Use Downloads", w=120)))
        row("When a file exists:", lambda yy: popup(p, fx, yy, 200, "Ask"))
        row("", lambda yy: checkbox(p, fx, yy + 5, False, "Keep the server's date for finished files"), 18)
        row("", lambda yy: checkbox(p, fx, yy + 5, True, "Look for checksum files next to the link"), 18)
        y += 6
        row("Archives:", lambda yy: checkbox(p, fx, yy + 5, on, "Unpack archives when they finish"), 18,
            key="unpack")
        row("Then the archive:", lambda yy: (popup if on else popup_dim)(p, fx, yy, 170, "Stays"), key="then",
            dim=not on)
        p.badge("P22", fx + 20 + tw("Unpack archives when they finish") + 24, ys["unpack"] + 12)
        if state == "unpack-menu":
            menu(p, fx, ys["then"] + 26, [("Stays", "", "t"), ("Goes to the Trash", "")], w=170, hl="Goes to the Trash")
            if tips:
                tip_in(p, fx + 180, ys["then"] + 30, "Goes to the Trash: once unpacked, the archive is moved to the "
                       "Trash, so it can be put back. A failed unpack always keeps it", x, w, 300)
        elif tips and on:
            tip_in(p, fx, ys["then"] + 30, "Unpacks a finished .zip, .7z, .tar, .tar.gz, .tar.bz2, .tar.xz or "
                   ".tar.zst into a folder beside it with its name. Any archive can also be unpacked from its menu",
                   x, w, 420)
        elif tips:
            tip_in(p, fx, ys["then"] + 28, "Then the archive: whether it stays or goes to the Trash once unpacked. "
                   "Dimmed: turn on Unpack archives when they finish first", x, w, 360)
    elif page == "Torrents":
        row("After a torrent finishes:", lambda yy: popup(p, fx, yy, 210, "Share until ratio 1.0"), key="after")
        row("Upload speed limit:", lambda yy: (checkbox(p, fx, yy + 5, False, "Limit to"),
                                               field(p, fx + 80, yy, 70, "", placeholder="500"),
                                               popup(p, fx + 156, yy, 80, "KB/s")), key="up")
        if state == "menu":
            y += 20     # the open menu covers this row's help line: leave it out rather than show a stray end of it
        else:
            dimline("Torrents' downloading follows Connections ▸ Speed limit.")
        y += 4
        if state == "menu":
            menu(p, fx, ys["after"] + 26, [("Stop at once", ""), ("Share until ratio 1.0", "", "t"),
                                           ("Share until stopped", "")], w=210, hl="Share until stopped")
            if tips:
                tip_in(p, fx, ys["after"] + 108, "Share until stopped: a finished torrent goes on sending to "
                       "others until you press Stop Sharing or quit", x, w, 300)
        elif tips:
            tip_in(p, fx + 250, ys["after"] + 2, "After a torrent finishes: Share until ratio 1.0 goes on sending to "
                   "others until it has shared as much as it took, then stops", x, w, 290)
    return p, y + 10 - top + TBH[system]


def settings_browser_states(c):
    states = [("types-empty", "1. Only these types, with no types yet"),
              ("types-typing", "2. + pressed: several types typed in one row"),
              ("types-split", "3. Return: each type becomes its own row"),
              ("no-browsers", "4. The extension hasn't run in any browser yet")]
    pics = [settings(c, "Browser", s, badges=False) for s, _ in states]
    return grid(c, pics, [t for _, t in states], 2, 0.66)


def settings_dns_states(c):
    pics = [settings(c, "Connections", "dns-menu", badges=False, extra=134),
            settings(c, "Connections", "dns-custom", badges=False, extra=10)]
    return grid(c, pics, ["1. The Secure DNS menu, Off's hover text", "2. Custom…: an address that can't be reached"],
                2, 0.72)


def settings_unpack_states(c):
    pics = [settings(c, "Downloads", "unpack-menu", badges=False, extra=70),
            settings(c, "Downloads", "unpack-off", badges=False, extra=70)]
    return grid(c, pics, ["1. Then the archive's menu", "2. Unpack off: Then the archive dimmed"], 2, 0.72)


# ---------------------------------------------------------------- the browser: the extension's button

EXT_L = dict(LIGHT, bg="#f2f2f4", card="#ffffff", line="#dcdce0", text="#1d1d1f", dim="#6e6e73", btn="#f5f5f7",
             frame="#dcdce0", acc="#007aff", red="#d70015", ok="#248a3d", field="#ffffff", sel="#e5efff")
EXT_D = dict(DARK, bg="#232325", card="#1c1c1e", line="#38383a", text="#f5f5f7", dim="#98989d", btn="#2c2c2e",
             frame="#38383a", acc="#0a84ff", red="#ff453a", ok="#30d158", field="#1c1c1e", sel="#16304f")


def ext(c):
    return EXT_L if c["name"] == "light" else EXT_D


def browser_bar(p, x, y, w, url, badge=None, badge_col=None, kind="Chrome"):
    """A rough browser toolbar (no browser's own look): ‹ › ⟳, the address field, then the extensions' buttons with
    Herb's DM's last, then the browser's own end of the bar: Chrome's profile and ⋮ menu, or Firefox's ☰ menu after
    its extensions button. Returns the centre of Herb's DM's button."""
    c = p.c
    p.r(x, y, w, 40, c["title"])
    p.l(x, y + 40, x + w, y + 40, c["line"])
    for i, g in enumerate(("chev", "chev", "clock")):
        if i == 0:
            p.raw(f'<g transform="translate({x + 18},{y + 20}) scale(-1,1)">')
            glyph(p, "chev", 0, 0, c["dim"], 0.9)
            p.raw('</g>')
        else:
            glyph(p, g, x + 18 + 26 * i, y + 20, c["dim"], 0.9)
    ff = kind == "Firefox"
    p.r(x + 90, y + 8, w - 250, 24, c["bg"], rx=5 if ff else 12)
    p.t(x + 106, y + 24.5, url, 12.5, c["dim"])
    p.r(x + w - 146, y + 10, 20, 20, c["tile"], rx=4)      # another extension's button
    bx = x + w - 112
    icon(p, bx, y + 10, 20)
    if ff:      # Firefox: the extensions button, then ☰
        p.r(x + w - 70, y + 10, 20, 20, c["tile"], rx=4)
        glyph(p, "menu", x + w - 26, y + 20, c["dim"], 0.9)
    else:       # Chrome: the profile, then ⋮
        p.ci(x + w - 56, y + 20, 10, c["tile"])
        for k in (-6, 0, 6):
            p.ci(x + w - 24, y + 20 + k, 1.8, c["dim"])
    if badge:
        bw = max(14, tw(badge, 10) + 8)
        p.r(bx + 12, y + 22, bw, 13, badge_col or c["acc"], rx=6.5)
        p.t(bx + 12 + bw / 2, y + 32, badge, 10, "#ffffff", "middle", bold=True)
    return bx + 10, y + 40


def extension_button(c):
    """The button's "!" and its hover text, for each rule that can leave a download to the browser; the third in
    Firefox, whose downloads Herb's DM is set not to take over."""
    rows = [("Chrome", "example.com/files/report.pdf", "Left to the browser: .pdf files aren't taken over",
             "File types"),
            ("Chrome", "example.com/setup.dmg", "Left to the browser: example.com is on Herb's DM's list", "From sites"),
            ("Firefox", "files.example.org/photos.zip",
             "Left to the browser: Herb's DM doesn't take over Firefox's downloads", "From browsers")]
    w = 760
    p = Pic(w + 40, len(rows) * 136 + 30, c)
    for i, (browser, url, text, rule) in enumerate(rows):
        y = 20 + i * 136
        p.t(20, y + 12, f"{i + 1}. Refused by {rule}, in {browser}", 13.5, bold=True)
        p.r(20, y + 22, w, 104, c["bg"], c["frame"], rx=8)
        # the browser's tab strip, naming the browser (rough: no browser's own look)
        p.r(20, y + 22, w, 24, c["side"], rx=8)
        p.r(20, y + 34, w, 12, c["side"])
        p.r(30, y + 26, 200, 20, c["title"], rx=5)
        p.t(42, y + 40, browser + " · a page", 11.5, c["dim"])
        cx, by = browser_bar(p, 20, y + 46, w, url, "!", c["red"], kind=browser)
        base.tip(p, 20 + w - 8, by + 4, text, "end", width=560)
        if i == 0:
            p.badge("P4", cx + 18, y + 50)
    return p


# ---------------------------------------------------------------- the extension's list: This Page · Downloads

PW_, BAR_H = 440, 40
DL_ROWS = [
    # glyph, name, line, state, fraction, buttons
    ("film", "Big Buck Bunny.mp4", "12.4 of 38.0 MB · 2.1 MB/s · 0:17 left", "run", .33, ["pause"]),
    ("app", "ubuntu-24.04-desktop-amd64.iso", "2.8 of 5.9 GB · 9.1 MB/s · 5:40 left", "run", .47, ["pause"]),
    ("app", "setup-tools.dmg", "Waiting · 88 MB", "wait", 0, ["pause"]),
    ("doc", "report.pdf", "2.4 MB · Today at 09:14", "done", 1, ["open", "folder"]),
    ("music", "podcast-ep12.mp3", "Failed: 404 Not Found", "fail", 0, ["play"]),
    ("zip", "photos-2026.zip", "1.0 GB · Today at 08:51", "done", 1, ["open", "folder"]),
]
HOVERS = {"pause": "Pause: stop downloading, keeping what's downloaded", "play": "Resume: go on downloading",
          "open": "Open: open the file", "folder": "Show in Finder: show the file in its folder"}


def switch(p, x, y, on, label):
    c = p.c
    p.t(x - 6, y + 12, label, 12, c["dim"], "end")
    p.r(x, y, 28, 16, c["acc"] if on else c["btn"], c["line"] if not on else None, rx=8)
    p.ci(x + (20 if on else 8), y + 8, 6, "#ffffff")


def popup_list(p, x, y, view="Downloads", state="list", tips=True, badges=True):
    """The extension's list as its toolbar button opens it. Returns its height."""
    c = p.c
    rows = DL_ROWS if state == "list" else []
    body_h = {"list": len(rows) * 62 + 8, "empty": 170, "off": 170}[state]
    h = 34 + 40 + body_h + BAR_H
    p.r(x + 2, y + 4, PW_, h, "#00000026", rx=10)
    p.r(x, y, PW_, h, c["bg"], c["line"], rx=10)
    # the title line, as today
    icon(p, x + 12, y + 8, 18)
    p.t(x + 36, y + 21.5, "Herb's DM", 13, bold=True)
    switch(p, x + PW_ - 40 - tw("Take over downloads", 12) * 1.08 - 30 - 28, y + 9, True, "This site")
    switch(p, x + PW_ - 40, y + 9, True, "Take over downloads")
    p.l(x, y + 34, x + PW_, y + 34, c["line"])
    # the segmented row
    sy = y + 42
    sw = 220
    sx = x + (PW_ - sw) / 2
    p.r(sx, sy, sw, 24, c["btn"], c["line"], rx=6)
    for i, t in enumerate(("This Page", "Downloads")):
        if t == view:
            p.r(sx + 2 + i * sw / 2, sy + 2, sw / 2 - 4, 20, c["card"], c["line"], rx=5, sw=0.8)
        p.t(sx + sw / 4 + i * sw / 2, sy + 16, t, 12, anchor="middle", bold=t == view)
    if badges:
        p.badge("P5", sx + sw + 12, sy + 4)
    y0 = y + 74
    places = {}
    if state == "list":
        yy = y0 + 2
        for i, (g, name, line, st, frac, btns) in enumerate(rows):
            p.r(x + 6, yy, PW_ - 12, 56, c["card"], c["line"], rx=6)
            p.r(x + 12, yy + 8, 40, 40, c["btn"], rx=4)
            glyph(p, g, x + 32, yy + 28, c["dim"], 1.1)
            nx, right = x + 62, x + PW_ - 14 - 30 * len(btns)
            p.t(nx, yy + 20, name, 13)
            if st in ("run", "wait"):
                segbar(p, nx, yy + 27, right - nx - 8, 3, frac, "run" if st == "run" else "pause")
            p.t(nx, yy + 46, line, 11.5, c["red"] if st == "fail" else c["dim"])
            bx = right
            for b in btns:
                p.r(bx, yy + 16, 26, 24, c["btn"], c["line"], rx=6)
                draw_glyph(p, b, bx + 13, yy + 28, c["text"], 0.75)
                places[(i, b)] = (bx, yy + 16)
                bx += 30
            yy += 62
        if badges:
            p.badge("P6", x + PW_ - 10, y0 + 6)
    elif state == "empty":
        cx, cy = x + PW_ / 2, y0 + body_h / 2
        glyph(p, "down", cx, cy - 26, c["dim"], 1.8)
        p.t(cx, cy + 10, "No downloads yet", 14, c["dim"], "middle", bold=True)
        if badges:
            p.badge("P8", cx + 80, cy + 4)
    else:
        cx, cy = x + PW_ / 2, y0 + body_h / 2
        p.t(cx, cy - 14, "Herb's Download Manager isn't running.", 13.5, c["text"], "middle")
        button(p, cx - 66, cy + 2, "Open Herb's DM", w=132, default=True, h=24, size=12)
        if badges:
            p.badge("P8", cx + 140, cy - 18)
    # the bottom bar
    fy = y + h - BAR_H
    p.l(x, fy, x + PW_, fy, c["line"])
    off = state == "off"
    q = "Start Queue" if state == "empty" else "Stop Queue"
    bx = x + 8
    for lab in (q, "Stop All"):
        bw = tw(lab, 12) + 20
        p.r(bx, fy + 8, bw, 24, c["btn"], c["line"], rx=6)
        p.t(bx + bw / 2, fy + 24, lab, 12, c["faint"] if off or (lab == "Stop All" and state == "empty") else None,
            "middle")
        places[lab] = (bx, fy + 8)
        bx += bw + 6
    if not off:
        lab = "Open Herb's DM"
        bw = tw(lab, 12) + 20
        p.r(x + PW_ - 8 - bw, fy + 8, bw, 24, c["btn"], c["line"], rx=6)
        p.t(x + PW_ - 8 - bw / 2, fy + 24, lab, 12, anchor="middle")
        places[lab] = (x + PW_ - 8 - bw, fy + 8)
    if badges:
        p.badge("P7", x + PW_ / 2, fy + 2)
    return h, places


def popup_downloads(c):
    c = ext(c)
    p = Pic(PW_ + 140, 640, c)
    p.r(0, 0, p.w, p.h, c["bg"])
    bw = PW_ + 100
    cx, by = browser_bar(p, 20, 20, bw, "releases.example.org/24.04/", "2", c["acc"])
    p.badge("P9", cx + 22, 26)
    x = 20 + bw - PW_ - 4
    h, places = popup_list(p, x, by + 6, "Downloads", "list")
    bx, byy = places[(3, "folder")]
    tip_in(p, bx, 0, HOVERS["folder"], x, PW_, 260, above=byy - 8)
    p.h = int(by + 6 + h + 24)
    return p


def popup_states(c):
    c = ext(c)
    p = Pic(2 * PW_ + 60, 330, c)
    for i, (st, cap) in enumerate((("empty", "1. No downloads yet"), ("off", "2. The app isn't running"))):
        x = 20 + i * (PW_ + 20)
        p.t(x + 4, 30, cap, 14, bold=True)
        h, _ = popup_list(p, x, 44, "Downloads", st)
    p.h = int(44 + h + 24)
    return p


# ---------------------------------------------------------------- torrents: New Download

TREE = [  # depth, kind (dir/file), name, size, ticked (True/False/"some"), open, progress
    (0, "dir", "Sprite Fright", "1.9 GB", True, True, .62),
    (1, "film", "sprite-fright-4k.mp4", "1.8 GB", True, None, .6),
    (1, "doc", "sprite-fright.srt", "48 KB", True, None, 1),
    (1, "photo", "poster.jpg", "2.1 MB", True, None, 1),
    (0, "dir", "Charge", "1.7 GB", "some", True, .30),
    (1, "film", "charge-1080p.mp4", "0.9 GB", True, None, .3),
    (1, "film", "charge-4k.mp4", "0.8 GB", False, None, 0),
    (1, "doc", "notes.txt", "4 KB", True, None, 1),
    (0, "dir", "Wing It!", "1.0 GB", True, False, .05),
    (0, "doc", "credits.txt", "3 KB", True, None, 1),
    (0, "doc", "README.txt", "2 KB", False, None, 0),
    (0, "doc", "blender-open-movies.nfo", "1 KB", True, None, 1),
]
TNAME = "Blender Open Movies"
TREE_LINES = 9


def tree(p, x, y, w, h, progress=False, sel=None, lines=None):
    """The torrent's files as a tree: ▸/▾, a checkbox, the type's glyph, the name, the size (and, while it runs, each
    file's progress). With `lines`, only that many show, with a scroll bar for the rest (New Download's tree)."""
    c = p.c
    cols = [("Name", w - (250 if progress else 110)), ("Size", 100)] + ([("Progress", 150)] if progress else [])
    p.r(x, y, w, h, c["bg"], c["frame"], rx=4)
    table_header(p, x, y, w, cols, sort=None)
    yy = y + 27
    for i, (d, kind, name, size, on, op, frac) in enumerate(TREE):
        if lines is not None and i >= lines:
            break
        if i == sel:
            p.r(x + 3, yy + 1, w - 6, 22, c["sel"], rx=4)
        elif i % 2:
            p.r(x + 1, yy, w - 2, 24, c["stripe"])
        ix = x + 10 + d * 20
        if kind == "dir":
            glyph(p, "chevdown" if op else "chev", ix + 4, yy + 12, c["dim"], 0.7)
        tri(p, ix + 14, yy + 5, on)
        glyph(p, "folder" if kind == "dir" else kind, ix + 42, yy + 12, c["dim"], 0.8)
        label = name + ("  (5 files)" if kind == "dir" and op is False else "")
        p.t(ix + 56, yy + 16.5, label, 12.5, c["text"] if on else c["dim"])
        p.t(x + cols[0][1] + 10, yy + 16.5, size, 12.5, c["text"] if on else c["dim"])
        if progress:
            px_ = x + cols[0][1] + 100 + 10
            if on:
                segbar(p, px_, yy + 10, 90, 4, frac, "done" if frac >= 1 else "run")
                p.t(px_ + 98, yy + 16.5, f"{round(frac * 100)}%", 12, c["dim"])
            else:
                p.t(px_, yy + 16.5, "Skipped", 12, c["faint"])
        yy += 24
    if lines is not None and lines < len(TREE):  # the scroll bar's thumb, over the stripes
        track = h - 27 - 4
        p.r(x + w - 8, y + 29, 4, track * lines / len(TREE), c["faint"], rx=2)
    return yy


def new_window(p, x, y, w, h, title):
    top = frame(p, x, y, w, h, title, fixed=False)
    return top


def torrent_add(c):
    w, h = 660, 548
    p = Pic(w + 40, h + 40, c)
    x = 20
    top = new_window(p, x, 20, w, h, "New Download")
    lx, fx, fw = x + 100, x + 110, w - 130
    y = top + 20
    p.t(lx, y + 16, "Link:", 13, anchor="end")
    field(p, fx, y, fw, "https://torrents.example.org/blender-open-movies.torrent")
    y += 38
    p.t(lx, y + 16, "Torrent:", 13, anchor="end")
    draw_glyph(p, "magnet", fx + 8, y + 12, c["dim"], 0.9)
    p.t(fx + 22, y + 16, TNAME, 13.5, bold=True)
    p.t(fx + 30 + tw(TNAME, 13.5) * 1.08, y + 16, "4.6 GB · 14 files", 13, c["dim"])
    y += 34
    p.t(lx, y + 16, "Files:", 13, anchor="end")
    th = 27 + 24 * TREE_LINES + 4  # as tall as its lines up to 9, ending on a whole line (TREE_LINES in torrent/add.rs)
    tree(p, fx, y, fw, th, lines=TREE_LINES)
    p.badge("P12", fx + fw - 4, y)
    y += th + 8
    p.t(fx, y + 12, "12 of 14 files · 3.8 GB", 12.5, c["dim"])
    y += 30
    p.t(lx, y + 16, "Save to:", 13, anchor="end")
    p.t(fx, y + 16, "~/Downloads/Blender Open Movies", 13)
    button(p, x + w - 20 - 84, y - 1, "Choose…", w=84)
    y += 34
    p.t(fx, y + 4, "A folder named after the torrent, in the folder downloads are saved to", 11.5, c["dim"])
    by = top + h - TBH["mac"] - 46
    bx = x + w - 20
    bx -= button(p, bx - 100, by, "Download", w=100, default=True) + 8
    ax = bx - 70
    bx -= button(p, bx - 70, by, "Add", w=70) + 8
    button(p, bx - 80, by, "Cancel", w=80)
    tip_in(p, ax, 0, "Add: put it in the queue without starting it", x, w, 300, above=by)
    p.badge(14, x + 90, top - 14)
    return p


def torrent_magnet(c, state):
    w, h = 560, 370
    p = Pic(w + 40, h + 40, c)
    x = 20
    top = new_window(p, x, 20, w, h, "New Download")
    lx, fx, fw = x + 100, x + 110, w - 130
    y = top + 20
    p.t(lx, y + 16, "Link:", 13, anchor="end")
    y += link_box(p, fx, y, fw, MAGNET) + 16
    p.r(fx, y, fw, 150, c["sheet"], c["line"], rx=6)
    cx = fx + fw / 2
    if state == "wait":
        draw_glyph(p, "spinner", cx, y + 52, c["acc"], 1.4)
        p.t(cx, y + 88, "Getting the torrent's details from peers…", 13.5, anchor="middle")
        p.t(cx, y + 108, "Up to a minute", 12, c["dim"], "middle")
    else:
        draw_glyph(p, "magnet", cx, y + 50, c["dim"], 1.6)
        p.t(cx, y + 88, "No peer sent the torrent's details: try again later", 13.5, c["red"], "middle")
    p.badge("P13", fx + fw - 4, y)
    by = top + h - TBH["mac"] - 46
    bx = x + w - 20
    if state == "wait":
        bx -= button(p, bx - 100, by, "Download", w=100, disabled=True) + 8
        bx -= button(p, bx - 70, by, "Add", w=70, disabled=True) + 8
        button(p, bx - 80, by, "Cancel", w=80)
    else:
        button(p, bx - 80, by, "Cancel", w=80, default=True)
    return p


def torrent_magnet_states(c):
    pics = [torrent_magnet(c, "wait"), torrent_magnet(c, "fail")]
    return grid(c, pics, ["1. A magnet link: its details come from peers", "2. After 60 seconds with none"], 2, 0.9)


# ---------------------------------------------------------------- torrents: the download window

TABS = ["Info", "Files", "Peers", "Trackers", "Options"]
PEERS = [("203.0.113.24:51413", "Transmission 4.0", "820 KB/s", "40 KB/s", "100%"),
         ("198.51.100.7:6881", "qBittorrent 5.0", "610 KB/s", "0 B/s", "100%"),
         ("192.0.2.140:42069", "libtorrent 2.0", "540 KB/s", "12 KB/s", "84%"),
         ("203.0.113.88:6881", "Deluge 2.1", "0 B/s", "96 KB/s", "12%"),
         ("198.51.100.201:51413", "Transmission 3.0", "0 B/s", "32 KB/s", "41%"),
         ("[2001:db8::5]:6881", "rqbit 8", "0 B/s", "0 B/s", "0%")]
TRACKERS = [("udp://tracker.example.org:1337", "Working", "38", "in 24 min"),
            ("https://tracker.example.net/announce", "Working", "12", "in 28 min"),
            ("DHT", "Working", "51", "in 9 min"),
            ("Peer exchange", "Working", "9", ""),
            ("udp://old.example.com:80", "Not reached", "0", "in 2 min")]


def torrent_window(c, tab):
    w, h = 780, 520
    p = Pic(w + 40, h + 40, c)
    x = 20
    top = new_window(p, x, 20, w, h, TNAME)
    y = top + 16
    pieces = [(i / 40, i / 40 + 1 / 40, "done") for i in range(40) if i % 3 == 0 or i < 8] + \
             [(i / 40, i / 40 + 0.6 / 40) for i in (9, 14, 22)]
    segbar(p, x + 16, y, w - 32, 18, .38, "run", pieces)
    y += 30
    p.t(x + 16, y + 20, "38%", 22, bold=True)
    p.t(x + 76, y + 19, "1.4 GB / 3.8 GB  ·  ↓ 2.1 MB/s  ·  ↑ 180 KB/s  ·  14 peers (3 sending)", 13, c["dim"])
    bx = x + w - 16
    bx -= button(p, bx - 70, y, "Close", w=70) + 8
    button(p, bx - 80, y, "Pause", w=80)
    y += 44
    sw = 85 * len(TABS)
    tx = x + w / 2 - sw / 2
    p.r(tx, y, sw, 26, c["btn"], rx=6)
    for i, t in enumerate(TABS):
        if t == tab:
            p.r(tx + 2 + i * 85, y + 2, 81, 22, c["bg"], c["frame"], rx=5, sw=0.6)
        p.t(tx + 42.5 + i * 85, y + 17.5, t, 12.5, anchor="middle", bold=t == tab)
    p.badge(18, tx + sw, y)
    y += 38
    bh = top + h - TBH["mac"] - 16 - y
    p.r(x + 16, y, w - 32, bh, c["sheet"], c["line"], rx=6)
    ix, iy, iw = x + 28, y + 12, w - 56
    if tab == "Info":
        rows = [("Link", "https://torrents.example.org/blender-open-movies.torrent"),
                ("Folder", "~/Downloads/Blender Open Movies"), ("Size", "3.8 GB chosen of 4.6 GB (12 of 14 files)"),
                ("Hash", "9f3c41d2a07be5c0e81f44a9b3d6c2e7a5f01b88"), ("Pieces", "1,204 of 3,120 (1 MB each)"),
                ("Shared", "Shared 1.2 GB · ratio 0.31"), ("Date Added", "Today 09:40"), ("Date Finished", "Not yet")]
        for k, v in rows:
            p.t(ix + 110, iy + 16, k + ":", 13, c["dim"], "end")
            p.t(ix + 120, iy + 16, v, 13, c["faint"] if v == "Not yet" else None, mono=k == "Hash")
            if k == "Hash":
                hx = ix + 120 + len(v) * 7.9 + 12
                button(p, hx, iy, "Copy", w=60, h=22, size=12)
                tip_in(p, hx, iy + 26, "Copy: copy the torrent's hash", x, w, 260)
            iy += 28
        p.badge("P14", x + w - 30, y + 6)
    elif tab == "Files":
        tree(p, ix, iy, iw, bh - 24, progress=True, sel=6)
        tip_in(p, ix + 24, iy + 27 + 24 * 7, "Tick to download charge-4k.mp4 too; untick a file to stop "
               "downloading it", x, w, 600)
        p.badge("P15", x + w - 30, y + 6)
    elif tab in ("Peers", "Trackers"):
        if tab == "Peers":
            cols = [("Address", 200), ("Client", 160), ("↓ Speed", 100), ("↑ Speed", 100), ("Has", iw - 560)]
            data = PEERS
        else:
            cols = [("Address", 290), ("Status", 200), ("Peers", 80), ("Next Announce", iw - 570)]
            data = TRACKERS
        lh = bh - (58 if tab == "Peers" else 24)
        p.r(ix, iy, iw, lh, c["bg"], c["frame"], rx=4)
        table_header(p, ix, iy, iw, cols, sort=None)
        yy = iy + 27
        for i, row in enumerate(data):
            if i % 2:
                p.r(ix + 1, yy, iw - 2, 26, c["stripe"])
            cx = ix
            for (cn, cw), v in zip(cols, row):
                p.t(cx + 10, yy + 17.5, v, 12.5, c["red"] if v.startswith("Not reached") else
                    (c["dim"] if cn in ("Client", "Next Announce") else c["text"]))
                cx += cw
            yy += 26
        if tab == "Peers":
            p.t(ix, iy + lh + 20, "Peers that take only encrypted connections are left out", 12, c["dim"])
            p.badge("P16", x + w - 30, y + 6)
        else:
            p.badge("P17", x + w - 30, y + 6)
            tip_in(p, ix + 290, iy + 27 + 26 * 5 + 2, "Not reached: the tracker didn't answer in 15 seconds; asked again "
                   "in 2 min", x, w, 300)
    elif tab == "Options":
        p.t(ix + 110, iy + 16, "Speed limit:", 13, anchor="end")
        checkbox(p, ix + 120, iy + 5, False, "Limit to")
        field(p, ix + 200, iy, 70, "", placeholder="10")
        popup(p, ix + 276, iy, 80, "MB/s")
        iy += 92
        p.t(ix + 120, iy + 10, "No checksum to set: every piece is checked against the torrent's hash as it arrives",
            12, c["dim"])
        p.badge("P24", x + w - 30, y + 6)
        tip_in(p, ix + 120, iy - 66, "Speed limit: the most this torrent downloads at; Settings ▸ "
               "Connections' limit still holds for all downloads together", x, w, 380)
    return p


# ---------------------------------------------------------------- the main window: torrents and unpacking

T_ROWS = [
    (TNAME, "", "Downloading 38%", "1.4 GB / 3.8 GB", "2.1 MB/s", "11 min", "14 peers", "", "Today 09:40", "run",
     .38, None),
    ("photos-2026.zip", "Anna's trip", "Unpacking 45%", "1.0 GB", "", "1 min", "", "1 of 1", "Today 08:51", "run",
     .45, None),
    ("holiday.part2.rar", "", "Waiting for parts 3 and 4", "500 MB", "", "", "4", "1 of 1", "Today 08:20", "done",
     1, None),
    ("report.pdf", "tax 2026", "Finished", "2.4 MB", "", "", "4", "1 of 1", "Yesterday 18:02", "done", 1, None),
    ("Photos.zip", "", "Finished · unpacked into Photos", "2.2 GB", "", "", "8", "1 of 1", "Yesterday 08:30", "done",
     1, None),
    ("ubuntu-24.04-desktop.iso", "", "Sharing · ↑ 180 KB/s", "5.9 GB", "", "", "6 peers", "", "2 Dec 09:12",
     "done", 1, None),
]
T_SIDE = [(a, g, {"All": 6, "Compressed": 3, "Documents": 1, "Music": 0, "Video": 0, "Programs": 1, "Downloading": 2,
                  "Paused": 0, "Finished": 4, "Unfinished": 2}.get(a, n), t) for a, g, n, t in base.SIDE_ITEMS]
# The approved columns (../mockups.py COLS); Status grows to its longest text ("Finished · unpacked into Photos") and
# the window grows with it, as rows that need room do (design.md rule 6). "(3 sending)" is in Status's hover text.
T_COLS = [("Name", 236), ("Note", 104), ("Status", 196), ("Size", 120), ("Speed", 70), ("Time Left", 70),
          ("Connections", 84), ("Mirrors", 62), ("Date Added", 122)]
MW = sum(w for _, w in T_COLS) + SIDE + 1
base.KIND_GLYPH[TNAME] = "folder"      # a torrent of several files: the folder glyph


def main_wide(c, rows, sel):
    """../pelican-features' main_custom, in a window as wide as the columns need."""
    p = Pic(MW + 40, H + 40, c)
    x0, y0 = 20, 20
    top = frame(p, x0, y0, MW, H, "Herb's Download Manager", fixed=False)
    p.badge(1, x0 + MW / 2 + 108, y0 + 14)
    p.r(x0, top, MW, base.HDR, c["bar"])
    p.l(x0, top + base.HDR, x0 + MW, top + base.HDR, c["line"])
    _, xs = base.toolbar_buttons(p, x0 + 12, top + 8, {"startq"}, True, top + 4)
    base.right_group(p, x0 + MW - 12, top + 8, xs, False, False, False, True, top + 4)
    body = top + base.HDR + 1
    foot_y = y0 + H - FOOT
    saved = base.SIDE_ITEMS, base.COLS
    base.SIDE_ITEMS, base.COLS = T_SIDE, T_COLS
    try:
        base.sidebar(p, x0, body, foot_y - body)
        lx, lw = x0 + SIDE + 1, MW - SIDE - 1
        table_header(p, lx, body, lw, T_COLS)
        list_rows(p, lx, body + 27, lw, rows, sel=sel)
    finally:
        base.SIDE_ITEMS, base.COLS = saved
    p.r(x0, foot_y, MW, FOOT, c["bar"])
    p.l(x0, foot_y, x0 + MW, foot_y, c["line"])
    p.badge(8, x0 + 30, foot_y + 1)
    p.t(x0 + 12, foot_y + 17, "1 selected  ·  1 active, 1 sharing  ·  2.1 MB/s  ·  Queue running", 12, c["dim"])
    return p, x0, y0, body, foot_y, xs, lx


def main_torrent(c):
    p, x0, y0, body, foot_y, xs, lx = main_wide(c, T_ROWS, (5,))
    st_x = lx + 236 + 104
    ry = body + 27
    # badges sit at the right end of the Note column, clear of the notes and of the status texts
    for k, b in ((0, "P18"), (1, "P20"), (2, "P20"), (4, "P20")):
        p.badge(b, st_x - 14, ry + k * 34 + 17)
    # the sharing torrent right-clicked: its context menu, with Stop Sharing; what doesn't apply is hidden
    items = [("Open", ""), ("Open With", "", ">"), ("Show in Finder", ""), ("Rename…", ""), ("Move To…", ""),
             ("Note…", ""), "-", ("Stop Sharing", ""), ("Restart…", ""), "-", ("Copy Link", ""), ("Properties", ""),
             "-", ("Delete…", "")]
    mx, my = lx + 150, ry + 5 * 34 + 24
    _, mys, mw = menu(p, mx, my, items, w=210, hl="Stop Sharing")
    p.badge("P19", mx + 200, mys["Stop Sharing"] + 11)
    p.badge(12, mx + 200, mys["Delete…"] + 11)
    tip_in(p, mx + 214, mys["Stop Sharing"], "Stop Sharing: stop sending this file to others; it reads Finished · "
           "shared 0.4×", x0, MW, 300)
    p.r(x0, y0, MW, H, None, c["frame"], rx=10)
    return p


def archive_password(c, wrong=False):
    p, x0, y0, body, foot_y, xs, lx = main_wide(c, T_ROWS, (4,))
    top = body - 45
    r, ww, hh = 9, MW - 2, y0 + H - top - 1
    p.raw(f'<path d="M{x0 + 1} {top} h{ww} v{hh - r} a{r} {r} 0 0 1 -{r} {r} h{-(ww - 2 * r)} '
          f'a{r} {r} 0 0 1 -{r} -{r} Z" fill="{c["scrim"]}"/>')
    aw = 400
    cx, y = x0 + MW / 2, top + 16
    ah = 250 + (18 if wrong else 0)
    ax = cx - aw / 2
    p.r(ax + 2, y + 4, aw, ah, "#00000033", rx=12)
    p.r(ax, y, aw, ah, c["sheet"], c["frame"], rx=12)
    icon(p, cx - 22, y + 12, 44)
    p.t(cx, y + 76, "Photos.zip needs a password", 13.5, anchor="middle", bold=True)
    p.t(cx, y + 96, "Type it to unpack the archive. Skip leaves it packed.", 12, c["dim"], "middle")
    fy = y + 112
    field(p, ax + 40, fy, aw - 80, "•••••••" if wrong else "••••", focus=True)
    if wrong:
        p.r(ax + 40, fy, aw - 80, 24, None, c["red"], rx=5, sw=2)
        p.t(ax + 40, fy + 40, "Wrong password: 2 tries left", 12, c["red"])
    by = fy + (64 if wrong else 46)
    button(p, cx - 4 - 80, by, "Skip", w=80)
    button(p, cx + 4, by, "Unpack", w=80, default=True)
    p.badge("P23", ax + aw - 10, y + 6)
    p.badge(21, ax + 10, y + 6)
    tip_in(p, cx - 84, by + 30, "Skip: leave Photos.zip packed; Unpack from its menu tries again (Esc)", x0, MW, 320)
    p.r(x0, y0, MW, H, None, c["frame"], rx=10)
    return p


def main():
    os.makedirs(OUT, exist_ok=True)
    pics = {
        # round 1
        "settings-browser": lambda c: settings(c, "Browser"),
        "settings-browser-states": settings_browser_states,
        "extension-button": extension_button,
        "popup-downloads": popup_downloads,
        "popup-downloads-states": popup_states,
        "settings-connections": lambda c: settings(c, "Connections", extra=52),
        "settings-connections-dns": settings_dns_states,
        # round 2
        "torrent-add": torrent_add,
        "torrent-add-magnet": torrent_magnet_states,
        "torrent-info": lambda c: torrent_window(c, "Info"),
        "torrent-files": lambda c: torrent_window(c, "Files"),
        "torrent-peers": lambda c: torrent_window(c, "Peers"),
        "torrent-trackers": lambda c: torrent_window(c, "Trackers"),
        "torrent-options": lambda c: torrent_window(c, "Options"),
        "main-torrent": main_torrent,
        "settings-torrents": lambda c: settings(c, "Torrents", extra=30),
        "settings-torrents-menu": lambda c: settings(c, "Torrents", "menu", extra=110),
        "settings-downloads-unpack": lambda c: settings(c, "Downloads", extra=70),
        "settings-downloads-unpack-states": settings_unpack_states,
        "archive-password": archive_password,
        "archive-password-wrong": lambda c: archive_password(c, True),
    }
    for name, f in pics.items():
        for c, suffix in ((LIGHT, ""), (DARK, "-dark")):
            with open(os.path.join(OUT, f"{name}{suffix}.svg"), "w") as fh:
                fh.write(f(c).svg())


if __name__ == "__main__":
    main()
