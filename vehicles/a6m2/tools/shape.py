"""Main shapes of the A6M2 Model 21; smaller parts are in details.py. Metres: x right, y forward, z up.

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
# Wing edges measured in a photograph from above; the ONI plan view tapers about 0.1 m too much outboard.
PLANFORM = json.loads((DESIGN / "wing_planform.json").read_text(encoding="utf-8"))["rows"]
ORIGIN_S = 0.268 * LENGTH  # near the front spar, 30 % of the root chord
SIDE = sorted(OUTLINE["side"]["rows"])
COWL_LIP, FLAP_LINE, FIREWALL = 0.0610, 0.1605, 0.2011  # fractions of length, ONI side view
CANOPY = (0.236, 0.490)  # windscreen foot and rear foot, ONI side view
FIN = (0.755, 0.975)
WIDTH = [(0.061, 0.0560), (0.075, 0.0643), (0.20, 0.0643), (0.30, 0.0620), (0.4685, 0.0546), (0.731, 0.0308),
         (0.88, 0.0130), (1.0, 0.0008)]  # half width / length, ONI plan; aft of 0.731 ESTIMATE
AILERON, FLAP = (2.19, 5.49), (0.75, 2.17)  # outer corner from the overhead photograph, TTT 8 length; flap inner end ESTIMATE
AILERON_CHORD = (0.419, 0.203)  # TTT 8
# The photo solve frame is pitched against the propeller axis: its tail cone sits 0.207 m high at 9.129 m aft.
PITCH = 0.207 / 9.129
# Slope and height from the solved aileron hinge ends; the ONI front view gives 0.135 for the slope.
DIHEDRAL = 0.1236
WING_ROOT = (0.546, -0.449)  # x and z of the root leading edge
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
TOP = sorted(TOP + [(2.245 / LENGTH, 0.796), (2.70 / LENGTH, lerp(TOP, 2.70 / LENGTH))])  # windscreen foot: photo solve
BOTTOM = outline(2, [(0.12, 0.215)]) + [(1.0, -0.005)]  # the oil cooler is not hull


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
        base = len(self.v)
        points = ring[:-1]
        self.v += points + [tuple(sum(p[k] for p in points) / len(points) for k in range(3))]
        for j in range(len(points)):
            tri = (base + len(points), base + j, base + (j + 1) % len(points))
            self.t.append(tri if flip else tri[::-1])

    def solid(self, rows, flip=False, zone=None):
        """Skin plus both end caps."""
        self.grid(rows, flip, zone)
        self.cap(rows[0], not flip)
        self.cap(rows[-1], flip)


COCKPIT = (2.56, 3.62, 0.30, -0.42)  # front, rear, half width, floor height: ESTIMATE inside the measured canopy


def hull_ring(fraction, count=48, shrink=0.0, open_top=False):
    """Closed fuselage section at a fraction of length; the cockpit is pressed into its top."""
    top, bottom, half = lerp(TOP, fraction) - shrink, lerp(BOTTOM, fraction) + shrink, lerp(WIDTH, fraction) * LENGTH - shrink
    middle, y = (top + bottom) / 2, ORIGIN_S - fraction * LENGTH
    angles = (2 * math.pi * (i % count) / count for i in range(count + 1))
    ring = [(half * math.sin(a), y, middle + (top - middle) * math.cos(a)) for a in angles]
    if open_top:
        ring = [(x, y, COCKPIT[3]) if z > 0 and abs(x) < COCKPIT[2] else (x, y, z) for x, y, z in ring]
    return hull_well(ring, fraction)


BELLY = (17, 31)  # ring columns painted in the lower colour: more than 127 degrees from the top


def well_ceiling(s):
    """Hull roof over the stowed wheel: between the wing's own roof and its upper skin."""
    ring, y = section(0.5, 1, count=40)[40::-1], ORIGIN_S - s
    for a, b in zip(ring, ring[1:]):
        if b[1] <= y <= a[1]:
            return a[2] + (b[2] - a[2]) * (a[1] - y) / max(a[1] - b[1], 1e-9) - 0.012
    return ring[0][2]


def hull_well(ring, fraction):
    """Cuts the wheel well into a 48-sided hull section, with vertical walls on the circle."""
    s, reach = fraction * LENGTH, WHEEL[2] + 0.004  # just outside the wing's own wall
    if len(ring) != 49 or abs(s - WHEEL[1]) >= reach:
        return ring
    ceiling = well_ceiling(s)
    edge_x = WHEEL[0] - math.sqrt(reach**2 - (s - WHEEL[1]) ** 2)
    top, bottom, half = lerp(TOP, fraction), lerp(BOTTOM, fraction), lerp(WIDTH, fraction) * LENGTH
    middle, tall, y = (top + bottom) / 2, (top - bottom) / 2, ring[0][1]
    side = half * math.sqrt(max(0.0, 1 - ((ceiling - middle) / tall) ** 2))
    if edge_x >= side:
        return ring
    low = lambda x: middle - tall * math.sqrt(max(0.0, 1 - (x / half) ** 2))
    halfway = (middle + ceiling) / 2
    path = [(half * math.sqrt(max(0.0, 1 - ((halfway - middle) / tall) ** 2)), halfway), (side, ceiling), (edge_x, ceiling), (edge_x, low(edge_x))]
    path += [(edge_x * (1 - k / 8), low(edge_x * (1 - k / 8))) for k in range(1, 8)]
    ring = list(ring)
    for k, (x, z) in enumerate(path):
        ring[13 + k], ring[35 - k] = (x, y, z), (-x, y, z)
    return ring


def hull_height(x, s):
    """Height of the upper hull surface at a lateral offset."""
    fraction = s / LENGTH
    top, bottom, half = lerp(TOP, fraction), lerp(BOTTOM, fraction), lerp(WIDTH, fraction) * LENGTH
    return (top + bottom) / 2 + (top - bottom) / 2 * math.sqrt(max(0.0, 1 - (x / half) ** 2))


def circle(s, radius, z=0.0, count=48):
    """Closed round section."""
    return [(radius * math.sin(2 * math.pi * (i % count) / count), ORIGIN_S - s, z + radius * math.cos(2 * math.pi * (i % count) / count)) for i in range(count + 1)]


def fuselage():
    """Hull aft of the firewall, hollow cowling, engine face and spinner."""
    hull = Part("Fuselage/Hull", "cabin_exterior", "Skin")
    front, rear = COCKPIT[0] / LENGTH, COCKPIT[1] / LENGTH
    span = lambda a, b, n, hole: [hull_ring(a + (b - a) * i / n, open_top=hole) for i in range(n + 1)]
    forward = sorted({FIREWALL + (front - FIREWALL) * i / 10 for i in range(11)}
                     | {(WHEEL[1] + WHEEL[2] * math.sin(math.pi * i / 48)) / LENGTH for i in range(-24, 25)})
    rows = [hull_ring(f) for f in forward] + span(front, rear, 10, True) + span(rear, 0.9995, 50, False)
    first = len(forward)

    def zone(i, j):
        if first <= i < first + 10 and any(abs(rows[i][k][0]) < COCKPIT[2] and rows[i][k][2] == COCKPIT[3] for k in (j, j + 1)):
            return "Interior"
        inside = 14 <= j < 34 and all(r[14][2] == r[15][2] for r in rows[i : i + 2])
        return "SkinLower" if inside or BELLY[0] <= j < BELLY[1] else None

    hull.solid(rows, zone=zone)
    cowl = Part("Cowling/Cowl", "nose_cowling", "Cowl")
    inner, start, depth = 0.400, COWL_LIP * LENGTH, 0.19  # intake radius and lip depth ESTIMATES from photograph sep4
    lip = [circle(start + 0.30, inner + 0.03), circle(start + 0.04, inner)]
    for i in range(11):  # a quarter ellipse from the lip to the full section
        a = math.pi / 2 * i / 11
        s, t = start + depth * (1 - math.cos(a)), math.sin(a)
        ring = hull_ring((start + depth) / LENGTH)
        lip.append([(p[0] + (q[0] - p[0]) * t, ORIGIN_S - s, p[2] + (q[2] - p[2]) * t) for p, q in zip(circle(s, inner + 0.012), ring)])
    full = (start + depth) / LENGTH
    outer = [hull_ring(full + (FLAP_LINE - full) * i / 12) for i in range(13)]
    inside = [hull_ring(FLAP_LINE - (FLAP_LINE - 0.10) * i / 4, shrink=0.02) for i in range(5)]
    rows = lip + outer + inside
    last = len(lip) + len(outer) - 1  # last row on the outside
    cowl.grid(rows + [rows[0]], zone=lambda i, j: "Dark" if i < 1 or i >= last else ("CowlLower" if BELLY[0] <= j < BELLY[1] else None))
    engine = Part("Cowling/EngineFace", "nose_cowling", "Dark")
    engine.solid([circle(COWL_LIP * LENGTH + 0.30, 0.50), circle(COWL_LIP * LENGTH + 0.34, 0.50)])
    from details import tube  # the front cylinder row; the Sakae 12 has two rows of seven

    for k in range(7):
        a, y = 2 * math.pi * k / 7, ORIGIN_S - COWL_LIP * LENGTH - 0.22
        tube(engine, (0.17 * math.sin(a), y, 0.17 * math.cos(a)), (0.49 * math.sin(a), y, 0.49 * math.cos(a)), 0.07)
    spinner = Part("Propeller/Spinner", "propeller_spinner", "Spinner")
    nose = [(r[0] * LENGTH, (r[1] - r[2]) / 2 * LENGTH) for r in SIDE if r[0] < 0.055]
    spinner.solid([circle(0.0, 0.004)] + [circle(s, r) for s, r in nose] + [circle(COWL_LIP * LENGTH + 0.10, nose[-1][1])])
    return [hull, cowl, engine, spinner]


def edge(column, y):
    """Wing leading (2) or trailing (3) edge in metres aft of the spinner tip."""
    return lerp([(row[0], row[column - 1]) for row in PLANFORM], y)


LEG_X = 1.80  # leg pivot, from the solved ground contact and wheel cover
WHEEL = (0.666, 2.11, 0.315)  # stowed wheel centre x and s, and well radius; details.py checks the fit
TROUGH = (0.105, LEG_X + 0.08)  # half width and outer end of the leg trough


def well_half(y):
    """Half width of the wheel well and leg trough along the chord."""
    gap = y - WHEEL[0]
    wheel = math.sqrt(max(0.0, WHEEL[2] ** 2 - gap * gap))
    return max(wheel, TROUGH[0]) if gap > 0 else wheel


def section(y, side, low=0.0, high=1.0, count=16, extra=0.0, well=None, lift=0.0):
    """Closed ring round part of the wing section between two chord fractions.

    `well` is None, or whether the wheel well is open here; both keep the same point count.
    `lift` swells the upper surface and sinks the lower one into the wing, for the fillet.
    """
    lead, chord = edge(2, y), max(edge(3, y) - edge(2, y), 0.02) + extra
    thick, camber, twist = lerp(THICKNESS, y), 0.02 + 0.01 * y / HALF_SPAN, math.radians(lerp(INCIDENCE, y))
    base = WING_ROOT[1] + DIHEDRAL * (max(y, 0.30) - WING_ROOT[0])  # flat across the belly

    def point(u, surface):
        half = 5 * thick * (0.2969 * math.sqrt(u) - 0.126 * u - 0.3516 * u * u + 0.2843 * u**3 - 0.1036 * u**4)
        mean = camber * (u / 0.15) * (2 - u / 0.15) if u < 0.15 else camber * (1 - u) / 0.85
        if surface == 0:  # roof of the wheel well
            surface, half = 1, max(half - 0.025 / chord, 0.0)
        rise = 0.0
        if lift:
            half *= 1.0 if surface > 0 else 0.5
            rise = lift * math.sin(math.pi * (u - low) / (high - low)) ** 2 if surface > 0 else 0.008 * (high - u) / (high - low)
            rise += 0.9 * lift * max(0.0, (u - 0.75) / 0.25) ** 2  # the tail of the fillet climbs the hull side: photo sep2
        return (side * y, ORIGIN_S - lead - chord * u, base + chord * (mean + surface * half - math.tan(twist) * u) + rise)

    steps = [low + (high - low) * (1 - math.cos(math.pi * i / count)) / 2 for i in range(count + 1)]
    upper = [point(u, 1) for u in reversed(steps)]
    if well is None:
        ring = upper + [point(u, -1) for u in (steps[1:] if low == 0 else steps)]
        return ring + [ring[0]]
    fore, aft = ((WHEEL[1] + k * well_half(y) - lead) / chord for k in (-1, 1))
    if not well:  # only the point count matters here; keep the columns on the section
        fore = max(0.04, fore)
        aft = max(fore + 0.02, aft)
    ring = upper + [point(fore * (1 - math.cos(math.pi / 2 * i / 12)), -1) for i in range(1, 13)]
    ring += [point(fore + (aft - fore) * i / 12, 0 if well else -1) for i in range(13)]
    ring += [point(aft + (high - aft) * i / 16, -1) for i in range(17)]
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
    inner, outer = WHEEL[0] - WHEEL[2], TROUGH[1]
    ys = {AILERON[1] * i / 46 for i in range(47)} | {inner, outer, *FLAP, *AILERON}
    ys |= {WHEEL[0] - WHEEL[2] * math.cos(math.pi * i / 36) for i in range(37)}
    rows = []
    for y in sorted(ys):  # a step in the section repeats its station, which draws the wall between
        for near in (-1e-6, 1e-6):
            cut = any(p < y + near < q for p, q in (FLAP, AILERON))
            row = section(y, side, 0.0, hinge_fraction(y) if cut else 1.0, 40, well=inner < y + near < outer)
            if not rows or row != rows[-1]:
                rows.append(row)
    panel.solid(rows, flip, lambda i, j: "SkinLower" if j >= 40 else None)
    parts.append(panel)
    tip = Part(f"Wing/{word}FoldingTip", "wing_structure", "Skin")  # no loader channel folds it yet
    a, b = AILERON[1] + 0.004, 5.998
    tip.solid([section(a + (b - a) * math.sin(math.pi / 2 * i / 14), side) for i in range(15)], flip, lambda i, j: "SkinLower" if j >= 16 else None)
    parts.append(tip)
    fillet = Part(f"Wing/{word}Fillet", "wing_structure", "Skin")  # size ESTIMATE from the Langley side view
    fillet.solid([section(0.30 + 0.75 * i / 16, side, 0.30, 1.0, extra=0.50 * (1 - i / 16) ** 2.5,
                          lift=0.13 * (1 - i / 16) ** 3 - 0.002) for i in range(17)], flip, lambda i, j: "SkinLower" if j >= 17 else None)
    for i, t in enumerate(fillet.t):  # the root end shows under the belly
        if all(abs(abs(fillet.v[k][0]) - 0.30) < 1e-6 for k in t):
            fillet.zone[i] = "SkinLower"
    parts.append(fillet)
    for label, (a, b) in (("Flap", FLAP), ("Aileron", AILERON)):
        part = Part(f"Wing/{word}{label}", f"{label.lower()}_{word.lower()}", "Skin")
        a, b = a + 0.006, b - 0.006
        ys = [a + (b - a) * i / 16 for i in range(17)]
        rows = [section(y, side, hinge_fraction(y) + 0.004, 1.0) for y in ys]
        part.solid(rows, flip, lambda i, j: "SkinLower" if j >= 16 else None)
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
    under = lambda i, j: "SkinLower" if j >= 12 else None
    fixed.solid(rows_fixed, flip, under)
    moving.solid(rows_moving, flip, under)
    ends = (rows_moving[0], rows_moving[-1])
    moving.hinge = tuple((r[0][0], ORIGIN_S - hinge, TAIL_Z) for r in ends)
    return [fixed, moving]


def fin():
    """Fixed fin and rudder from the ONI side outline above the hull."""
    rows = [(r[0] * LENGTH, r[1] * LENGTH) for r in SIDE if FIN[0] <= r[0] <= FIN[1]]
    peak = max(rows, key=lambda r: r[1])
    front, back = [r[::-1] for r in rows if r[0] <= peak[0]], sorted(r[::-1] for r in rows if r[0] >= peak[0])
    hinge, horn, step = 8.12, 7.98, 1.45  # photo solve times 9.05 / 9.131: hinge, horn balance front and its foot
    fixed, moving = Part("Tail/Fin", "cabin_exterior", "Skin"), Part("Tail/Rudder", "rudder", "Skin")
    fixed_rows, moving_rows = [], []
    levels = sorted([0.30 + (peak[1] - 0.012 - 0.30) * i / 24 for i in range(25)] + [step - 1e-4, step + 1e-4])
    for z in levels:
        cut = horn if z > step else hinge
        lead, trail = lerp(sorted(front), z), lerp(back, z)
        place = lambda s, d, z=z: (d, ORIGIN_S - s, z)
        fixed_rows.append(slab(place, lead, trail, 0.08, lead, max(lead + 0.01, min(cut, trail))))
        if z > 0.36:
            moving_rows.append(slab(place, lead, trail, 0.08, max(lead + 0.012, cut + 0.006), trail))
    fixed.solid(fixed_rows, True)
    moving.solid(moving_rows, True)
    moving.hinge = tuple((0.0, ORIGIN_S - hinge, r[0][2]) for r in (moving_rows[0], moving_rows[-1]))
    return [fixed, moving]


def build():
    """Every exterior part."""
    import details

    return fuselage() + wing(1) + wing(-1) + tailplane(1) + tailplane(-1) + fin() + details.build()
