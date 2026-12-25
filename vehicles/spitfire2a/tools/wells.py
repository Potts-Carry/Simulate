"""Wheel wells, gun ports and ejection slots of the wing.

The well and slot outlines were read on m08 and m09 laid flat on the underside; both photographs and both
sides agree to about 10 mm. Depth and lining are ESTIMATES: the wells are taken up to just under the upper skin.
"""
import math

import inlay
from shape import LEAD, ORIGIN_S, TRAIL, Part, wing_point, world

WELL = (1.602, 2.870, 0.337)  # centre x and s, radius
NOTCH = ((1.32459, 2.67867), (1.26571, 2.84853))  # where the leg slot meets the round well: front, rear; read 6 mm inside, set on the rim
SLOT = ((0.685, 2.510), (0.875, 2.515), NOTCH[0], NOTCH[1], (0.775, 2.695), (0.685, 2.645))
THROAT = (1.30, 2.77)  # sees the whole outline
SLOTS = ((2.060, 2.600, 2.760), (2.665, 2.730, 2.880), (2.870, 2.600, 2.750), (3.750, 2.730, 2.870))  # ejection slots: x, s ahead, s behind
GUNS = (2.045, 2.650, 2.860, 3.760)  # x, middle of the red patches in m09, mean of both sides for the first
BULGES = ((3.970, 2.500, 2.720, 0.034, 0.024), (3.750, 2.900, 3.040, 0.024, 0.016))  # x, s ahead, s behind, half width, depth: m08 and m09


def skin(x, s, surface=-1):
    """Height of the wing skin."""
    return wing_point(x, min(1.0, max(0.0, (s - LEAD(x)) / (TRAIL(x) - LEAD(x)))), surface)[1]


def arc(first, last, n):
    """Points on the round well from one point to another, the short way round."""
    a, b = (math.atan2(p[1] - WELL[1], p[0] - WELL[0]) for p in (first, last))
    b = a + (b - a + math.pi) % (2 * math.pi) - math.pi
    return [(WELL[0] + WELL[2] * math.cos(a + (b - a) * i / n), WELL[1] + WELL[2] * math.sin(a + (b - a) * i / n)) for i in range(n + 1)]


def outline():
    """The opening, once round, in steps of about 20 mm."""
    a, b = (math.atan2(p[1] - WELL[1], p[0] - WELL[0]) % (2 * math.pi) for p in NOTCH)
    turn = (b - a) % (2 * math.pi)  # from the front notch outboard and back to the rear one
    rim = [(WELL[0] + WELL[2] * math.cos(a + turn * i / 80), WELL[1] + WELL[2] * math.sin(a + turn * i / 80)) for i in range(81)]
    run = [NOTCH[1], *SLOT[4:], *SLOT[:2], NOTCH[0]]
    for p, q in zip(run, run[1:]):
        n = max(1, round(math.dist(p, q) / 0.02))
        rim += [(p[0] + (q[0] - p[0]) * i / n, p[1] + (q[1] - p[1]) * i / n) for i in range(1, n + 1)]
    return rim  # first and last point are the same


def planes(corners, side):
    """Upright planes round a convex outline, each with its inward direction."""
    middle = [sum(p[k] for p in corners) / len(corners) for k in (0, 1)]
    out = []
    for p, q in zip(corners, corners[1:] + corners[:1]):
        n = (q[1] - p[1], p[0] - q[0])
        if n[0] * (middle[0] - p[0]) + n[1] * (middle[1] - p[1]) < 0:
            n = (-n[0], -n[1])
        size = math.hypot(*n)
        out.append((world(side * p[0], p[1], 0.0), (side * n[0] / size, -n[1] / size, 0.0)))
    return out


def cut(panel, side):
    """Takes the opening out of the lower skin. The skin is then open along the outline, where the well begins."""
    round_ = [(WELL[0] + WELL[2] * math.cos(math.pi * k / 40), WELL[1] + WELL[2] * math.sin(math.pi * k / 40)) for k in range(80)]
    shapes, faces, touched = [planes(round_, side), planes(list(SLOT), side)], [], set()
    for k, t in enumerate(panel.t):
        poly = [panel.v[i] for i in t]
        paint = panel.zone.get(k)
        near = paint == "SkinLower" and max(abs(p[0]) for p in poly) > 0.6 and min(abs(p[0]) for p in poly) < 2.0 and max(p[1] for p in poly) > -0.8 and min(p[1] for p in poly) < 0.1
        rest = [poly]
        for shape in shapes if near else ():
            kept = []
            for piece in rest:
                inside, off = piece, []
                for point, normal in shape:
                    inside, away = inlay._split(inside, point, normal)
                    if len(away) > 2 and inlay._area(away) > 1e-12:
                        off.append(away)
                    if len(inside) < 3 or inlay._area(inside) < 1e-12:
                        inside = None
                        break
                kept += off if inside else [piece]
            rest = kept
        if rest != [poly]:
            touched.update(p for piece in rest for p in piece)
        faces += [(piece, paint) for piece in rest]
    inlay._rebuild(panel, faces, touched)
    panel.open = True


def well(side):
    """Lining: upright walls and a roof under the upper skin."""
    part = Part(f"Wing/{'Right' if side > 0 else 'Left'}Well", "wing_hardware", "Well")
    rim = outline()
    levels = [[world(side * x, s, skin(x, s) + (skin(x, s, 1) - 0.012 - skin(x, s)) * k / 3) for x, s in rim] for k in range(4)]
    part.grid(levels)
    top = world(side * THROAT[0], THROAT[1], skin(*THROAT, 1) - 0.012)
    base = len(part.v)
    part.v += levels[-1] + [top]
    part.t += [(base + len(rim), base + i, base + i + 1) for i in range(len(rim) - 1)]
    middle = (side * THROAT[0], ORIGIN_S - THROAT[1], skin(*THROAT) + 0.02)
    for i, t in enumerate(part.t):  # every face looks into the well
        a, b, c = (part.v[k] for k in t)
        u, v = [q - p for p, q in zip(a, b)], [q - p for p, q in zip(a, c)]
        n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
        if sum(p * (m - q) for p, m, q in zip(n, middle, a)) < 0:
            part.t[i] = t[::-1]
    part.open = True
    return part


def slots(side):
    """Dark bands for the case and link ejection slots."""
    return [(world(side * x, a + 0.015, skin(x, a + 0.015)), world(side * x, b - 0.015, skin(x, b - 0.015)), (0.0, 0.0, -1.0), 0.030, "Dark") for x, a, b in SLOTS]


def ports(side):
    """Open gun ports in the leading edge, 38 mm wide (ESTIMATE), and the two small fairings under the outer gun."""
    import details

    word, out = "Right" if side > 0 else "Left", []
    port = Part(f"Wing/{word}GunPorts", "wing_hardware", "Dark")
    for x in GUNS:
        s, z = wing_point(x, 0.0, 0)
        first = len(port.t)
        details.lathe(port, world(side * x, s - 0.0015, z), world(side * x, s + 0.05, z), [(0.0, 0.0185), (0.05, 0.0185)], 20)
        details.orient_from(port, first)
    out.append(port)
    for n, (x, a, b, half, deep) in enumerate(BULGES):
        rings = []
        for i in range(11):
            f = i / 10
            g = max(0.03, math.sin(math.pi * f ** 0.8) ** 0.7) if 0 < f < 1 else 0.03
            s = a + (b - a) * f
            rings.append(details.oval(side * x, s, skin(x, s), 2 * half * g, 2 * deep * g, 2.0, 16))
        out.append(details.loft(f"Wing/{word}GunFairing{n + 1}", "wing_hardware", "SkinLower", rings))
    return out
