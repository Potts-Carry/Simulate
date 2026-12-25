"""Main shapes of the Spitfire Mk IIa: hull, wing, tail. Metres: x right, y forward, z up.

`s` is metres aft of the spinner tip of P7350 (y = ORIGIN_S - s); z = 0 on the thrust line. Outlines and their
sources are in design/outlines.json. ESTIMATE marks values that no source states.
"""
import json
import math
import pathlib

DESIGN = pathlib.Path(__file__).resolve().parent.parent / "design"
OUTLINES = json.loads((DESIGN / "outlines.json").read_text(encoding="utf-8"))
ORIGIN_S = 2.5  # inside the wing, ahead of the likely centre of gravity
SPAN, TAIL_SPAN = 11.252, 3.2004  # 36 ft 11 in and 10 ft 6 in, NACA WR L-334 Fig. 4
WING_START = 0.26  # inside the belly seam; the footwell lies between the panels
FLAP, AILERON = (0.332, 2.788), (2.806, 4.86)  # solved flap and aileron corners
FLAP_HINGE = ((0.329, 4.107), (2.778, 3.823))  # x and s, solved
AILERON_HINGE = ((2.813, 3.580), (4.860, 3.270))
THICKNESS = ((0.0, 0.13), (0.6, 0.13), (5.626, 0.08))  # NACA 2213 root, 2208 tip
INCIDENCE = ((0.0, 2.0), (0.6, 2.0), (5.626, -0.5))  # degrees, root and tip as sourced
WING_Z = ((0.0, -0.648), (0.5, -0.648), (0.75, -0.630), (5.626, -0.1277))  # leading edge height read from m16
HINGE_TAIL, TAIL_Z = 8.48, 0.39
HINGE_RUDDER, HORN_Z = 8.590, 1.340


def table(name, column=1):
    """One outline table as pairs."""
    return [(r[0], r[column]) for r in OUTLINES[name]["rows"]]


def curve(rows):
    """Monotone cubic through a table, held at the ends."""
    xs, ys = [r[0] for r in rows], [r[1] for r in rows]
    gaps = [b - a for a, b in zip(xs, xs[1:])]
    slopes = [(q - p) / h for p, q, h in zip(ys, ys[1:], gaps)]
    tangents = [slopes[0]]
    for i in range(1, len(slopes)):
        a, b = slopes[i - 1], slopes[i]
        w = 2 * gaps[i] + gaps[i - 1], gaps[i] + 2 * gaps[i - 1]
        tangents.append(0.0 if a * b <= 0 else sum(w) / (w[0] / a + w[1] / b))
    tangents.append(slopes[-1])

    def at(x):
        if x <= xs[0]:
            return ys[0]
        if x >= xs[-1]:
            return ys[-1]
        i = next(k for k in range(len(gaps)) if x <= xs[k + 1])
        t, h = (x - xs[i]) / gaps[i], gaps[i]
        return ((1 + 2 * t) * (1 - t) ** 2 * ys[i] + t * (1 - t) ** 2 * h * tangents[i]
                + t * t * (3 - 2 * t) * ys[i + 1] + t * t * (t - 1) * h * tangents[i + 1])

    return at


def lerp(rows, x):
    """Piecewise linear lookup, held at the ends."""
    if x <= rows[0][0]:
        return rows[0][1]
    for (a, p), (b, q) in zip(rows, rows[1:]):
        if x <= b:
            return p + (q - p) * (x - a) / (b - a)
    return rows[-1][1]


TOP, BOTTOM, HALF, WIDEST, POWER = (curve(table(n)) for n in ("hull_top", "hull_bottom", "hull_half_width", "hull_widest_z", "hull_upper_exponent"))
LEAD, TRAIL = curve(table("wing")), curve(table("wing", 2))
TAIL_LEAD, TAIL_TRAIL = curve(table("tailplane")), curve(table("tailplane", 2))
FIN_LEAD, RUDDER_TRAIL = curve(table("fin_lead")), curve(table("rudder_trail"))


class Part:
    """A named mesh with its simulator role and material."""

    def __init__(self, name, role, material):
        self.name, self.role, self.mat, self.joints, self.v, self.t = name, role, material, [], [], []
        self.zone = {}  # triangle index to a material other than the part's own

    def grid(self, rows, flip=False, zone=None):
        """Skin between successive rows of points; `zone(row, column)` may name another material."""
        base, width = len(self.v), len(rows[0])
        self.v += [q for row in rows for q in row]
        for i in range(len(rows) - 1):
            for j in range(width - 1):
                a, c = base + i * width + j, base + (i + 1) * width + j
                paint = zone(i, j) if zone else None
                for tri in ((a, a + 1, c + 1), (a, c + 1, c)):
                    if paint:
                        self.zone[len(self.t)] = paint
                    self.t.append(tri if flip else tri[::-1])

    def cap(self, ring, flip):
        """Close a ring with a fan from its middle."""
        base, points = len(self.v), ring[:-1]
        self.v += points + [tuple(sum(p[k] for p in points) / len(points) for k in range(3))]
        for j in range(len(points)):
            tri = (base + len(points), base + j, base + (j + 1) % len(points))
            self.t.append(tri if flip else tri[::-1])

    def solid(self, rows, flip=False, zone=None):
        """Skin plus both end caps."""
        self.grid(rows, flip, zone)
        self.cap(rows[0], not flip)
        self.cap(rows[-1], flip)


def world(x, s, z):
    """A point of the airframe frame."""
    return (x, ORIGIN_S - s, z)


BELLY = 2.4  # exponent of the lower half, fitted to the NACA front view and to the side seen in m08 and m09
BELLY_SEAM = 0.30  # half width of the seam under the wing
UNDER = 10  # columns between the seam and the keel, each side
UPPER, LOWER = 14, 40  # ring columns above and below the cockpit sill, each side
DECK = (3.40, 4.62)  # opening under the canopy
SILL = ((3.40, 0.452), (3.60, 0.400), (3.79, 0.372), (4.256, 0.372), (4.262, 0.445), (4.62, 0.445))  # m11 and m16


def hull_x(s, z):
    """Half width of the hull at a height."""
    top, low, half, mid = TOP(s), BOTTOM(s), HALF(s), WIDEST(s)
    n, t = (POWER(s), (z - mid) / (top - mid)) if z > mid else (BELLY, (mid - z) / (mid - low))
    return half * max(0.0, 1 - min(t, 1.0) ** n) ** (1 / n)


def hull_side(s, shrink=0.0):
    """Points of the right half, top to bottom, with a column that follows the sill."""
    top, low, half, mid = TOP(s) - shrink, BOTTOM(s) + shrink, HALF(s) - shrink, WIDEST(s)
    n = POWER(s)
    plain = math.radians(38)
    sill = lambda q: math.acos(min(0.999, max(0.0, (lerp(SILL, q) - WIDEST(q)) / (TOP(q) - WIDEST(q)))) ** (POWER(q) / 2))
    near = min(max(s, DECK[0]), DECK[1])
    blend = min(1.0, abs(s - near) / 0.8)
    split = sill(near) * (1 - blend) + plain * blend
    angles = [split * i / UPPER for i in range(UPPER)] + [split + (math.pi - split) * i / LOWER for i in range(LOWER + 1)]
    out = []
    for a in angles:
        c = math.cos(a)
        p, tall = (n, top - mid) if c >= 0 else (BELLY, mid - low)
        out.append((half * abs(math.sin(a)) ** (2 / p) if 0 < a < math.pi else 0.0, mid + math.copysign(tall * abs(c) ** (2 / p), c)))
    ease = min(1.0, max(0.0, (s - 1.85) / 0.3), max(0.0, (5.3 - s) / 1.0))
    if ease > 0:  # the belly meets the underside of the wing along a straight seam at BELLY_SEAM, as in m08 and m09
        ease *= ease * (3 - 2 * ease)
        flat = wing_point(BELLY_SEAM, min(1.0, max(0.0, (s - LEAD(0.3)) / (TRAIL(0.3) - LEAD(0.3)))), -1)[1]
        seam, first = len(out) - 1 - UNDER, len(out) - 1 - 2 * UNDER
        dx, dz = BELLY_SEAM - out[seam][0], flat - out[seam][1]
        for k in range(first, len(out)):
            x, z = out[k]
            if k < seam:  # inside the wing: drawn along with the seam
                w = ((k - first) / UNDER) ** 2
                wide, high = x + w * dx, z + w * dz + (0.02 if k == seam - 1 else 0.0)
            else:
                wide = BELLY_SEAM * (len(out) - 1 - k) / UNDER
                high = low + (flat - low) * (wide / BELLY_SEAM) ** 3
            out[k] = (x + ease * (wide - x), z + ease * (high - z))
    return out


def hull_ring(s, shrink=0.0):
    """Closed section."""
    side = hull_side(s, shrink)
    ring = [world(x, s, z) for x, z in side] + [world(-x, s, z) for x, z in side[-2::-1]]
    return ring


def spread(a, b, step):
    """Even stations from a to b no further apart than step."""
    n = max(1, math.ceil((b - a) / step - 1e-9))
    return [a + (b - a) * i / n for i in range(n + 1)]


def fuselage():
    """Hull from the spinner to the rudder post, open under the canopy, and the lining that closes the opening from inside."""
    import cockpit

    hull = Part("Fuselage/Hull", "cabin_exterior", "Skin")
    rows = [hull_ring(0.668, shrink=0.03), hull_ring(0.655, shrink=0.012)] + [hull_ring(s) for s in (0.655, 0.67, 0.69, 0.71, 0.74, 0.77)] + [hull_ring(s) for s in spread(0.8, DECK[0], 0.07)]
    first = len(rows)
    stations = spread(DECK[0], 3.60 - 1e-5, 0.05) + spread(3.60 + 1e-5, 4.256, 0.06) + spread(4.262, DECK[1], 0.06)
    rows += [hull_ring(s) for s in stations]
    last = len(rows)
    rows += [hull_ring(s) for s in spread(DECK[1], 8.585, 0.08)]
    width = len(rows[0]) - 1
    inside = lambda j: j < UPPER or j >= width - UPPER

    def zone(i, j):
        if i < 1:
            return "Dark"
        if first - 1 <= i < last and inside(j):
            return "Cockpit"
        return None

    hull.solid(rows, True, zone)
    kept = [(t, hull.zone.get(k)) for k, t in enumerate(hull.t) if hull.zone.get(k) != "Cockpit"]
    hull.t, hull.zone, hull.open = [t for t, _ in kept], {k: paint for k, (_, paint) in enumerate(kept) if paint}, True
    return [orient(hull), cockpit.lining(stations)]


def camber(u):
    """Mean line of the NACA 22xx series."""
    return 0.02 * (u / 0.2) * (2 - u / 0.2) if u < 0.2 else 0.02 / 0.64 * (0.6 + 0.4 * u - u * u)


def half_thick(u):
    """Half thickness of a four-digit section of unit thickness."""
    return 5 * (0.2969 * math.sqrt(u) - 0.126 * u - 0.3516 * u * u + 0.2843 * u**3 - 0.1015 * u**4)


WING_Z_AT, REFLEX = curve(WING_Z), 0.042  # the trailing edge rises into the fillet at the root: fitted to FT_I and FH_I


def wing_point(x, u, surface):
    """Height and station on the wing at a chord fraction; `surface` runs from -1 below to 1 above."""
    lead, chord, thick = LEAD(x), max(TRAIL(x) - LEAD(x), 0.004), lerp(THICKNESS, x)
    lift = REFLEX * min(1.0, max(0.0, (u - 0.72) / 0.2)) * min(1.0, max(0.0, (1.2 - x) / 0.8))
    z = WING_Z_AT(x) + chord * (camber(u) + surface * thick * half_thick(u) - math.tan(math.radians(lerp(INCIDENCE, x))) * u) + lift
    return lead + chord * u, z


def hinge_u(line, x):
    """Chord fraction of a straight hinge line."""
    (a, p), (b, q) = line
    return (p + (q - p) * (x - a) / (b - a) - LEAD(x)) / (TRAIL(x) - LEAD(x))


def steps(low, high, n, ease=True):
    """Chord fractions, closer together at both ends."""
    return [low + (high - low) * ((1 - math.cos(math.pi * i / n)) / 2 if ease else i / n) for i in range(n + 1)]


def moving_edge(x):
    """Chord fraction where the moving surfaces begin, carried on past their ends."""
    if x < (FLAP[1] + AILERON[0]) / 2:
        return hinge_u(FLAP_HINGE, max(x, FLAP[0]))
    return hinge_u(AILERON_HINGE, min(x, AILERON[1]))


def wing_ring(x, side, kind="whole"):
    """Closed section of the fixed wing or of one moving surface. Fixed sections share their columns, so walls stay clean."""
    put = lambda u, surface: (lambda q: world(side * x, *q))(wing_point(x, u, surface))
    n, tail, cut = 36, 8, moving_edge(x)
    if kind == "flap":
        run = steps(cut + 0.002, 1.0, 10, False)
        ring = [put(u, -0.1) for u in reversed(run)] + [put(u, -1) for u in run]
    elif kind == "aileron":
        cut += 0.004
        nose = [(cut + 0.012 * math.cos(math.radians(a)), math.sin(math.radians(a))) for a in (120, 150, 180, 210, 240)]
        run = steps(cut + 0.012, 1.0, 10, False)
        ring = [put(u, 1) for u in reversed(run)] + [put(max(u, cut), t) for u, t in nose] + [put(u, -1) for u in run]
    else:
        main, back = steps(0.0, cut, n), steps(cut, 1.0, tail, False)
        above = [put(cut, k / tail) for k in range(tail)] if kind == "cut" else [put(u, 1) for u in back[:0:-1]]
        ring = above + [put(u, 1) for u in reversed(main)] + [put(u, -1) for u in main[1:]]
        if kind == "cut":
            ring += [put(cut, -1 + k / tail) for k in range(tail + 1)]
        else:
            ring += [put(u, -0.05 if kind == "notch" else -1) for u in back]
    return ring + [ring[0]]


def wing(side):
    """Fixed panel, aileron and split flap of one side."""
    word, flip = ("Right" if side > 0 else "Left"), side > 0
    panel = Part(f"Wing/{word}Panel", "wing_structure", "Skin")
    xs = sorted(set(spread(WING_START, 4.5, 0.09)) | {5.626 * math.sin(math.pi / 2 * i / 60) for i in range(35, 60)} | {5.6235, *FLAP, *AILERON})
    rows = []
    for x in xs:
        for near in (-1e-5, 1e-5):
            at = x + near
            kind = "notch" if FLAP[0] < at < FLAP[1] else ("cut" if AILERON[0] < at < AILERON[1] else "whole")
            row = wing_ring(min(at, 5.6255), side, kind)
            if near > 0 or x in FLAP + AILERON:  # both sides of an end wall, so that it stands upright
                rows.append(row)
    under = lambda i, j: "SkinLower" if j >= 44 else None
    panel.solid(rows, flip, under)
    parts = [panel]
    for label, (a, b), kind, line, count in (("Flap", FLAP, "flap", FLAP_HINGE, 11), ("Aileron", AILERON, "aileron", AILERON_HINGE, 13)):
        part = Part(f"Wing/{word}{label}", f"{label.lower()}_{word.lower()}", "Skin")
        rows = [wing_ring(x, side, kind) for x in spread(a + 0.004, b - 0.004, 0.09)]
        part.solid(rows, flip, lambda i, j, c=count: "SkinLower" if j >= c else None)
        ends = []
        for x in (a, b):
            s, z = wing_point(x, hinge_u(line, x), -1 if kind == "flap" else 0)
            ends.append(world(side * x, s, z))
        part.hinge = tuple(ends)
        parts.append(part)
    return parts


def slab(place, lead, trail, half, low, high, count=14):
    """Closed symmetric section between two stations; `half` is its greatest half thickness."""
    def at(s):
        return half / 0.5 * half_thick(min(1.0, max(0.0, (s - lead) / (trail - lead))))
    run = [low + (high - low) * ((1 - math.cos(math.pi * i / count)) / 2) for i in range(count + 1)]
    ring = [place(s, at(s)) for s in reversed(run)] + [place(s, -at(s)) for s in (run[1:] if low <= lead else run)]
    return ring + [ring[0]]


HORN = ((1.250, HINGE_TAIL), (1.519, 8.231))  # elevator balance: solved outer corner, inner end read from m09


def tailplane(side):
    """Fixed tailplane and elevator with its horn balance."""
    word, flip = ("Right" if side > 0 else "Left"), side > 0
    fixed, moving = Part(f"Tail/{word}Tailplane", "cabin_exterior", "Skin"), Part(f"Tail/{word}Elevator", "elevator", "Skin")
    fixed_rows, moving_rows = [], []
    xs = spread(0.0, 1.25, 0.08) + spread(1.25, 1.519, 0.04)[1:] + [1.6 * math.sin(math.pi / 2 * i / 24) for i in range(20, 24)] + [1.5995]
    for x in sorted(set(xs)):
        lead, trail = TAIL_LEAD(x), TAIL_TRAIL(x)
        half = 0.066 * (1 - 0.45 * x / 1.6) * math.sqrt(min(1.0, (trail - lead) / 0.7))  # ESTIMATE, 10 % at the root as seen in m16
        cut = HINGE_TAIL if x <= HORN[0][0] else HORN[0][1] + (HORN[1][1] - HORN[0][1]) * (x - HORN[0][0]) / (HORN[1][0] - HORN[0][0])
        place = lambda s, d, x=x: world(side * x, s, TAIL_Z + d)
        if x <= HORN[1][0]:
            fixed_rows.append(slab(place, lead, trail, half, lead, max(cut, lead + 0.004)))
        if x >= 0.06:
            end = min(trail, 8.65 + (x - 0.06) * 1.47)  # cut away for the rudder
            start = cut + 0.006 if x <= HORN[1][0] else lead
            moving_rows.append(slab(place, lead, trail, half, start, max(end, start + 0.003)))
    fill = max(len(r) for r in moving_rows)
    moving_rows = [r if len(r) == fill else r[:15] + [r[14]] + r[15:] for r in moving_rows]
    under = lambda i, j: "SkinLower" if j >= 14 else None
    fixed.solid(fixed_rows, flip, under)
    moving.solid(moving_rows, flip, under)
    moving.hinge = (world(side * 0.06, HINGE_TAIL, TAIL_Z), world(side * 1.25, HINGE_TAIL, TAIL_Z))
    return [fixed, moving]


FIN_HALF = ((-0.1, 0.045), (0.2, 0.056), (0.5, 0.062), (0.9, 0.056), (1.34, 0.044), (1.5, 0.018))  # ESTIMATE


def fin():
    """Fin with its fillet to the hull, and the rudder with its horn."""
    fixed, moving = Part("Tail/Fin", "cabin_exterior", "Skin"), Part("Tail/Rudder", "rudder", "Skin")
    fixed_rows, moving_rows = [], []
    for z in [0.44, 0.48] + spread(0.495, 0.7, 0.013) + spread(0.75, HORN_Z - 0.004, 0.06):
        lead, trail = FIN_LEAD(z), RUDDER_TRAIL(z)
        flare = 0.05 * math.exp(-max(0.0, z - 0.52) / 0.05)  # ESTIMATE of the root fillet
        along = lambda s, a=lead: max(0.0, min(1.0, (s - a) / (HINGE_RUDDER - a)))
        blend = lambda s: min(1.0, along(s) / 0.55) ** 1.5 * min(1.0, (1 - along(s)) / 0.4)  # follows the chord, dies out before the rudder
        fixed_rows.append(slab(lambda s, d, z=z, f=flare: world(math.copysign(abs(d) + f * blend(s), d) if d else 0.0, s, z), lead, trail, lerp(FIN_HALF, z), lead, HINGE_RUDDER - 0.006))
    levels = [-0.1, -0.09, -0.07, -0.04, 0.0] + spread(0.06, HORN_Z - 1e-5, 0.07) + spread(HORN_Z + 1e-5, 1.44, 0.025) + [1.455, 1.47, 1.48, 1.49, 1.4965, 1.4995]
    for z in levels:
        trail = RUDDER_TRAIL(z)
        start = HINGE_RUDDER + 0.004 if z < HORN_Z else FIN_LEAD(z)
        nose = min(FIN_LEAD(max(z, 0.7)), trail - 0.6) if z < HORN_Z else start
        if z < 0.0:
            nose = trail - 1.0
        moving_rows.append(slab(lambda s, d, z=z: world(d, s, z), nose, trail, lerp(FIN_HALF, z), start, max(trail, start + 0.01)))
    fill = max(len(r) for r in moving_rows)
    moving_rows = [r if len(r) == fill else r[:15] + [r[14]] + r[15:] for r in moving_rows]
    fixed.solid(fixed_rows, False)
    moving.solid(moving_rows, False)
    moving.hinge = (world(0.0, HINGE_RUDDER, -0.1), world(0.0, HINGE_RUDDER, HORN_Z))
    return [fixed, moving]


def orient(part, first=0):
    """Turns the faces added since `first` outward if they enclose a negative volume."""
    total = 0.0
    for t in part.t[first:]:
        p, q, r = (part.v[i] for i in t)
        total += p[0] * (q[1] * r[2] - q[2] * r[1]) - p[1] * (q[0] * r[2] - q[2] * r[0]) + p[2] * (q[0] * r[1] - q[1] * r[0])
    if total < 0:
        part.t[first:] = [t[::-1] for t in part.t[first:]]
    return part


def build(spinner="spinner_wartime", gear=True):
    """Every exterior part."""
    import canopy
    import cockpit
    import details
    import fillet
    import paint
    import skin_lines
    import wells

    hull, lining = fuselage()
    skins = skin_lines.engrave([orient(p) for p in [hull] + wing(1) + wing(-1) + tailplane(1) + tailplane(-1) + fin()])
    for panel, side in ((p, 1 if "Right" in p.name else -1) for p in skins if p.name.endswith("Panel")):
        wells.cut(panel, side)
    return paint.camouflage(skins + [fillet.build(1), fillet.build(-1)] + canopy.build() + details.build(spinner, gear)) + [lining] + cockpit.build()
