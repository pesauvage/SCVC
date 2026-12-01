#!/usr/bin/env python3
"""Generate the D1 logo and tray icon proposals as SVG files.

Run with `python3 -I design/gen_icons.py` from the repository root. It writes
design/logo/*.svg (app icons, 1024 px canvas) and design/tray/*.svg (16 px
grid template glyphs). Stdlib only, so the output can be regenerated after any
tweak of the geometry below.

Concepts (see design/README.md):
  1. touche-molette : a keycap whose legend is a volume knob
  2. molette        : a potentiometer knob with its scale
  3. cmd-molette    : the command sign with a knob in its centre
  4. molette-fleches: a knob above three arrow keys
"""

import math
import os

ROOT = os.path.dirname(os.path.abspath(__file__))

# The knob pointer and the lit part of the scale: about two thirds of the way.
POINTER_DEG = 50.0  # maths angle, 0 = right, counter-clockwise
SCALE_START, SCALE_SWEEP = 225.0, 270.0
POINTER_T = (SCALE_START - POINTER_DEG) / SCALE_SWEEP


def f(v):
    return f"{v:.2f}".rstrip("0").rstrip(".")


def polar(cx, cy, r, deg):
    a = math.radians(deg)
    return cx + r * math.cos(a), cy - r * math.sin(a)


def squircle(cx=512, cy=512, a=412, n=5.0, steps=256):
    """Superellipse close to the macOS (Big Sur and later) icon tile."""
    pts = []
    for i in range(steps):
        t = 2 * math.pi * i / steps
        c, s = math.cos(t), math.sin(t)
        x = cx + a * math.copysign(abs(c) ** (2 / n), c)
        y = cy + a * math.copysign(abs(s) ** (2 / n), s)
        pts.append(f"{f(x)} {f(y)}")
    return "M" + " L".join(pts) + "Z"


def cmd_path(cx, cy, half_side, r):
    """The command sign: a square whose sides end in four 270 degree loops."""
    o = half_side + r
    d = []
    # Four straight lines through the square, each from loop to loop.
    for sy in (-1, 1):
        d.append(f"M{f(cx - o)} {f(cy + sy * half_side)}H{f(cx + o)}")
    for sx in (-1, 1):
        d.append(f"M{f(cx + sx * half_side)} {f(cy - o)}V{f(cy + o)}")
    for sx in (-1, 1):
        for sy in (-1, 1):
            ccx, ccy = cx + sx * o, cy + sy * o
            p1 = (ccx, ccy - sy * r)  # end of the horizontal line
            p2 = (ccx - sx * r, ccy)  # end of the vertical line
            sweep = 1 if sx * sy > 0 else 0
            d.append(
                f"M{f(p1[0])} {f(p1[1])}A{f(r)} {f(r)} 0 1 {sweep} {f(p2[0])} {f(p2[1])}"
            )
    return "".join(d)


# ---------------------------------------------------------------- palettes

PAL = {
    "light": dict(
        tile_top="#F6F6F8", tile_bot="#D3D4D9", tile_edge="#000000", tile_edge_op="0.10",
        rim="#FFFFFF", rim_op="0.9",
        cap_top="#FFFFFF", cap_bot="#F1F2F4", skirt_top="#E4E5E9", skirt_bot="#B4B6BE",
        knob_top="#FFFFFF", knob_bot="#D9DBE0", grip_top="#F3F4F6", grip_bot="#B9BCC3",
        ink="#2A2B30", lit="#2A2B30", unlit="#C4C6CC", legend="#77797F",
        shadow_op="0.22",
    ),
    "dark": dict(
        tile_top="#3B3C41", tile_bot="#1D1D20", tile_edge="#FFFFFF", tile_edge_op="0.10",
        rim="#FFFFFF", rim_op="0.14",
        cap_top="#66676D", cap_bot="#515258", skirt_top="#46474C", skirt_bot="#232427",
        knob_top="#6A6B71", knob_bot="#45464B", grip_top="#5A5B61", grip_bot="#2E2F33",
        ink="#F2F2F4", lit="#F2F2F4", unlit="#5B5C62", legend="#A9AAB0",
        shadow_op="0.45",
    ),
}


def defs(p, uid):
    return f"""<defs>
  <linearGradient id="{uid}tile" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{p['tile_top']}"/><stop offset="1" stop-color="{p['tile_bot']}"/></linearGradient>
  <linearGradient id="{uid}rim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{p['rim']}" stop-opacity="{p['rim_op']}"/><stop offset="0.5" stop-color="{p['rim']}" stop-opacity="0"/></linearGradient>
  <linearGradient id="{uid}cap" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{p['cap_top']}"/><stop offset="1" stop-color="{p['cap_bot']}"/></linearGradient>
  <linearGradient id="{uid}skirt" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{p['skirt_top']}"/><stop offset="1" stop-color="{p['skirt_bot']}"/></linearGradient>
  <linearGradient id="{uid}knob" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{p['knob_top']}"/><stop offset="1" stop-color="{p['knob_bot']}"/></linearGradient>
  <linearGradient id="{uid}grip" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{p['grip_top']}"/><stop offset="1" stop-color="{p['grip_bot']}"/></linearGradient>
  <filter id="{uid}soft" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="22"/></filter>
  <filter id="{uid}tileshadow" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="14"/></filter>
</defs>"""


def tile(p, uid):
    sq = squircle()
    return (
        f'<path d="{squircle(512, 524, 404)}" fill="#000" opacity="0.28" filter="url(#{uid}tileshadow)"/>'
        f'<path d="{sq}" fill="url(#{uid}tile)"/>'
        f'<path d="{sq}" fill="none" stroke="url(#{uid}rim)" stroke-width="6"/>'
        f'<path d="{sq}" fill="none" stroke="{p["tile_edge"]}" stroke-opacity="{p["tile_edge_op"]}" stroke-width="2"/>'
    )


def keycap(p, uid, x, y, w, h, rx, depth, shadow=True):
    """A keycap seen slightly from the front: skirt, then the top face."""
    out = []
    if shadow:
        out.append(
            f'<rect x="{f(x + 8)}" y="{f(y + depth * 0.8)}" width="{f(w - 16)}" height="{f(h)}" rx="{f(rx)}" '
            f'fill="#000" opacity="{p["shadow_op"]}" filter="url(#{uid}soft)"/>'
        )
    out.append(f'<rect x="{f(x)}" y="{f(y)}" width="{f(w)}" height="{f(h + depth)}" rx="{f(rx)}" fill="url(#{uid}skirt)"/>')
    inset = w * 0.06
    out.append(
        f'<rect x="{f(x + inset)}" y="{f(y + depth * 0.25)}" width="{f(w - 2 * inset)}" height="{f(h - 2 * inset)}" '
        f'rx="{f(rx * 0.82)}" fill="url(#{uid}cap)"/>'
    )
    return "".join(out), (x + w / 2, y + depth * 0.25 + (h - 2 * inset) / 2)


def knob(p, uid, cx, cy, r, grip=True, pointer_from=0.22, pointer_to=0.78, pw=None):
    out = [f'<circle cx="{f(cx)}" cy="{f(cy + r * 0.08)}" r="{f(r)}" fill="#000" opacity="{p["shadow_op"]}" filter="url(#{uid}soft)"/>']
    if grip:
        out.append(f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(r)}" fill="url(#{uid}grip)"/>')
        lines = []
        for i in range(96):
            a = 360 * i / 96
            x1, y1 = polar(cx, cy, r * 0.885, a)
            x2, y2 = polar(cx, cy, r * 0.995, a)
            lines.append(f"M{f(x1)} {f(y1)}L{f(x2)} {f(y2)}")
        out.append(f'<path d="{"".join(lines)}" stroke="#000" stroke-opacity="0.09" stroke-width="{f(r * 0.016)}"/>')
        face = r * 0.87
    else:
        face = r
    out.append(f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(face)}" fill="url(#{uid}knob)"/>')
    out.append(f'<circle cx="{f(cx)}" cy="{f(cy)}" r="{f(face)}" fill="none" stroke="#000" stroke-opacity="0.10" stroke-width="{f(max(2, r * 0.01))}"/>')
    x1, y1 = polar(cx, cy, face * pointer_from, POINTER_DEG)
    x2, y2 = polar(cx, cy, face * pointer_to, POINTER_DEG)
    out.append(
        f'<path d="M{f(x1)} {f(y1)}L{f(x2)} {f(y2)}" stroke="{p["ink"]}" stroke-width="{f(pw or face * 0.11)}" stroke-linecap="round"/>'
    )
    return "".join(out)


def scale(p, cx, cy, r, count, size_from, size_to, kind="dot", width=None):
    out = []
    for i in range(count):
        t = i / (count - 1)
        a = SCALE_START - SCALE_SWEEP * t
        col = p["lit"] if t <= POINTER_T + 1e-6 else p["unlit"]
        s = size_from + (size_to - size_from) * t
        if kind == "dot":
            x, y = polar(cx, cy, r, a)
            out.append(f'<circle cx="{f(x)}" cy="{f(y)}" r="{f(s)}" fill="{col}"/>')
        else:
            x1, y1 = polar(cx, cy, r, a)
            x2, y2 = polar(cx, cy, r + s, a)
            out.append(
                f'<path d="M{f(x1)} {f(y1)}L{f(x2)} {f(y2)}" stroke="{col}" stroke-width="{f(width)}" stroke-linecap="round"/>'
            )
    return "".join(out)


def triangle(cx, cy, size, deg, color):
    pts = [polar(cx, cy, size, deg + k * 120) for k in range(3)]
    d = "M" + "L".join(f"{f(x)} {f(y)}" for x, y in pts) + "Z"
    return f'<path d="{d}" fill="{color}" stroke="{color}" stroke-width="{f(size * 0.35)}" stroke-linejoin="round"/>'


# ---------------------------------------------------------------- the art

def art_touche_molette(p, uid, s=1.0, ox=0, oy=0):
    """Concept 1: a keycap whose legend is a volume knob."""
    W = 620 * s
    x, y = 512 - W / 2 + ox, 512 - W * 0.53 + oy
    cap, (fx, fy) = keycap(p, uid, x, y, W, W * 0.98, 140 * s, 64 * s)
    return (
        cap
        + scale(p, fx, fy, 178 * s, 11, 14 * s, 36 * s, kind="tick", width=12 * s)
        + knob(p, uid, fx, fy, 140 * s, grip=False, pointer_from=0.24, pointer_to=0.78, pw=24 * s)
    )


def art_molette(p, uid, s=1.0):
    """Concept 2: a potentiometer knob with its scale."""
    cx, cy = 512, 520
    return scale(p, cx, cy, 316 * s, 13, 22 * s, 54 * s, kind="tick", width=15 * s) + knob(
        p, uid, cx, cy, 262 * s, grip=True, pointer_from=0.5, pointer_to=0.86, pw=28 * s
    )


def art_cmd_molette(p, uid, s=1.0):
    """Concept 3: the command sign with a knob in its centre."""
    cx = cy = 512
    hs, r = 118 * s, 96 * s
    d = cmd_path(cx, cy, hs, r)
    return (
        f'<path d="{d}" fill="none" stroke="#000" stroke-opacity="{p["shadow_op"]}" stroke-width="{f(62 * s)}" '
        f'stroke-linecap="round" transform="translate(0 {f(14 * s)})" filter="url(#{uid}soft)"/>'
        f'<path d="{d}" fill="none" stroke="{p["ink"]}" stroke-width="{f(58 * s)}" stroke-linecap="round"/>'
        + knob(p, uid, cx, cy, 132 * s, grip=True, pointer_from=0.42, pointer_to=0.84, pw=20 * s)
    )


def art_molette_fleches(p, uid, s=1.0):
    """Concept 4: a knob above three arrow keys (left, down, right)."""
    out = []
    s *= 1.14
    key, gap = 178 * s, 22 * s
    total = 3 * key + 2 * gap
    y = 512 + 70 * s
    x0 = 512 - total / 2
    for i, deg in enumerate((180, 270, 0)):
        cap, (fx, fy) = keycap(p, uid, x0 + i * (key + gap), y, key, key * 0.92, 42 * s, 26 * s)
        out.append(cap)
        out.append(triangle(fx, fy, 22 * s, deg, p["legend"]))
    kcx, kcy = 512, 512 - 120 * s
    out.append(scale(p, kcx, kcy, 168 * s, 9, 9 * s, 22 * s, kind="tick", width=10 * s))
    out.append(knob(p, uid, kcx, kcy, 146 * s, grip=True, pointer_from=0.45, pointer_to=0.84, pw=18 * s))
    return "".join(out)


CONCEPTS = [
    ("1", "touche-molette", art_touche_molette),
    ("2", "molette", art_molette),
    ("3", "cmd-molette", art_cmd_molette),
    ("4", "molette-fleches", art_molette_fleches),
]


def svg(body, size=1024, view=None):
    view = view or f"0 0 {size} {size}"
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="{view}">{body}</svg>\n'


# ---------------------------------------------------------------- tray glyphs (16 grid)

K = "#000"


def ptr(cx, cy, r0, r1, w, color=K):
    x1, y1 = polar(cx, cy, r0, POINTER_DEG)
    x2, y2 = polar(cx, cy, r1, POINTER_DEG)
    return f'<path d="M{f(x1)} {f(y1)}L{f(x2)} {f(y2)}" stroke="{color}" stroke-width="{f(w)}" stroke-linecap="round"/>'


def ticks(cx, cy, r0, r1, n, w):
    out = []
    for i in range(n):
        a = SCALE_START - SCALE_SWEEP * i / (n - 1)
        x1, y1 = polar(cx, cy, r0, a)
        x2, y2 = polar(cx, cy, r1, a)
        out.append(f"M{f(x1)} {f(y1)}L{f(x2)} {f(y2)}")
    return f'<path d="{"".join(out)}" stroke="{K}" stroke-width="{f(w)}" stroke-linecap="round"/>'


def arc(cx, cy, r, w, start=SCALE_START, sweep=SCALE_SWEEP):
    x1, y1 = polar(cx, cy, r, start)
    x2, y2 = polar(cx, cy, r, start - sweep)
    large = 1 if sweep > 180 else 0
    return (
        f'<path d="M{f(x1)} {f(y1)}A{f(r)} {f(r)} 0 {large} 1 {f(x2)} {f(y2)}" fill="none" '
        f'stroke="{K}" stroke-width="{f(w)}" stroke-linecap="round"/>'
    )


def tray_glyph(concept, variant, uid):
    """Return (defs, body) for a template glyph drawn in black on a 16 grid."""
    if concept == "1":
        if variant == "a":
            return "", (
                f'<rect x="1.75" y="1.75" width="12.5" height="12.5" rx="3.5" fill="none" stroke="{K}" stroke-width="1.5"/>'
                f'<circle cx="8" cy="8" r="3.1" fill="none" stroke="{K}" stroke-width="1.5"/>'
                + ptr(8, 8, 0, 3.1, 1.5)
            )
        m = (
            f'<mask id="{uid}m"><rect width="16" height="16" fill="white"/>'
            f'<circle cx="8" cy="8" r="4.1" fill="black"/>' + ptr(8, 8, 0, 3.0, 1.6, "white") + "</mask>"
        )
        return m, f'<rect x="1" y="1" width="14" height="14" rx="3.75" fill="{K}" mask="url(#{uid}m)"/>'
    if concept == "2":
        # An open gauge arc rather than radial ticks: ticks read as "brightness".
        cx, cy = 8, 8.4
        gauge = arc(cx, cy, 6.9, 1.2)
        if variant == "a":
            return "", (
                f'<circle cx="{cx}" cy="{cy}" r="3.9" fill="none" stroke="{K}" stroke-width="1.5"/>'
                + ptr(cx, cy, 0, 3.9, 1.5)
                + gauge
            )
        m = (
            f'<mask id="{uid}m"><rect width="16" height="16" fill="white"/>'
            + ptr(cx, cy, 0, 6, 1.6, "black")
            + "</mask>"
        )
        return m, f'<circle cx="{cx}" cy="{cy}" r="4.6" fill="{K}" mask="url(#{uid}m)"/>' + gauge
    if concept == "3":
        sw = 1.3 if variant == "a" else 1.7
        dot = 1.05 if variant == "a" else 1.0
        return "", (
            f'<path d="{cmd_path(8, 8, 2.35, 2.05)}" fill="none" stroke="{K}" stroke-width="{sw}" stroke-linecap="round"/>'
            f'<circle cx="8" cy="8" r="{dot}" fill="{K}"/>'
        )
    if concept == "4":
        kcx, kcy = 8, 5
        if variant == "a":
            keys = "".join(
                f'<rect x="{f(x)}" y="11.1" width="3.9" height="3.6" rx="1" fill="none" stroke="{K}" stroke-width="1.2"/>'
                for x in (0.85, 6.05, 11.25)
            )
            return "", (
                f'<circle cx="{kcx}" cy="{kcy}" r="3.6" fill="none" stroke="{K}" stroke-width="1.4"/>'
                + ptr(kcx, kcy, 0, 3.6, 1.4)
                + keys
            )
        m = (
            f'<mask id="{uid}m"><rect width="16" height="16" fill="white"/>'
            + ptr(kcx, kcy, 0, 4.6, 1.5, "black")
            + "</mask>"
        )
        keys = "".join(
            f'<rect x="{f(x)}" y="10.8" width="4.2" height="4.2" rx="1.1" fill="{K}"/>' for x in (0.6, 5.9, 11.2)
        )
        return m, f'<circle cx="{kcx}" cy="{kcy}" r="4.1" fill="{K}" mask="url(#{uid}m)"/>' + keys
    raise ValueError(concept)


def tray_svg(concept, variant, badge=None):
    uid = f"t{concept}{variant}"
    d, body = tray_glyph(concept, variant, uid)
    if badge:
        # Cut a ring around the badge so it reads on both menu bar themes.
        d += (
            f'<mask id="{uid}b"><rect width="16" height="16" fill="white"/>'
            f'<circle cx="12.6" cy="12.6" r="4.3" fill="black"/></mask>'
        )
        body = f'<g mask="url(#{uid}b)">{body}</g>'
        color = K if badge == "p1" else "#FF9500"
        body += f'<circle cx="12.6" cy="12.6" r="2.7" fill="{color}"/>'
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><defs>{d}</defs>{body}</svg>\n'


# ---------------------------------------------------------------- tray volume (D2)

# The tray icon shows the volume (SPEC §6 *Icône*): the pointer turns by notches of
# 10 %, the arc is solid up to the volume, then a dot per notch left. 0 % has a dot
# on its own notch too. Without a volume (no player, not read yet), the fixed
# Tray-2b. On an error while the OSD is off, the app clears the knob (a circle of
# radius WARNING_CLEAR_R) and draws `warning.svg` there in orange: the arc still
# shows the volume (choices of the user, D2).
VOL_CX, VOL_CY = 8, 8.4
VOL_ARC_R, VOL_ARC_W = 6.9, 1.2
VOL_DOT_R = 0.62
WARNING_CLEAR_R = 6.0  # inside the arc: its inner edge is at 6.28
WARNING_TRI = ((8, 4.1), (3.95, 11.35), (12.05, 11.35))  # top, left, right
WARNING_BAR = (7.35, 6.0, 8.65, 9.1)  # x0, y0, x1, y1 of the « ! »
WARNING_DOT = (8, 10.15, 0.68)


def vol_angle(step):
    return SCALE_START - SCALE_SWEEP * step / 10


def tray_volume_svg(step):
    """The tray glyph for a volume of `step` × 10 % (None: unknown), on a 16 grid."""
    cx, cy = VOL_CX, VOL_CY
    pointer = POINTER_DEG if step is None else vol_angle(step)
    x1, y1 = polar(cx, cy, 6, pointer)
    d = (
        '<mask id="tvm"><rect width="16" height="16" fill="white"/>'
        f'<path d="M{f(cx)} {f(cy)}L{f(x1)} {f(y1)}" stroke="black" stroke-width="1.6" stroke-linecap="round"/></mask>'
    )
    body = f'<circle cx="{f(cx)}" cy="{f(cy)}" r="4.6" fill="{K}" mask="url(#tvm)"/>'
    solid = 10 if step is None else step
    if solid > 0:
        body += arc(cx, cy, VOL_ARC_R, VOL_ARC_W, SCALE_START, SCALE_SWEEP * solid / 10)
    for k in range(10 + 1):
        if k > solid or (solid == 0 and k == 0):
            x, y = polar(cx, cy, VOL_ARC_R, vol_angle(k))
            body += f'<circle cx="{f(x)}" cy="{f(y)}" r="{f(VOL_DOT_R)}" fill="{K}"/>'
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><defs>{d}</defs>{body}</svg>\n'


def tray_warning_svg():
    """The warning drawn in place of the knob: a rounded triangle with the « ! » cut out."""
    (tx, ty), (lx, ly), (rx, ry) = WARNING_TRI
    x0, y0, x1, y1 = WARNING_BAR
    dx, dy, dr = WARNING_DOT
    d = (
        '<mask id="twm"><rect width="16" height="16" fill="white"/>'
        f'<rect x="{f(x0)}" y="{f(y0)}" width="{f(x1 - x0)}" height="{f(y1 - y0)}" rx="{f((x1 - x0) / 2)}" fill="black"/>'
        f'<circle cx="{f(dx)}" cy="{f(dy)}" r="{f(dr)}" fill="black"/></mask>'
    )
    body = (
        f'<path d="M{f(tx)} {f(ty)}L{f(rx)} {f(ry)}L{f(lx)} {f(ly)}Z" fill="{K}" stroke="{K}" '
        'stroke-width="1.3" stroke-linejoin="round" mask="url(#twm)"/>'
    )
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><defs>{d}</defs>{body}</svg>\n'


def tray_volume_name(step):
    return "none" if step is None else f"v{step * 10:03d}"


# ---------------------------------------------------------------- main

def main():
    logo_dir = os.path.join(ROOT, "logo")
    tray_dir = os.path.join(ROOT, "tray")
    os.makedirs(logo_dir, exist_ok=True)
    os.makedirs(tray_dir, exist_ok=True)
    for num, slug, art in CONCEPTS:
        for theme in ("light", "dark"):
            p = PAL[theme]
            uid = f"l{num}{theme[0]}"
            body = defs(p, uid) + tile(p, uid) + f'<g transform="translate(512 512) scale(0.86) translate(-512 -512)">{art(p, uid)}</g>'
            write(os.path.join(logo_dir, f"logo-{num}-{slug}-macos-{theme}.svg"), svg(body))
        # Windows: no tile, the object itself is the silhouette (Fluent style).
        p = PAL["light"]
        uid = f"l{num}w"
        body = defs(p, uid) + f'<g transform="translate(512 512) scale(1.12) translate(-512 -512)">{art(p, uid)}</g>'
        if num == "3":  # the command sign needs a plate to read as an object
            plate = '<rect x="132" y="132" width="760" height="760" rx="150" fill="url(#l3wtile)"/>' \
                    '<rect x="132" y="132" width="760" height="760" rx="150" fill="none" stroke="#000" stroke-opacity="0.12" stroke-width="3"/>'
            body = defs(p, uid) + plate + f'<g transform="translate(512 512) scale(0.92) translate(-512 -512)">{art(p, uid)}</g>'
        write(os.path.join(logo_dir, f"logo-{num}-{slug}-windows.svg"), svg(body))
        for variant in ("a", "b"):
            write(os.path.join(tray_dir, f"tray-{num}{variant}.svg"), tray_svg(num, variant))
            for badge in ("p1", "p2"):
                write(os.path.join(tray_dir, f"tray-{num}{variant}-{badge}.svg"), tray_svg(num, variant, badge))
    volume_dir = os.path.join(tray_dir, "volume")
    os.makedirs(volume_dir, exist_ok=True)
    for step in [None, *range(11)]:
        write(os.path.join(volume_dir, f"{tray_volume_name(step)}.svg"), tray_volume_svg(step))
    write(os.path.join(volume_dir, "warning.svg"), tray_warning_svg())


def write(path, text):
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


if __name__ == "__main__":
    main()
