"""Exterior of the A6M2 Model 21, first pass. Metres: x right, y forward, z up.

`s` is metres aft of the spinner tip; y = ORIGIN_S - s; z = 0 on the propeller axis.
Outlines come from design/oni232_outlines.json. ESTIMATE marks values that no source states.
"""
import json
import math
import pathlib

DESIGN = pathlib.Path(__file__).resolve().parent.parent / "design"
OUTLINE = json.loads((DESIGN / "oni232_outlines.json").read_text(encoding="utf-8"))
LENGTH = 9.05  # printed figure, provisional: see the length conflict in design/airframe.json
HALF_SPAN = 6.0
# ONI's plan is about 3.6 % long for its span, so wing chords are scaled by its span, not by LENGTH.
WING_SCALE = OUTLINE["wing_plan"]["frame_px"]["nose"] - OUTLINE["wing_plan"]["frame_px"]["tail"]
WING_SCALE *= 2 * HALF_SPAN / (OUTLINE["wing_plan"]["frame_px"]["tips"][1] - OUTLINE["wing_plan"]["frame_px"]["tips"][0])
WING_LEAD = 0.1804  # root leading edge as a fraction of length, ONI plan
ORIGIN_S = 0.268 * LENGTH  # near the front spar, 30 % of the root chord
SIDE = sorted(OUTLINE["side"]["rows"])
COWL_LIP, FLAP_LINE, FIREWALL = 0.0610, 0.1605, 0.2011  # fractions of length, ONI side view
CANOPY = (0.236, 0.490)  # windscreen foot and rear foot, ONI side view
FIN = (0.755, 0.975)
WIDTH = [(0.061, 0.0560), (0.075, 0.0643), (0.20, 0.0643), (0.30, 0.0620), (0.4685, 0.0546), (0.731, 0.0308),
         (0.88, 0.0130), (1.0, 0.0008)]  # half width / length, ONI plan; aft of 0.731 ESTIMATE
AILERON, FLAP = (2.222, 5.448), (0.75, 2.20)  # photo solve; flap inner end ESTIMATE
AILERON_CHORD = (0.419, 0.203)  # TTT 8
# The photo solve frame is pitched against the propeller axis: its tail cone sits 0.207 m high at 9.129 m aft.
PITCH = 0.207 / 9.129
WING_ROOT = (0.546, -0.358 - PITCH * 1.654)  # x and z of the root leading edge, photo solve on the propeller axis
DIHEDRAL = (0.526 - PITCH * (2.607 - 1.654)) / (HALF_SPAN - 0.546)  # photo solve, tip against root leading edge
THICKNESS = [(0.0, 0.1426), (2.475, 0.1421), (3.825, 0.1112), (4.875, 0.0902), (6.0, 0.0750)]  # rib table; tip ESTIMATE
INCIDENCE = [(0.0, 2.0), (2.475, 2.0), (3.825, 0.0), (4.875, -0.5), (6.0, -0.5)]  # rib table


def lerp(table, x):
    """Piecewise linear lookup, held at the ends."""
    if x <= table[0][0]:
        return table[0][1]
    for (a, p), (b, q) in zip(table, table[1:]):
        if x <= b:
            return p + (q - p) * (x - a) / (b - a)
    return table[-1][1]


def outline(column, skip):
    """One side-view edge in metres with the named spans bridged by straight lines."""
    return [(r[0], r[column] * LENGTH) for r in SIDE if r[0] > COWL_LIP + 0.012 and not any(a < r[0] < b for a, b in skip)]


TOP = outline(1, [CANOPY, FIN]) + [(1.0, 0.005)]
BOTTOM = outline(2, [(0.12, 0.215)]) + [(1.0, -0.005)]  # the oil cooler is not hull


class Part:
    """A named mesh with its simulator role and material."""

    def __init__(self, name, role, material):
        self.name, self.role, self.mat, self.joints, self.v, self.t = name, role, material, [], [], []

    def grid(self, rows, flip=False):
        """Skin between successive rows of points."""
        base, width = len(self.v), len(rows[0])
        self.v += [q for row in rows for q in row]
        for i in range(len(rows) - 1):
            for j in range(width - 1):
                a, c = base + i * width + j, base + (i + 1) * width + j
                for tri in ((a, a + 1, c + 1), (a, c + 1, c)):
                    self.t.append(tri if flip else tri[::-1])

    def cap(self, ring, flip):
        """Close a ring with a fan from its middle."""
        base = len(self.v)
        points = ring[:-1]
        self.v += points + [tuple(sum(p[k] for p in points) / len(points) for k in range(3))]
        for j in range(len(points)):
            tri = (base + len(points), base + j, base + (j + 1) % len(points))
            self.t.append(tri if flip else tri[::-1])

    def solid(self, rows, flip=False):
        """Skin plus both end caps."""
        self.grid(rows, flip)
        self.cap(rows[0], not flip)
        self.cap(rows[-1], flip)


def hull_ring(fraction, count=48, shrink=0.0):
    """Closed fuselage section at a fraction of length."""
    top, bottom, half = lerp(TOP, fraction) - shrink, lerp(BOTTOM, fraction) + shrink, lerp(WIDTH, fraction) * LENGTH - shrink
    middle, y = (top + bottom) / 2, ORIGIN_S - fraction * LENGTH
    angles = (2 * math.pi * (i % count) / count for i in range(count + 1))
    return [(half * math.sin(a), y, middle + (top - middle) * math.cos(a)) for a in angles]


def circle(s, radius, z=0.0, count=48):
    """Closed round section."""
    return [(radius * math.sin(2 * math.pi * (i % count) / count), ORIGIN_S - s, z + radius * math.cos(2 * math.pi * (i % count) / count)) for i in range(count + 1)]


def fuselage():
    """Hull aft of the firewall, hollow cowling, engine face and spinner."""
    hull = Part("Fuselage/Hull", "cabin_exterior", "Skin")
    n = 60
    hull.solid([hull_ring(FIREWALL + (0.9995 - FIREWALL) * i / n) for i in range(n + 1)])
    cowl = Part("Cowling/Cowl", "nose_cowling", "Cowl")
    inner = 0.330  # intake radius ESTIMATE from the ONI front view
    lip = [circle(COWL_LIP * LENGTH + 0.30, inner + 0.03), circle(COWL_LIP * LENGTH + 0.04, inner)]
    lip += [circle(COWL_LIP * LENGTH, inner + 0.045), circle(COWL_LIP * LENGTH + 0.02, 0.455)]
    outer = [hull_ring(0.0745 + (FIREWALL - 0.004 - 0.0745) * i / 14) for i in range(15)]
    inside = [hull_ring(FIREWALL - 0.004 - (FIREWALL - 0.12) * i / 4, shrink=0.02) for i in range(5)]
    rows = lip + outer + inside
    cowl.grid(rows + [rows[0]])
    engine = Part("Cowling/EngineFace", "nose_cowling", "Dark")
    engine.solid([circle(COWL_LIP * LENGTH + 0.32, 0.36), circle(COWL_LIP * LENGTH + 0.36, 0.36)])
    spinner = Part("Propeller/Spinner", "propeller_spinner", "Spinner")
    nose = [(r[0] * LENGTH, (r[1] - r[2]) / 2 * LENGTH) for r in SIDE if r[0] < 0.055]
    spinner.solid([circle(0.0, 0.004)] + [circle(s, r) for s, r in nose] + [circle(COWL_LIP * LENGTH + 0.10, nose[-1][1])])
    return [hull, cowl, engine, spinner]


def edge(column, y):
    """Wing leading (2) or trailing (3) edge in metres aft, averaged over both ONI wings."""
    rows = {}
    for row in OUTLINE["wing_plan"]["rows"]:
        rows.setdefault(row[1] * HALF_SPAN, []).append(WING_LEAD * LENGTH + (row[column] - WING_LEAD) * WING_SCALE)
    table = sorted((k, sum(v) / len(v)) for k, v in rows.items())
    if y < 1.2:  # the fillet starts here, so extend the straight edge inboard
        (a, p), (b, q) = (1.2, lerp(table, 1.2)), (2.4, lerp(table, 2.4))
        return p + (q - p) * (y - a) / (b - a)
    last, value = table[-1]
    if y > last:  # close the rounded tip
        middle = (edge(2, last) + edge(3, last)) / 2
        return middle + (value - middle) * math.sqrt(max(0.0, 1 - ((y - last) / (HALF_SPAN - last)) ** 2))
    return lerp(table, y)


def section(y, side, low=0.0, high=1.0, count=16):
    """Closed ring round part of the wing section between two chord fractions."""
    lead, chord = edge(2, y), max(edge(3, y) - edge(2, y), 0.02)
    thick, camber, twist = lerp(THICKNESS, y), 0.02 + 0.01 * y / HALF_SPAN, math.radians(lerp(INCIDENCE, y))
    base = WING_ROOT[1] + DIHEDRAL * (y - WING_ROOT[0])

    def point(u, surface):
        half = 5 * thick * (0.2969 * math.sqrt(u) - 0.126 * u - 0.3516 * u * u + 0.2843 * u**3 - 0.1036 * u**4)
        mean = camber * (u / 0.15) * (2 - u / 0.15) if u < 0.15 else camber * (1 - u) / 0.85
        return (side * y, ORIGIN_S - lead - chord * u, base + chord * (mean + surface * half - math.tan(twist) * u))

    steps = [low + (high - low) * (1 - math.cos(math.pi * i / count)) / 2 for i in range(count + 1)]
    ring = [point(u, 1) for u in reversed(steps)] + [point(u, -1) for u in (steps[1:] if low == 0 else steps)]
    return ring + [ring[0]]


def hinge_fraction(y):
    """Aileron hinge line as a chord fraction, carried inboard over the flap."""
    a, b = AILERON
    chord = AILERON_CHORD[0] + (AILERON_CHORD[1] - AILERON_CHORD[0]) * (y - a) / (b - a)
    return 1 - chord / (edge(3, y) - edge(2, y))


def wing(side):
    """Fixed panel, aileron and flap for one side."""
    word, flip, parts = ("Right" if side > 0 else "Left"), side < 0, []
    panel = Part(f"Wing/{word}Panel", "wing_structure", "Skin")
    for a, b, cut in ((0.30, FLAP[0], False), (*FLAP, True), (FLAP[1], AILERON[0], False), (*AILERON, True), (AILERON[1], 5.995, False)):
        n = max(3, int((b - a) / 0.12))
        ys = [a + (b - a) * i / n for i in range(n + 1)]
        panel.solid([section(y, side, 0.0, hinge_fraction(y) if cut else 1.0) for y in ys], flip)
    parts.append(panel)
    for label, (a, b) in (("Flap", FLAP), ("Aileron", AILERON)):
        part = Part(f"Wing/{word}{label}", f"{label.lower()}_{word.lower()}", "Skin")
        a, b = a + 0.006, b - 0.006
        ys = [a + (b - a) * i / 16 for i in range(17)]
        rows = [section(y, side, hinge_fraction(y) + 0.004, 1.0) for y in ys]
        part.solid(rows, flip)
        count = len(rows[0]) // 2
        middle = lambda r: tuple((p + q) / 2 for p, q in zip(r[count - 1], r[count]))
        part.hinge = (middle(rows[0]), middle(rows[-1]))
        parts.append(part)
    return parts


TAIL = [(0.30, 0.7315, 0.893), (0.90, 0.757, 0.879), (1.50, 0.782, 0.8665), (1.90, 0.798, 0.858), (2.15, 0.8105, 0.850),
        (2.28, 0.819, 0.843), (2.34, 0.830, 0.834)]  # y, leading and trailing fraction, ONI plan
ELEVATOR = 0.838  # hinge fraction of length, ONI plan
TAIL_Z = 0.19  # ONI side view, tailplane root


def slab(place, lead, trail, thick, low, high, count=12):
    """Closed symmetric section between two stations; `place` maps (s, offset) to a point."""
    def half(s):
        u = min(1.0, max(0.0, (s - lead) / (trail - lead)))
        return (trail - lead) * 5 * thick * (0.2969 * math.sqrt(u) - 0.126 * u - 0.3516 * u * u + 0.2843 * u**3 - 0.1036 * u**4)
    steps = [low + (high - low) * (1 - math.cos(math.pi * i / count)) / 2 for i in range(count + 1)]
    ring = [place(s, half(s)) for s in reversed(steps)] + [place(s, -half(s)) for s in (steps[1:] if low == lead else steps)]
    return ring + [ring[0]]


def tailplane(side):
    """Fixed tailplane and elevator for one side."""
    word, flip, out = ("Right" if side > 0 else "Left"), side < 0, []
    hinge = ELEVATOR * LENGTH
    fixed, moving = Part(f"Tail/{word}Tailplane", "cabin_exterior", "Skin"), Part(f"Tail/{word}Elevator", "elevator", "Skin")
    rows_fixed, rows_moving = [], []
    for i in range(21):
        y = 0.05 + 2.27 * i / 20
        lead = lerp([(a, b) for a, b, _ in TAIL], y) * LENGTH
        trail = lerp([(a, c) for a, _, c in TAIL], y) * LENGTH
        place = lambda s, d, y=y: (side * y, ORIGIN_S - s, TAIL_Z + d)
        rows_fixed.append(slab(place, lead, trail, 0.09, lead, min(hinge, trail)))
        if y > 0.16 and trail > hinge + 0.03:
            rows_moving.append(slab(place, lead, trail, 0.09, hinge + 0.006, trail))
    fixed.solid(rows_fixed, flip)
    moving.solid(rows_moving, flip)
    ends = (rows_moving[0], rows_moving[-1])
    moving.hinge = tuple((r[0][0], ORIGIN_S - hinge, TAIL_Z) for r in ends)
    return [fixed, moving]


def fin():
    """Fixed fin and rudder from the ONI side outline above the hull."""
    rows = [(r[0] * LENGTH, r[1] * LENGTH) for r in SIDE if FIN[0] <= r[0] <= FIN[1]]
    peak = max(rows, key=lambda r: r[1])
    front, back = [r[::-1] for r in rows if r[0] <= peak[0]], sorted(r[::-1] for r in rows if r[0] >= peak[0])
    hinge = 0.905 * LENGTH
    fixed, moving = Part("Tail/Fin", "cabin_exterior", "Skin"), Part("Tail/Rudder", "rudder", "Skin")
    fixed_rows, moving_rows = [], []
    for i in range(25):
        z = 0.30 + (peak[1] - 0.012 - 0.30) * i / 24
        lead, trail = lerp(sorted(front), z), lerp(back, z)
        place = lambda s, d, z=z: (d, ORIGIN_S - s, z)
        fixed_rows.append(slab(place, lead, trail, 0.08, lead, min(hinge, trail)))
        if z > 0.36:
            moving_rows.append(slab(place, lead, trail, 0.08, hinge + 0.006, trail))
    fixed.solid(fixed_rows, True)
    moving.solid(moving_rows, True)
    moving.hinge = tuple((0.0, ORIGIN_S - hinge, r[0][2]) for r in (moving_rows[0], moving_rows[-1]))
    return [fixed, moving]


def build():
    """Every part of the first pass. Canopy, propeller blades, gear, guns and oil cooler are not modelled yet."""
    return fuselage() + wing(1) + wing(-1) + tailplane(1) + tailplane(-1) + fin()
