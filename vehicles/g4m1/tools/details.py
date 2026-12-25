"""Masts, loop aerial, pitot head, bomb-bay lines and markings of the G4M1 Model 11."""
import numpy as np

import shape as g
from surface import Part, normal_of, sheet

X, Y, Z = np.eye(3)
at = lambda x, s, z: np.array([x, g.S0 - s, z], float)
FIT = g.OUT["fittings"]["px"]


def fittings():
    """Aerials, direction-finding loop, pitot head and bomb-bay lines."""
    out = []
    masts = Part("Fittings/Masts", None, "Upper")
    for key, chord, shift, drop in (("mast_forward", 0.075, g.DIM["mast_forward_shift"], g.DIM["mast_forward_drop"]),
                                    ("mast_dorsal", 0.06, g.DIM["mast_dorsal_shift"], g.DIM["mast_dorsal_drop"])):
        m = FIT[key]
        s, z1 = g.side(m["side_col"]) + shift, g.height(m["side_rows"][0]) - drop
        x = g.DIM["mast_x"]
        z0 = float(g.top_z(s, x)) - 0.05
        rows = []
        for t in np.linspace(0, 1, 6):
            c = chord * (1 - 0.35 * t)
            a = np.linspace(0, 2 * np.pi, 13)
            rows.append(np.stack([x + 0.30 * c * np.sin(a), g.S0 - s + 0.5 * c * np.cos(a), np.full(13, z0 + (z1 - z0) * t)], -1))
        masts.grid(rows, outward=[r.mean(0) for r in rows])
        masts.face(rows[-1], Z)
    out.append(masts)
    loop = Part("Fittings/LoopAerial", None, "Metal")
    (col, row), r = FIT["loop"]["side_centre"], FIT["loop"]["radius"] * g.KS
    s = g.side(col) + g.DIM["loop_shift"]
    c = at(0, s, g.height(row) - g.DIM["loop_drop"])
    ring = [[c + (r + 0.014 * np.cos(b)) * (np.cos(a) * Y + np.sin(a) * Z) + 0.022 * np.sin(b) * X for b in np.linspace(0, 2 * np.pi, 9)] for a in np.linspace(0, 2 * np.pi, 41)]
    loop.grid(ring, outward=[c + r * (np.cos(a) * Y + np.sin(a) * Z) for a in np.linspace(0, 2 * np.pi, 41)])
    foot = float(g.TOP(s))
    loop.tube(at(0, s, foot - 0.02), c - Z * r, 0.03, 12)
    out.append(loop)
    pitot = Part("Fittings/Pitot", None, "Metal")
    s = g.DIM["pitot_station"]
    base = at(0, s, float(g.BOTTOM(s)) + 0.02)
    pitot.tube(base, base - Z * 0.42, 0.018, 10), pitot.tube(base - Z * 0.42 - Y * 0.03, base - Z * 0.42 + Y * 0.34, 0.013, 10)
    out.append(pitot)
    out.append(belly_lines())
    return out


def line_strip(part, points, normals, width):
    """A flat strip along a path on the skin, lifted clear of it."""
    p, n = np.asarray(points, float), np.asarray(normals, float)
    d = np.gradient(p, axis=0)
    e = np.cross(n, d)
    e /= np.linalg.norm(e, axis=1, keepdims=True)
    part.grid([p + n * 0.0025 - e * width / 2, p + n * 0.0025 + e * width / 2], outward=p.mean(0) - n.mean(0) * 5)


def belly_lines():
    """Outline and centre line of the closed bomb bay, from aircraft that flew without the doors."""
    part, d = Part("Fuselage/BombBayLines", None, "PanelLine"), g.DIM
    f, r, w, wide = d["bomb_bay_front"], d["bomb_bay_rear"], d["bomb_bay_half_width"], d["panel_line_width"]

    def along(s, x):
        m, half = g.MIDDLE(s), g.HALF(s)
        z = m - (m - g.BOTTOM(s)) * (1 - np.abs(x / half) ** g.NL) ** (1 / g.NL)
        a = np.array([g.at_z(float(q), float(h), 1) for q, h in zip(s, z)])
        a = np.where(x < 0, 360 - a, a)
        n = normal_of(g.body, s, a)
        return g.body(s, a), n * np.sign((n * [0, 0, -1]).sum(1))[:, None]

    for x in (-w, 0.0, w):
        s = np.linspace(f, r, 60)
        line_strip(part, *along(s, np.full(60, x) + 1e-6), wide)
    for s in (f, r):
        x = np.linspace(-w, w, 25)
        line_strip(part, *along(np.full(25, s), x), wide)
    return part


# ---------------------------------------------------------------- markings
def quad_strip(part, f, sign, line, width, lift=0.004, n=14):
    """A stroke between two points of a surface's (u, v) metres plane; f maps metres to 3D."""
    a, b = np.array(line, float)
    d = (b - a) / np.linalg.norm(b - a)
    side = np.array([-d[1], d[0]]) * width / 2
    t = np.linspace(0, 1, n)[:, None]
    mid = a + (b - a) * t
    e = np.array([f(*(mid + side * k).T) for k in (-1, 0, 1)]).transpose(1, 0, 2)
    normal = np.cross(e[-1, 1] - e[0, 1], e[0, 2] - e[0, 0])
    normal = normal / np.linalg.norm(normal) * sign
    if normal[0] * sign < 0:
        normal = -normal
    part.grid(e + normal * lift, outward=e.mean((0, 1)) - normal)


GLYPHS = {  # strokes in a unit cell, x 0..1 along the reading direction, y 0..1 up; shapes follow the photograph
    "K": [((0.08, 0), (0.08, 1)), ((0.08, 0.42), (0.86, 1)), ((0.34, 0.60), (0.92, 0))],
    "-": [((0.05, 0.5), (0.95, 0.5))],
    "3": [((0.04, 0.95), (0.92, 0.95)), ((0.92, 0.95), (0.46, 0.60)), ((0.46, 0.60), (0.88, 0.42)), ((0.88, 0.42), (0.88, 0.14)), ((0.88, 0.14), (0.60, 0.04)), ((0.60, 0.04), (0.24, 0.05)), ((0.24, 0.05), (0.04, 0.20))],
    "2": [((0.05, 0.78), (0.25, 0.96)), ((0.25, 0.96), (0.70, 0.96)), ((0.70, 0.96), (0.90, 0.78)), ((0.90, 0.78), (0.80, 0.52)), ((0.80, 0.52), (0.08, 0.06)), ((0.05, 0.05), (0.95, 0.05))],
    "4": [((0.74, 0), (0.74, 1)), ((0.70, 0.98), (0.06, 0.30)), ((0.04, 0.28), (1.0, 0.28))]}


def cut(part, point, normal):
    """Splits a part's triangles by a plane; returns the two sides as (points, normals, triangles)."""
    p, n, t = part.merged()
    sides = []
    for sign in (1, -1):
        pts, nrm, tri = [], [], []
        for f in t:
            d = [sign * float((p[i] - point) @ normal) for i in f]
            poly = []
            for k in range(3):
                i, j, a, b = f[k], f[(k + 1) % 3], d[k], d[(k + 1) % 3]
                if a >= 0:
                    poly.append((p[i], n[i]))
                if a * b < 0:
                    poly.append((p[i] + (p[j] - p[i]) * a / (a - b), n[i] + (n[j] - n[i]) * a / (a - b)))
            base = len(pts)
            pts += [q[0] for q in poly]
            nrm += [q[1] for q in poly]
            tri += [(base, base + k, base + k + 1) for k in range(1, len(poly) - 1)]
        sides.append((pts, nrm, tri))
    return sides


def markings(spec):
    """White code, fin stripe and fuselage band; both sides, placed by design/livery-k324.json."""
    out = []
    v = {k: q["value"] for k, q in spec["placement"].items()}
    band = Part("Markings/FuselageBand", None, "MarkingWhite")
    f = lambda s, a: g.body(s, a, 0.004)
    s0, s1 = v["band_station"] - v["band_width"] / 2, v["band_station"] + v["band_width"] / 2
    sheet(f, [s0, (s0 + s1) / 2, s1], np.linspace(0, 360, 73), band, sign=g._outward(f, s0, 90, at(0, s0, 0)))
    out.append(band)
    rudder = next(p for p in g.fin() if p.role == "rudder")
    axis = rudder.attrs["hinge"]
    aft = np.cross(axis, [1.0, 0, 0])
    aft = aft * -np.sign(aft[1])
    f_le, f_te = g.fin_edges()
    for hand, name in ((1, "Right"), (-1, "Left")):
        def skin(s, z):
            u = (np.asarray(s) - f_le(z)) / (f_te(z) - f_le(z))
            return g.xyz(hand * g.DIM["fin_thickness"] * g.thickness(u) * (f_te(z) - f_le(z)), s, z)
        stripe = Part(f"Markings/FinStripe{name}", None, "MarkingWhite")
        z0, z1 = v["stripe_z"] - v["stripe_height"] / 2, v["stripe_z"] + v["stripe_height"] / 2
        rows = []
        for z in (z0, (z0 + z1) / 2, z1):
            zz = np.full(24, z)
            u = np.linspace(0.004, 0.992, 24) ** 1.6
            rows.append(skin(f_le(zz) + u * (f_te(zz) - f_le(zz)), zz) + np.array([hand * 0.004, 0, 0]))
        stripe.grid(rows, outward=at(0, 18, 3))
        code = Part(f"Markings/Code{name}", None, "MarkingWhite")
        h, w, gap, dash = v["code_height"], v["code_char_width"], v["code_gap"], v["code_dash_width"]
        widths = [dash if c == "-" else w for c in spec["code"]]
        total = sum(widths) + gap * (len(widths) - 1)
        # The left side reads aft from the leading edge, the right side forward from the trailing edge.
        start = v["code_front_station"] if hand < 0 else v["code_front_station"] + total
        step = 1 if hand < 0 else -1
        for c, wide in zip(spec["code"], widths):
            for a, b in GLYPHS[c]:
                line = [(start + step * p * wide, v["code_z"] + (q - 0.5) * h) for p, q in (a, b)]
                quad_strip(code, skin, hand, line, v["code_stroke"], n=4)
            start += step * (wide + gap)
        for whole in (stripe, code):  # the pieces aft of the hinge turn with the rudder
            moving, fixed = cut(whole, rudder.origin, aft)
            for sub, piece, extra in (("", fixed, {}), ("Rudder", moving, {"role": "rudder", "origin": rudder.origin, "attrs": {"hinge": axis}})):
                if piece[2]:
                    out.append(Part(whole.path + sub, extra.pop("role", None), whole.material, **extra).add(*piece))
    return out
