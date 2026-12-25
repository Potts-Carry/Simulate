"""Windscreen with its external armoured pane, bulged one-piece hood and fixed rear glazing.

Stations and heights are read from m11 and m16 laid on x = 0 and x = -0.3; the arch foot and rear corner are solved
points. Widths between them are ESTIMATES checked against m04, m07 and the NACA front view.
"""
import math

from shape import Part, TOP, WIDEST, curve, hull_x, lerp, spread, world

ARCH_TOP, ARCH_FOOT = (3.620, 0.700), (3.790, 0.352)  # s, z
HOOD_REAR, HOOD_TRAVEL = 4.250, 0.600  # travel: closed in m11, open in m16
PANE_FOOT, PANE_TOP = (0.150, 3.285, 0.468), (0.098, 3.585, 0.688)  # right corners of the armoured pane, inner face
PANE_THICK, SHEET = 0.038, 0.010
HOOD_CROWN = ((0.0, 0.703), (0.12, 0.728), (0.30, 0.748), (0.50, 0.755), (0.70, 0.744), (0.90, 0.716), (1.0, 0.703))


FAIRING = curve(((3.200, 0.435), (3.41, 0.400), (3.60, 0.345), (3.805, 0.300)))  # lower edge of the windscreen fairing, i02


def hull_z(s, x):
    """Height of the upper hull at a half width."""
    low, high = WIDEST(s), TOP(s)
    for _ in range(40):
        z = (low + high) / 2
        low, high = (z, high) if hull_x(s, z) > x else (low, z)
    return low


def bow(base, top, foot, power, a):
    """Right half of one canopy cross-section: a runs from 0 at the sill to 1 at the crown."""
    t = a * math.pi / 2
    return base * math.cos(t) ** (2 / power) if a < 1 else 0.0, foot + (top - foot) * math.sin(t) ** (2 / power)


def arch(a, grow=0.0):
    """Windscreen arch, leaning aft towards its feet."""
    x, z = bow(0.300 + grow, ARCH_TOP[1] + grow, ARCH_FOOT[1], 1.45, a)
    f = (ARCH_TOP[1] + grow - z) / (ARCH_TOP[1] + grow - ARCH_FOOT[1])
    return x, ARCH_TOP[0] + (ARCH_FOOT[0] - ARCH_TOP[0]) * f, z


def hood(t, a, grow=0.0):
    """Hood surface: t runs from the front frame to the rear frame."""
    ease = min(1.0, min(t, 1 - t) / 0.16)
    puff = math.sin(math.pi / 2 * ease)
    base, power = 0.306 - 0.012 * t + 0.010 * puff, 1.45 + 0.15 * t + 0.55 * puff
    top = lerp(HOOD_CROWN, t) + grow
    x, z = bow(base + grow, top, 0.366, power, a)
    f = (top - z) / (top - 0.366)
    front = ARCH_TOP[0] + 0.032 + (ARCH_FOOT[0] + 0.012 - ARCH_TOP[0] - 0.032) * f
    return x, front + (HOOD_REAR - front) * t, z


def rear(t, a, grow=0.0):
    """Fixed glazing between the hood and the spine, flush with the hull."""
    s = 4.238 + (4.640 - 4.238) * t
    foot = 0.445
    x, z = bow(hull_x(s, foot) + 0.002 + grow, TOP(s) + 0.012 + grow, foot, 1.62, a)
    return x, s, z


def side_pane(t, a, grow=0.0):
    """Curved quarter pane between the armoured pane and the arch."""
    ax, as_, az = arch(a * 0.97, 0.0)
    f = a
    ex, es, ez = (p + (q - p) * f for p, q in zip(PANE_FOOT, PANE_TOP))
    x, s, z = ex + (ax - ex) * t, es + (as_ - es) * t, ez + (az - ez) * t
    bulge = 0.020 * math.sin(math.pi * t) * (1 - 0.6 * a)
    return x + bulge + grow, s, z + 0.35 * bulge + 0.5 * grow


def sheet(part, rows_out, rows_in, flip=False):
    """A closed piece of framing between two offset patches with the same grid."""
    n = len(rows_out[0])
    rows = [o + i[::-1] + [o[0]] for o, i in zip(rows_out, rows_in)]
    base = len(part.v)
    part.v += [p for row in rows for p in row]
    w = 2 * n + 1
    faces = []
    for i in range(len(rows) - 1):
        for j in range(w - 1):
            a, c = base + i * w + j, base + (i + 1) * w + j
            faces += [(a, a + 1, c + 1), (a, c + 1, c)]
    for i, turn in ((0, True), (len(rows) - 1, False)):
        for j in range(n - 1):
            a, b, c, d = (base + i * w + k for k in (j, j + 1, 2 * n - 2 - j, 2 * n - 1 - j))
            pair = [(a, b, c), (a, c, d)]
            faces += [f[::-1] for f in pair] if turn else pair
    volume = 0.0
    for a, b, c in faces:
        p, q, r = part.v[a], part.v[b], part.v[c]
        volume += p[0] * (q[1] * r[2] - q[2] * r[1]) - p[1] * (q[0] * r[2] - q[2] * r[0]) + p[2] * (q[0] * r[1] - q[1] * r[0])
    part.t += faces if volume > 0 else [f[::-1] for f in faces]


def patch(surface, ts, vs, side, grow):
    """Rows of points of a canopy surface."""
    return [[world(side * p[0], p[1], p[2]) for p in (surface(t, a, grow) for a in vs)] for t in ts]


def glazed(name, surface, borders, joints=(), halves=(1, -1), full=None):
    """Frame strips round one pane per side; `borders` are the inner limits (t0, t1, a0, a1)."""
    frame = Part(f"Canopy/{name}Frame", "cabin_exterior", "Frame")
    frame.joints = list(joints)
    t0, t1, a0, a1 = borders
    out = [frame]
    ts, vs = spread(0, 1, 0.05), spread(0, 1, 0.05)
    clip = lambda run, lo, hi: [lo] + [q for q in run if lo + 1e-6 < q < hi - 1e-6] + [hi]
    for side in halves:
        for tr, vr in ((clip(ts, 0, t0), vs), (clip(ts, t1, 1), vs), (clip(ts, t0, t1), clip(vs, 0, a0)), (clip(ts, t0, t1), clip(vs, a1, 1))):
            if tr[-1] - tr[0] > 1e-6 and vr[-1] - vr[0] > 1e-6:
                sheet(frame, patch(surface, tr, vr, side, 0.004), patch(surface, tr, vr, side, 0.004 - SHEET))
        pane = Part(f"Canopy/{name}{'Right' if side > 0 else 'Left'}Pane", "cabin_glass", "Glass")
        pane.joints = list(joints)
        pane.grid(patch(surface, clip(ts, t0, t1), clip(vs, a0, a1), side, 0.0), side > 0)
        out.append(pane)
    return out


def box(part, corners):
    """A closed hexahedron from two matching quads."""
    sheet(part, [corners[0][:2], corners[0][3:1:-1]], [corners[1][:2], corners[1][3:1:-1]])


def windscreen():
    """Arch, armoured pane in its frame, quarter panes and the skirt on the hull."""
    frame = Part("Canopy/ScreenFrame", "cabin_exterior", "Frame")
    vs = spread(0, 1, 0.05)
    for side in (1, -1):
        strip = lambda g: [[world(side * p[0], p[1] + d, p[2]) for p in (arch(a, g) for a in vs)] for d in (-0.012, 0.022)]
        sheet(frame, strip(0.005), strip(-0.012))
    # armoured pane: a flat slab with a metal rim, standing on the screen
    dx, ds, dz = (q - p for p, q in zip(PANE_FOOT, PANE_TOP))
    size = math.hypot(ds, dz)
    nose = (-dz / size, ds / size)  # outward in s, z
    at = lambda k, f, d: world(k * (PANE_FOOT[0] + dx * f), PANE_FOOT[1] + ds * f + nose[0] * d, PANE_FOOT[2] + dz * f + nose[1] * d)
    for a, b, f, g in ((-1, 1, -0.04, 0.05), (-1, 1, 0.94, 1.02), (-1, -1 + 0.16, 0.05, 0.94), (1 - 0.16, 1, 0.05, 0.94)):
        quad = lambda d: [at(a, f, d), at(b, f, d), at(b, g, d), at(a, g, d)]
        box(frame, (quad(PANE_THICK), quad(0.0)))
    pane = Part("Canopy/ArmouredPane", "cabin_glass", "Glass")
    pane.grid([[at(k * 0.84, f, PANE_THICK - 0.003) for k in (-1, 0, 1)] for f in (0.05, 0.94)], True)
    roof = lambda g: [[world(k * PANE_TOP[0], PANE_TOP[1], PANE_TOP[2] + g) for k in (-1, -0.5, 0, 0.5, 1)],
                      [world(k * PANE_TOP[0], arch(a)[1], arch(a)[2] + g) for k, a in ((-1, 0.72), (-0.5, 0.86), (0, 1), (0.5, 0.86), (1, 0.72))]]
    sheet(frame, roof(0.004), roof(-0.006))
    # sheet fairing from the pane and the quarter glass down to a curved edge on the hull (i02, w08)
    corner = (PANE_FOOT[1] + ds * -0.03 + nose[0] * PANE_THICK, PANE_FOOT[2] + dz * -0.03 + nose[1] * PANE_THICK)
    upper = [(PANE_FOOT[0] * f, *corner) for f in (0.0, 0.35, 0.7, 1.0)] + [side_pane(t, 0.0) for t in spread(0.06, 1.0, 0.094)]
    lower = [(PANE_FOOT[0] * f, s_, hull_z(s_, PANE_FOOT[0] * f)) for f, s_ in ((0.0, 3.125), (0.35, 3.135), (0.7, 3.160), (1.0, 3.200))]
    for t in spread(0.06, 1.0, 0.094):
        s_ = 3.200 + (3.805 - 3.200) * t
        z = FAIRING(s_)
        lower.append((hull_x(s_, z), s_, z))
    for side in (1, -1):
        def row(f, d):
            out = []
            for p, q in zip(upper, lower):
                x, s_, z = (a + (b - a) * f for a, b in zip(p, q))
                lift = 0.002 + 0.006 * (1 - f)
                if x > 0.12:
                    x = max(x, hull_x(s_, z)) + lift - d
                else:
                    z = max(z, TOP(s_) - 0.02) + lift - d
                out.append(world(side * max(x, 0.0), s_, z))
            return out
        sheet(frame, [row(f, 0.0) for f in spread(0, 1, 0.125)], [row(f, 0.012) for f in spread(0, 1, 0.125)])
    return [frame, pane] + glazed("Quarter", side_pane, (0.06, 0.93, 0.05, 0.95))


def mirror():
    """Rear-view mirror on the arch, seen on w02; w01 and w12 show the arch fitting too."""
    part = Part("Canopy/Mirror", "cabin_exterior", "Frame")
    quad = lambda s, h: [world(x, s, z) for x, z in ((-0.055, 0.765 - h), (0.055, 0.765 - h), (0.055, 0.803), (-0.055, 0.803))]
    box(part, (quad(3.640, 0.0), quad(3.652, 0.0)))
    post = lambda s: [world(x, s, z) for x, z in ((-0.007, 0.70), (0.007, 0.70), (0.007, 0.77), (-0.007, 0.77))]
    box(part, (post(3.628), post(3.641)))
    return part


def build():
    """Every canopy part."""
    slide = [("canopy_hatch", (0, 0, 0), (0, -1, 0), HOOD_TRAVEL, 0.0, True)]
    return windscreen() + glazed("Hood", hood, (0.06, 0.945, 0.10, 1.0), slide) + glazed("Rear", rear, (0.03, 0.95, 0.03, 0.98)) + [mirror()]
