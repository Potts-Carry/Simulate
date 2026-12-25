"""Masts, guns, pitot, basic crew stations and markings of the G4M1 Model 11."""
import numpy as np

import shape as g
from surface import Part, normal_of, sheet

X, Y, Z = np.eye(3)
at = lambda x, s, z: np.array([x, g.S0 - s, z], float)
FIT = g.OUT["fittings"]["px"]


def fittings():
    """Aerials, direction-finding loop, pitot head and defensive guns."""
    out = []
    masts = Part("Fittings/Masts", None, "Upper")
    for key, chord, shift, drop in (("mast_forward", 0.075, g.DIM["mast_forward_shift"], g.DIM["mast_forward_drop"]),
                                    ("mast_dorsal", 0.06, 0.0, g.DIM["mast_dorsal_drop"])):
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
    c = at(0, g.side(col), g.height(row) - g.DIM["loop_drop"])
    ring = [[c + (r + 0.014 * np.cos(b)) * (np.cos(a) * Y + np.sin(a) * Z) + 0.022 * np.sin(b) * X for b in np.linspace(0, 2 * np.pi, 9)] for a in np.linspace(0, 2 * np.pi, 41)]
    loop.grid(ring, outward=[c + r * (np.cos(a) * Y + np.sin(a) * Z) for a in np.linspace(0, 2 * np.pi, 41)])
    foot = float(g.TOP(g.side(col)))
    loop.tube(at(0, g.side(col), foot - 0.02), c - Z * r, 0.03, 12)
    out.append(loop)
    pitot = Part("Fittings/Pitot", None, "Metal")
    s = g.DIM["pitot_station"]
    base = at(0, s, float(g.BOTTOM(s)) + 0.02)
    pitot.tube(base, base - Z * 0.42, 0.018, 10), pitot.tube(base - Z * 0.42 - Y * 0.03, base - Z * 0.42 + Y * 0.34, 0.013, 10)
    out.append(pitot)
    guns = Part("Fittings/Guns", None, "Gunmetal")
    nose = at(0, g.NOSE + 0.10, float(g.MIDDLE(g.NOSE + 0.10)))
    guns.turned(nose - Y * 0.09, Y, [(0, 0), (0.0, 0.10), (0.06, 0.12), (0.12, 0.09), (0.15, 0.03), (0.15, 0)], 18)
    guns.tube(nose - Y * 0.5, nose + Y * 0.42, 0.016, 10)
    tail = at(0, g.TAIL - 0.12, float(g.MIDDLE(g.TAIL - 0.12)))
    guns.turned(tail + Y * 0.02, -Y, [(0, 0), (0, 0.11), (0.08, 0.10), (0.13, 0.045), (0.13, 0)], 18)
    guns.tube(tail + Y * 0.9, tail - Y * 0.28, 0.030, 12), guns.box(tail + Y * 0.85, (0.14, 0.55, 0.16))
    d = at(0, 7.95, float(g.TOP(7.95)) + 0.22)
    guns.tube(d + Y * 0.55 - Z * 0.05, d - Y * 0.55 + Z * 0.10, 0.016, 10)
    for h in (1, -1):
        w = at(h * 0.80, 10.95, g.W_MID)
        guns.tube(w + Y * 0.45 - X * h * 0.25, w - Y * 0.30 + X * h * 0.22, 0.016, 10)
    out.append(guns)
    return out


def interior():
    """Only what the glass shows: floor, seats, panel, wheels, bulkheads and a gun platform."""
    out = []
    liner, floor = Part("Cabin/Bulkheads", "cabin_interior", "Interior"), Part("Cabin/Floor", "cabin_interior", "Interior")
    for s, x0 in ((2.35, 0.0), (6.35, 0.36), (17.6, 0.0)):
        a = np.linspace(0, 360, 41)
        rim = g.body(np.full(41, s), a, -0.05)
        floor_z = -0.35
        rim[:, 2] = np.maximum(rim[:, 2], floor_z - 0.6)
        for d in (1, -1):
            liner.face(rim + d * 0.004 * Y, d * Y)
    for s0, s1, z in ((2.35, 6.35, -0.12), (0.75, 2.35, -0.42), (6.35, 11.9, -0.55), (17.6, 18.9, -0.42)):
        w = [float(g.side_x(np.array(s), np.array(z))) - 0.05 for s in (s0, s1)]
        for d in (0.0, -0.03):
            floor.face([at(-w[0], s0, z + d), at(w[0], s0, z + d), at(w[1], s1, z + d), at(-w[1], s1, z + d)], Z if d == 0 else -Z)
    out += [liner, floor]
    seats = Part("Cabin/Seats", "cabin_interior", "Seat")
    for x, s, z in ((-0.42, 3.75, -0.12), (0.42, 3.75, -0.12), (-0.45, 4.95, -0.12), (0.45, 5.45, -0.12), (0.0, 1.55, -0.42)):
        seats.box(at(x, s, z + 0.42), (0.42, 0.42, 0.06)), seats.box(at(x, s + 0.22, z + 0.78), (0.42, 0.05, 0.70))
        for dx in (-0.17, 0.17):
            seats.box(at(x + dx, s, z + 0.2), (0.03, 0.36, 0.40))
    out.append(seats)
    panel = Part("Cabin/InstrumentPanel", "cabin_interior", "PanelBlack")
    c = at(0, 3.12, 0.50)
    panel.box(c, (1.20, 0.04, 0.46)), panel.box(at(0, 3.24, 0.72), (0.96, 0.20, 0.03)), panel.box(at(0, 3.50, 0.18), (0.26, 0.55, 0.50))
    dials = Part("Cabin/Dials", "cabin_interior", "DialFace")
    for x in np.arange(-0.54, 0.55, 0.18):
        for z in (0.40, 0.60):
            dials.turned(at(x, 3.145, z), -Y, [(0, 0.062), (0.006, 0.062), (0.006, 0)], 16)
    out += [panel, dials]
    for x, side_name in ((-0.42, "Left"), (0.42, "Right")):
        yoke = Part(f"Cabin/{side_name}Yoke", "cockpit_control", "PanelBlack", origin=at(x, 3.34, -0.10),
                    joints=[("pitch", (0, 0, 0), (1.0, 0, 0), 0.20, 0.0)])
        yoke.tube(at(x, 3.34, -0.10), at(x, 3.40, 0.52), 0.024, 10)
        w = at(x, 3.41, 0.56)
        a = np.linspace(-2.2, 2.2, 15)
        pts = [w + 0.16 * (np.sin(t) * X - np.cos(t) * Z) for t in a]
        for p, q in zip(pts, pts[1:]):
            yoke.tube(p, q, 0.013, 8)
        yoke.tube(w - 0.16 * X, w + 0.16 * X, 0.014, 8)
        out.append(yoke)
    return out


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
