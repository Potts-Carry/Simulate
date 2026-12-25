"""Main shapes of the A6M2 Model 21; smaller parts are in details.py. Metres: x right, y forward, z up.

`s` is metres aft of the spinner tip; y = ORIGIN_S - s; z = 0 on the propeller axis.
Outlines come from design/oni232_outlines.json. ESTIMATE marks values that no source states.
"""
import functools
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
COWL_LIP, FIREWALL = 0.0610, 0.2011  # fractions of length, ONI side view; the second is the narrow slot round the hull
FLAP_HINGE, FLAP_TAIL = 1.225, 1.42  # photos langley, sep2, sep4: cowl flap hinge and closed trailing edge, within 0.02
CANOPY = (0.236, 0.490)  # windscreen foot and rear foot, ONI side view
FIN = (0.755, 0.975)
WIDTH = [(0.061, 0.0560), (0.075, 0.0643), (0.20, 0.0643), (0.30, 0.0620), (0.4685, 0.0546), (0.731, 0.0308),
         (0.7906, 0.0251), (0.8464, 0.0196), (0.9094, 0.0168), (0.9448, 0.0110), (0.9724, 0.0066), (0.991, 0.0030),
         (1.0, 0.0015)]  # half width / length, ONI plan; aft of 0.75 photo sep13
AILERON, FLAP = (2.19, 5.49), (0.75, 2.17)  # outer corner from the overhead photograph, TTT 8 length; flap inner end ESTIMATE
AILERON_CHORD = (0.419, 0.203)  # TTT 8
# The photo solve frame is pitched against the propeller axis: its tail cone sits 0.207 m high at 9.129 m aft.
PITCH = 0.207 / 9.129
# Slope and height: fitted to the wing edges and aileron corners in langley, gpn, sep2, sep4 and sep6 with the rib table's incidence
# held, 5.0 px left over. The hinge corners there are mostly on the lower skin. The ONI front view gives 0.135 for the slope.
DIHEDRAL = 0.1159
WING_ROOT = (0.546, -0.400)  # x and z of the root leading edge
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


DECK = 0.175  # the hull proper starts here; ahead of it the outline steps over the cowling and its flaps


def outline(column, skip):
    """One side-view edge in metres with the named spans bridged by straight lines, eased aft of the engine."""
    rows = [(r[0], r[column] * LENGTH) for r in SIDE if r[0] > COWL_LIP + 0.012 and not any(a < r[0] < b for a, b in skip)]
    out = []
    for f, z in rows:  # the drawing was read to about 5 mm, which would show as ripples
        near = [(math.exp(-(((g - f) / 0.015) ** 2)), h) for g, h in rows if abs(g - f) < 0.04 and g >= DECK]
        out.append((f, z if f < DECK else sum(w * h for w, h in near) / sum(w for w, _ in near)))
    return out


# Crest under the rudder and the tail cone behind it: photos langley and gpn, scaled from 9.131 to 9.05 m.
TAIL_CREST = [(7.55, 0.425), (8.145, 0.364), (8.83, 0.352), (8.875, 0.214), (8.92, 0.138), (8.99, 0.085), (9.035, 0.050), (9.05, 0.030)]
TAIL_KEEL = [(8.725, -0.075), (8.93, -0.040), (9.035, -0.012), (9.05, 0.005)]
TOP = [r for r in outline(1, [CANOPY, FIN]) if r[0] * LENGTH < 7.3] + [(s / LENGTH, z) for s, z in TAIL_CREST]
TOP = sorted(TOP)
# The deck rises to the windscreen foot, a photo solve. The skylines of langley, gpn, sep2 and sep6 run straight from there to the
# cowl flaps; the ONI outline sags 10 to 50 mm below them. Only the crest is lifted, because the photographs show plain sides.
# How the lift fades across the section and behind the foot, under the windscreen, is an ESTIMATE.
CREST = [(1.71, 0.666), (2.245, 0.796)]
RISE = [(1.71 + 0.535 * i / 10, lerp(CREST, 1.71 + 0.535 * i / 10) - lerp(TOP, (1.71 + 0.535 * i / 10) / LENGTH)) for i in range(11)]
RISE = [(1.70, 0.0)] + RISE + [(2.33, 0.082), (2.42, 0.058), (2.51, 0.022), (2.56, 0.0)]
BOTTOM = outline(2, [(0.12, 0.215)])   # the oil cooler is not hull
BOTTOM = [r for r in BOTTOM if r[0] * LENGTH < 8.65] + [(s / LENGTH, z) for s, z in TAIL_KEEL]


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


COCKPIT = (2.56, 3.62, 0.33)  # front, rear and half width: ESTIMATE inside the measured canopy; the panel needs 0.655 m


def hull_ring(fraction, count=48, shrink=0.0, open_top=False, well=True):
    """Closed fuselage section at a fraction of length; the cockpit is pressed into its top, the wheel wells into its belly."""
    top, bottom, half = lerp(TOP, fraction) - shrink, lerp(BOTTOM, fraction) + shrink, lerp(WIDTH, fraction) * LENGTH - shrink
    middle, y = (top + bottom) / 2, ORIGIN_S - fraction * LENGTH
    angles = (2 * math.pi * (i % count) / count for i in range(count + 1))
    knife = 0.92 * min(1.0, max(0.0, (fraction * LENGTH - 7.0) / 1.3))  # the crest thins to an edge under the rudder: photo gpn
    rise = lerp(RISE, fraction * LENGTH)
    ring = [(half * math.sin(a) * (1 - knife * max(0.0, math.cos(a))), y, middle + (top - middle) * math.cos(a) + rise * max(0.0, math.cos(a)) ** 4) for a in angles]
    if open_top:
        for k in range(-3, 4):  # columns of the 48-sided section
            ring[k % 48] = (COCKPIT[2] * k / 3, y, cockpit_floor())
        ring[4], ring[44], ring[48] = (COCKPIT[2] + 0.015, y, 0.0), (-COCKPIT[2] - 0.015, y, 0.0), ring[0]
    return hull_well(ring, fraction) if well else ring


@functools.cache
def cockpit_floor():
    """Height of the cockpit floor: the wing passes under the pilot, so the floor clears the highest point of its skin."""
    return max(p[2] for k in range(9) for p in section(COCKPIT[2] * k / 8, 1, count=40)) + 0.012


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
    path = [(side, ceiling), (edge_x, ceiling), (edge_x, low(edge_x))]
    path += [(edge_x * (1 - k / 7), low(edge_x * (1 - k / 7))) for k in range(1, 7)]
    ring = list(ring)
    for k, (x, z) in enumerate(path):
        ring[15 + k], ring[33 - k] = (x, y, z), (-x, y, z)
    return ring


def hull_height(x, s):
    """Height of the upper hull surface at a lateral offset."""
    fraction = s / LENGTH
    top, bottom, half = lerp(TOP, fraction), lerp(BOTTOM, fraction), lerp(WIDTH, fraction) * LENGTH
    across = max(0.0, 1 - (x / half) ** 2)
    return (top + bottom) / 2 + (top - bottom) / 2 * math.sqrt(across) + lerp(RISE, s) * across**2


def circle(s, radius, z=0.0, count=48):
    """Closed round section."""
    return [(radius * math.sin(2 * math.pi * (i % count) / count), ORIGIN_S - s, z + radius * math.cos(2 * math.pi * (i % count) / count)) for i in range(count + 1)]


def fuselage():
    """Hull aft of the firewall, hollow cowling, engine face and spinner."""
    hull = Part("Fuselage/Hull", "cabin_exterior", "Skin")
    front, rear = COCKPIT[0] / LENGTH, COCKPIT[1] / LENGTH
    span = lambda a, b, n, hole: [hull_ring(a + (b - a) * i / n, open_top=hole) for i in range(n + 1)]
    slot = (FIREWALL * LENGTH - 0.012, FIREWALL * LENGTH + 0.012)  # photo langley: about 25 mm wide
    forward = sorted({slot[1] / LENGTH + (front - slot[1] / LENGTH) * i / 10 for i in range(11)}
                     | {w / LENGTH for w in (WHEEL[1] + WHEEL[2] * math.sin(math.pi * i / 48) for i in range(-24, 25)) if w > slot[1] + 1e-4 and hull_ring(w / LENGTH) != hull_ring(w / LENGTH, well=False)})  # sections crowded together where the well does not reach the hull show as creases
    # the fixed ring behind the engine runs forward under the cowl flaps
    rows = [hull_ring(s / LENGTH, shrink=d) for s, d in ((1.27, 0.10), (1.33, 0.055), (1.39, 0.022), (1.45, 0.004), (1.50, 0.0), (1.60, 0.0), (1.70, 0.0))]
    recess = lambda s: [q if 5 <= j <= 12 or 36 <= j <= 43 else p for j, (p, q) in enumerate(zip(hull_ring(s / LENGTH), hull_ring(s / LENGTH, shrink=0.03)))]
    rows += [hull_ring(slot[0] / LENGTH), recess(slot[0]), recess(slot[1])]
    groove = range(len(rows) - 3, len(rows))
    cut = False
    for f in forward:  # the section steps at both ends of the well, so the skin beside it is not twisted
        ring, plain = hull_ring(f), hull_ring(f, well=False)
        if (ring != plain) != cut:
            rows.append(last if cut else plain)
            cut = not cut
        rows.append(ring)
        last = plain
    first = len(rows)
    rows += span(front, rear, 10, True) + span(rear, 0.955, 44, False) + span(0.955, 1.0, 14, False)[1:]

    def zone(i, j):
        if first <= i <= first + 10 and (j <= 4 or j >= 43):
            return "Cockpit"
        if i < 3 or (i in groove and (5 <= j <= 11 or 36 <= j <= 42)):
            return "Dark"
        inside = 15 <= j < 33 and all(r[15][2] == r[16][2] for r in rows[i : i + 2])
        if inside and j in (15, 16, 31, 32):
            return "Interior"
        return "SkinLower" if inside or BELLY[0] <= j < BELLY[1] else None

    hull.solid(rows, zone=zone)
    gone = {2 * (48 * (first - 1) + j) + k for j in range(48) if j <= 4 or j >= 43 for k in (0, 1)}  # open to the footwell of cockpit.py
    keep = [i for i in range(len(hull.t)) if i not in gone]
    hull.zone = {n: hull.zone[i] for n, i in enumerate(keep) if i in hull.zone}
    hull.t = [hull.t[i] for i in keep]
    return [hull, spinner()]


SPINNER = (0.223, 0.311, 1.82, 1.83)  # radius, dome length and two exponents: one fit to langley, sep2 and sep4, 0.45 px rms


def spinner():
    """Short rounded spinner ahead of the cowling."""
    part = Part("Propeller/Spinner", "propeller_spinner", "Spinner")
    radius, dome, p, q = SPINNER
    stations = [dome * (1 - math.cos(math.pi / 2 * i / 20)) for i in range(21)]
    rows = [circle(max(s, 0.0), max(radius * (1 - (1 - s / dome) ** p) ** (1 / q), 0.002)) for s in stations]
    part.solid(rows + [circle(COWL_LIP * LENGTH - 0.02, radius)])
    return part


def edge(column, y):
    """Wing leading (2) or trailing (3) edge in metres aft of the spinner tip."""
    return lerp([(row[0], row[column - 1]) for row in PLANFORM], y)


LEG_X = 1.80  # leg pivot, from the solved ground contact and wheel cover
WHEEL = (0.637, 2.11, 0.315)  # stowed wheel centre x and s, and well radius; details.py checks the fit
TROUGH = (0.105, LEG_X + 0.08)  # half width and outer end of the leg trough


def well_half(y):
    """Half width of the wheel well and leg trough along the chord."""
    gap = y - WHEEL[0]
    wheel = math.sqrt(max(0.0, WHEEL[2] ** 2 - gap * gap))
    return max(wheel, TROUGH[0]) if gap > 0 else wheel


def section(y, side, low=0.0, high=1.0, count=16, well=None):
    """Closed ring round part of the wing section between two chord fractions.

    `well` is None, or whether the wheel well is open here; both keep the same point count.
    """
    lead, chord = edge(2, y), max(edge(3, y) - edge(2, y), 0.02)
    thick, camber, twist = lerp(THICKNESS, y), 0.02 + 0.01 * y / HALF_SPAN, math.radians(lerp(INCIDENCE, y))
    base = WING_ROOT[1] + DIHEDRAL * (max(y, 0.30) - WING_ROOT[0])  # flat across the belly

    def point(u, surface):
        half = 5 * thick * (0.2969 * math.sqrt(u) - 0.126 * u - 0.3516 * u * u + 0.2843 * u**3 - 0.1036 * u**4)
        mean = camber * (u / 0.15) * (2 - u / 0.15) if u < 0.15 else camber * (1 - u) / 0.85
        if surface == 0:  # roof of the wheel well
            surface, half = 1, max(half - 0.025 / chord, 0.0)
        return (side * y, ORIGIN_S - lead - chord * u, base + chord * (mean + surface * half - math.tan(twist) * u))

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
    in_well = lambda i: inner < (abs(rows[i][0][0]) + abs(rows[min(i + 1, len(rows) - 1)][0][0])) / 2 < outer
    panel.solid(rows, flip, lambda i, j: "Interior" if 52 <= j <= 65 and in_well(i) else ("SkinLower" if j >= 40 else None))
    parts.append(panel)
    tip = Part(f"Wing/{word}FoldingTip", "wing_hardware", "Skin")
    a, b = AILERON[1] + 0.004, 5.998
    tip.solid([section(a + (b - a) * math.sin(math.pi / 2 * i / 14), side) for i in range(15)], flip, lambda i, j: "SkinLower" if j >= 16 else None)
    crest = max(section(a, side), key=lambda p: p[2])
    tip.joints = [("door_0", crest, (0, -side, 0), math.pi / 2, 0.0, False)]  # hinge on the crest and upright angle ESTIMATE
    parts.append(tip)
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


# Tailplane span station, leading and trailing edge, metres. Photo sep13 at 79.1 px/m, both sides averaged, less 0.035 m
# for its height above the wing. Root chord 1.45 m agrees with TTT 8; the ONI plan has the trailing edge 0.1 to 0.2 m too far forward.
TAIL = [(0.30, 6.72, 8.17), (0.90, 6.915, 8.10), (1.50, 7.11, 8.02), (1.85, 7.235, 7.975), (2.10, 7.355, 7.915), (2.21, 7.43, 7.845),
        (2.28, 7.50, 7.775), (2.315, 7.58, 7.73), (2.33, 7.65, 7.68)]
ELEVATOR = 7.78  # hinge station, a faint line in sep13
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
    hinge = ELEVATOR
    fixed, moving = Part(f"Tail/{word}Tailplane", "cabin_exterior", "Skin"), Part(f"Tail/{word}Elevator", "elevator", "Skin")
    rows_fixed, rows_moving = [], []
    for i in range(25):
        y = 0.05 + 2.28 * math.sin(math.pi / 2 * i / 24)
        lead, trail = (lerp([(r[0], r[k]) for r in TAIL], y) for k in (1, 2))
        place = lambda s, d, y=y: (side * y, ORIGIN_S - s, TAIL_Z + d)
        rows_fixed.append(slab(place, lead, trail, 0.09, lead, min(hinge, trail)))
        if y > 0.16 and trail > hinge + 0.008:
            rows_moving.append(slab(place, lead, trail, 0.09, hinge + 0.006, trail))
    under = lambda i, j: "SkinLower" if j >= 12 else None
    fixed.solid(rows_fixed, flip, under)
    moving.solid(rows_moving, flip, under)
    ends = (rows_moving[0], rows_moving[-1])
    moving.hinge = tuple((r[0][0], ORIGIN_S - hinge, TAIL_Z) for r in ends)
    return [fixed, moving]


# Rudder trailing edge as height and station, photo langley scaled from 9.131 to 9.05 m; the ONI outline is 50 mm fuller at the top.
RUDDER_EDGE = [(0.35, 8.822), (0.52, 8.801), (0.64, 8.775), (0.66, 8.735), (0.954, 8.652), (1.217, 8.574), (1.357, 8.530), (1.495, 8.474), (1.626, 8.389),
               (1.70, 8.310), (1.75, 8.215)]


def fin_outline():
    """Highest point, then height to station tables of the leading and trailing edges."""
    rows = [(r[0] * LENGTH, r[1] * LENGTH) for r in SIDE if FIN[0] <= r[0] <= FIN[1]]
    peak = max(rows, key=lambda r: r[1])
    back = [r for r in RUDDER_EDGE if r[0] < peak[1]] + [(peak[1], peak[0])]
    return peak, sorted(r[::-1] for r in rows if r[0] <= peak[0]), back


def fin():
    """Fixed fin and rudder from the ONI side outline above the hull."""
    peak, front, back = fin_outline()
    hinge, horn, step = 8.12, 7.98, 1.45  # photo solve times 9.05 / 9.131: hinge, horn balance front and its foot
    fixed, moving = Part("Tail/Fin", "cabin_exterior", "Skin"), Part("Tail/Rudder", "rudder", "Skin")
    fixed_rows, moving_rows = [], []
    levels = sorted([0.30 + (peak[1] - 0.012 - 0.30) * i / 24 for i in range(25)] + [step - 2e-5, step + 2e-5, 0.358])
    for z in levels:
        cut = horn if z > step else hinge
        lead, trail = lerp(front, z), lerp(back, z)
        place = lambda s, d, z=z: (d, ORIGIN_S - s, z)
        fixed_rows.append(slab(place, lead, trail, 0.08, lead, max(lead + 0.01, min(cut - (0.018 if z > step else 0.0), trail))))  # open gap ahead of the horn
        if z > 0.355:
            moving_rows.append(slab(place, lead, trail, 0.08, max(lead + 0.012, cut + 0.006), trail))
    last = len(fixed_rows[0]) - 2
    fixed.solid(fixed_rows, True, lambda i, j: "Dark" if j == last else None)
    moving.solid(moving_rows, True)
    moving.hinge = tuple((0.0, ORIGIN_S - hinge, r[0][2]) for r in (moving_rows[0], moving_rows[-1]))
    # langley and gpn: the gap ahead of the horn is dark against a bright sky, so something closes it; the web's depth is an ESTIMATE
    web, tops = Part("Tail/HornGapWeb", "cabin_exterior", "Dark"), [z for z in levels if z > step + 1e-4]
    box = lambda z, half: [(x, ORIGIN_S - s, z) for x, s in ((half, horn - 0.024), (half, horn + 0.005), (-half, horn + 0.005), (-half, horn - 0.024), (half, horn - 0.024))]
    web.solid([box(z, 0.006) for z in tops if lerp(back, z) > horn + 0.02 and lerp(front, z) < horn - 0.05])
    return [fixed, moving, web]


def build():
    """Every exterior part."""
    import canopy
    import cockpit
    import details
    import fillet
    import nose
    import skin_lines

    skins = skin_lines.engrave(fuselage() + nose.build() + wing(1) + wing(-1) + tailplane(1) + tailplane(-1) + fin())
    return (skins + [fillet.build(1), fillet.build(-1)] + canopy.build() + cockpit.build() + details.build() + skin_lines.build())
