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
MITRE = 2.5  # longest joint, in half strokes


def arc(cx, cy, r, a0, a1, n=17):
    """Points on a circle between two angles in degrees, counted from +x toward +y."""
    a = np.radians(np.linspace(a0, a1, n))
    return list(zip(cx + r * np.cos(a), cy + r * np.sin(a)))


def ribbon(line, width):
    """Quads along a polyline with mitred joints; a joint sharper than the limit is bevelled."""
    p = np.asarray(line, float)
    d = np.diff(p, axis=0)
    n = np.stack([-d[:, 1], d[:, 0]], -1) / np.linalg.norm(d, axis=1, keepdims=True)
    m = np.vstack([n[:1], n[:-1] + n[1:], n[-1:]])
    m /= np.linalg.norm(m, axis=1, keepdims=True)
    reach = 1 / np.maximum((m * np.vstack([n[:1], n])).sum(1), 0.05)
    quads, w = [], width / 2
    for i in range(len(d)):
        ends = [m[k] * reach[k] if reach[k] < MITRE else n[i] for k in (i, i + 1)]
        quads.append([p[i] - w * ends[0], p[i + 1] - w * ends[1], p[i + 1] + w * ends[1], p[i] + w * ends[0]])
    for i in np.nonzero(reach > MITRE)[0]:  # bevel on both sides of a sharp joint
        quads += [[p[i], p[i] + h * w * n[i - 1], p[i] + h * w * n[i]] for h in (1, -1)]
    return quads


def clipped(poly, wide, high):
    """The part of a convex polygon inside the letter's cell."""
    for axis, limit, keep in ((0, 0.0, 1), (0, wide, -1), (1, 0.0, 1), (1, high, -1)):
        out = []
        for p, q in zip(poly, [*poly[1:], poly[0]]):
            a, b = keep * (p[axis] - limit), keep * (q[axis] - limit)
            if a >= 0:
                out.append(p)
            if a * b < 0:
                out.append(p + (q - p) * a / (a - b))
        poly = out
        if len(poly) < 3:
            return []
    return poly


def glyph(c, w, h, t):
    """Strokes of one character in its cell, metres: letters w wide and h high with strokes t wide.

    The skeletons follow the photograph as far as its 27 mm pixels show; the round bowls and the
    square ends on the cap and base lines are the plain sign-writer's form, which is ASSUMED.
    """
    k, r = t / 2, 0.24 * h
    if c == "K":
        slope = np.array([w - k, h]) - np.array([k, 0.36 * h])
        leg = np.array([k, 0.36 * h]) + slope * 0.30
        return [[(k, -h), (k, 2 * h)], [(k, 0.36 * h), (w - k, h), (w - k + slope[0], h + slope[1])], [tuple(leg), (w - k, 0), tuple(2 * np.array([w - k, 0]) - leg)]]
    if c == "-":
        return [[(-w, h / 2), (2 * w, h / 2)]]
    if c == "3":
        waist = 2 * r + k
        return [[(-w, h - k), (w - 1.3 * k, h - k), (0.46 * w, waist), *arc(w - k - r, r + k, r, 90, -150)]]
    if c == "2":
        bowl = arc(w / 2, h - k - (w / 2 - k), w / 2 - k, 170, -35)
        return [[*bowl, (k, k), (k - 0.4 * w, k - 0.55 * w)], [(-w, k), (2 * w, k)]]
    if c == "4":
        x, y = 0.74 * w, 0.28 * h
        top = np.array([x, h - 0.4 * k])
        foot = np.array([1.1 * k, y])
        return [[(x, -h), (x, 2 * h)], [tuple(top + (top - foot) * 0.4), tuple(foot), (2 * w, y)]]
    raise ValueError(f"no letterform for {c!r}")


def letter(part, skin, sign, place, polygons):
    """Lays flat polygons of a letter on a fin side, all lifted by the same amount."""
    for poly in polygons:
        uv = np.array([place(p) for p in poly])
        points = skin(uv[:, 0], uv[:, 1])
        n = np.cross(points[1] - points[0], points[2] - points[0])
        n = n * np.sign(n[0] * sign) / np.linalg.norm(n)
        part.add(points + n * 0.004, np.tile(n, (len(points), 1)), [(0, i, i + 1) for i in range(1, len(points) - 1)])


def disc_rings(radius, n=64):
    """Offsets of a disc's points in rings from its centre outward."""
    a = np.linspace(0, 2 * np.pi, n + 1)
    return [(q * radius * np.cos(a), q * radius * np.sin(a)) for q in np.linspace(0.001, 1, 9)]


def insignia(v):
    """Plain red discs on both fuselage sides and above and below both wings.

    INFERRED, not visible on K-324: see design/livery-k324.json. The wing disc stops at the
    hinge line, so the aileron carries none of it.
    """
    body, wing = Part("Markings/FuselageHinomaru", None, "MarkingRed"), Part("Markings/WingHinomaru", None, "MarkingRed")
    s0, z0, r = v["fuselage_disc_station"], v["fuselage_disc_z"], v["fuselage_disc_diameter"] / 2
    for hand in (1, -1):
        rows = [[g.body(s0 + ds, g.at_z(s0 + ds, z0 + dz, hand), 0.004) for ds, dz in zip(*ring)] for ring in disc_rings(r)]
        body.grid(rows, outward=at(0, s0, z0))
        lift = g.Lift(g.wing_place(hand), g.wing_tc, g.wing_chord, g.camber)
        for face in (1, -1):
            def point(ds, dy):
                q = v["wing_disc_span"] + dy
                u = (v["wing_disc_station"] + ds - g.wing_le(q)) / g.wing_chord(q)
                return lift.point(q, float(u), face) + Z * face * 0.004
            rows = [[point(ds, dy) for ds, dy in zip(*ring)] for ring in disc_rings(v["wing_disc_diameter"] / 2)]
            wing.grid(rows, outward=np.mean(rows[0], 0) - Z * face)
    return [body, wing]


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
    """White code, fin stripe and fuselage band, and red discs, placed by design/livery-k324.json."""
    v = {k: q["value"] for k, q in spec["placement"].items()}
    out = insignia(v)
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
            place = lambda p, start=start: (start + step * p[0], v["code_z"] - h / 2 + p[1])
            cells = [clipped(np.array(q), wide, h) for line in glyph(c, wide, h, v["code_stroke"]) for q in ribbon(line, v["code_stroke"])]
            letter(code, skin, hand, place, [q for q in cells if len(q) > 2])
            start += step * (wide + gap)
        for whole in (stripe, code):  # the pieces aft of the hinge turn with the rudder
            moving, fixed = cut(whole, rudder.origin, aft)
            for sub, piece, extra in (("", fixed, {}), ("Rudder", moving, {"role": "rudder", "origin": rudder.origin, "attrs": {"hinge": axis}})):
                if piece[2]:
                    out.append(Part(whole.path + sub, extra.pop("role", None), whole.material, **extra).add(*piece))
    return out
