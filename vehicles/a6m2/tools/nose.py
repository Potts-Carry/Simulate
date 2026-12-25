"""Cowling, engine, cowl flaps, oil cooler, intake and exhausts of the A6M2.

Stations and angles are pixels of langley, sep2 and sep4 placed on the hull surface; the views agree within 20 mm.
Angles run from the top of the cowling. ESTIMATE marks values that no source states.
"""
import math

from details import slab, tube, world
from shape import BOTTOM, COWL_LIP, FLAP_HINGE, FLAP_TAIL, LENGTH, ORIGIN_S, TOP, WIDTH, Part, circle, lerp

LIP = COWL_LIP * LENGTH
OPENING = 0.400  # photo ground4: 0.39 to 0.40 across and down
LIP_DEPTH = 0.24  # photos sep13 and langley: the nose is full width 0.19 to 0.29 behind the lip
FLAP_JOINTS = (20.0, 53.5, 81.0, 103.0, 121.0)  # degrees, photos langley and sep2
FLAP_OPEN = 40.0  # degrees, photo langley: 28 at the lowest flap to 48 at the highest; drawn at rest, no loader channel moves them
SEAM = 98.5  # degrees, side joint of the cowling panels
BUMPS = (0.72, 0.90, 1.11)  # photo sep2 and langley, starboard side; ground4 shows none to port
TROUGH = ((0.59, 0.200), (0.74, 0.185), (0.87, 0.160), (1.05, 0.140), (1.23, 0.125))  # s and x of the gun trough, photos


def skin(s, degrees, shrink=0.0, keel=0.075):
    """A point of the cowling surface; the intake duct below it is a separate part."""
    f, a = s / LENGTH, math.radians(degrees)
    top, bottom, half = lerp(TOP, f) - shrink, lerp(BOTTOM, f) + keel + shrink, lerp(WIDTH, f) * LENGTH - shrink
    return (half * math.sin(a), ORIGIN_S - s, (top + bottom) / 2 + (top - bottom) / 2 * math.cos(a))


ANGLES = sorted({-180 + 7.5 * i for i in range(49)} | {k * a for k in (1, -1) for a in (161.6, 162.4)} | {k * a for k in (1, -1) for a in (9, 11, 12, 13, 14, 16, 17, 18, 19, 20, 21, 24)})


def groove(x, s):
    """Depth of the gun troughs in the top of the cowling."""
    depth = min(1.0, max(0.0, (s - 0.60) / 0.12))
    gap = abs(abs(x) - lerp(TROUGH, s)) / 0.030
    return 0.030 * depth * math.sqrt(max(0.0, 1 - gap * gap))


def cowl():
    """Hollow cowling with a rounded lip, gun troughs and a dark inside."""
    part = Part("Cowling/Cowl", "nose_cowling", "Cowl")
    ring = lambda s, d=0.0: [skin(s, a, d) for a in ANGLES]
    grooved = lambda s: [(x, y, z - (groove(x, s) if z > 0 else 0)) for x, y, z in ring(s)]
    round_ = lambda s, r: [(r * math.sin(math.radians(a)), ORIGIN_S - s, r * math.cos(math.radians(a))) for a in ANGLES]
    rows = [round_(LIP + 0.30, OPENING + 0.09), round_(LIP + 0.14, OPENING + 0.02), round_(LIP + 0.05, OPENING), round_(LIP + 0.012, OPENING + 0.002)]
    dark = 2
    full = LIP + LIP_DEPTH
    for i in range(15):  # a quarter ellipse from the lip to the full section
        a = math.pi / 2 * i / 15
        s, t = LIP + LIP_DEPTH * (1 - math.cos(a)), math.sin(a)
        rows.append([(p[0] + (q[0] - p[0]) * t, ORIGIN_S - s, p[2] + (q[2] - p[2]) * t - (groove(q[0], s) if q[2] > 0 else 0))
                     for p, q in zip(round_(s, OPENING + 0.012), ring(full))])
    for k, row in enumerate(rows):  # the lip is cut away over the chin intake
        if ORIGIN_S - row[0][1] < LIP + 0.13:
            rows[k] = [(x, y, max(z, -0.352)) if abs(x) < 0.127 and z < 0 else (x, y, z) for x, y, z in row]
    rows += [grooved(full + (FLAP_HINGE - full) * i / 14) for i in range(15)]
    last = len(rows) - 1
    rows += [ring(FLAP_HINGE - 0.002, 0.045), ring(1.0, 0.045)]
    in_mouth = lambda i, j: i > 3 and all(abs(p[0]) < 0.129 and p[2] < 0 and ORIGIN_S - p[1] < LIP + 0.45 for p in (rows[i][j], rows[i + 1][j + 1]))
    lower = lambda j: abs(ANGLES[j] + ANGLES[j + 1]) / 2 > 127
    part.grid(rows + [rows[0]], zone=lambda i, j: "Dark" if i < dark or i >= last or in_mouth(i, j) else ("CowlLower" if lower(j) else None))
    return part


def finned(part, start, end, radius, fins):
    """A barrel with cooling fins as one turned solid."""
    axis = [b - a for a, b in zip(start, end)]
    size = math.sqrt(sum(c * c for c in axis))
    w = [c / size for c in axis]
    u, v = (0.0, 1.0, 0.0), (w[2], 0.0, -w[0])  # the cylinders stand square to the propeller axis
    rows, count = [], 20
    profile = [(0.0, radius * 0.72)]
    for i in range(fins):
        a, b = (i + 0.25) / fins, (i + 0.75) / fins
        profile += [(a, radius * 0.72), (a + 0.02 / fins, radius), (b, radius), (b + 0.02 / fins, radius * 0.72)]
    for t, r in profile + [(1.0, radius * 0.72)]:
        rows.append([tuple(p + d * t + r * (math.cos(q) * g + math.sin(q) * h) for p, d, g, h in zip(start, axis, u, v))
                     for q in (2 * math.pi * (i % count) / count for i in range(count + 1))])
    part.solid(rows)


def engine():
    """Sakae 12: two rows of seven cylinders, 1.150 m across. Fore and aft places are ESTIMATES."""
    case, barrels = Part("Cowling/EngineCase", "nose_cowling", "Engine"), Part("Cowling/EngineCylinders", "nose_cowling", "Engine")
    case.solid([circle(LIP - 0.01, 0.10), circle(LIP + 0.02, 0.155), circle(LIP + 0.10, 0.19), circle(LIP + 0.16, 0.235), circle(LIP + 0.18, 0.245), circle(LIP + 0.52, 0.245)])
    rods, baffle = Part("Cowling/EnginePushrods", "nose_cowling", "Engine"), Part("Cowling/EngineBaffle", "nose_cowling", "Dark")
    for row, s in enumerate((LIP + 0.25, LIP + 0.43)):
        for k in range(7):
            a = 2 * math.pi * (k + row / 2) / 7
            out = lambda r, d=0.0, ds=0.0: world(r * math.sin(a) + d * math.cos(a), s + ds, r * math.cos(a) - d * math.sin(a))
            finned(barrels, out(0.235), out(0.44), 0.094, 9)
            finned(barrels, out(0.43), out(0.555), 0.104, 5)
            if row == 0:
                for d in (-0.052, 0.052):
                    tube(rods, out(0.215, d * 0.7, -0.075), out(0.50, d * 1.15, -0.112), 0.011, count=8)
                    tube(rods, out(0.485, d * 1.15, -0.112), out(0.535, d * 1.15, -0.095), 0.026, 0.022, count=10)
    baffle.solid([circle(LIP + 0.53, 0.52), circle(LIP + 0.55, 0.52)])
    return [case, barrels, rods, baffle]


def flap_part(name, angles, material):
    """One hinged cowl flap swung out from its closed place."""
    part, chord, swing = Part(name, "cabin_exterior", material), FLAP_TAIL - FLAP_HINGE - 0.002, math.radians(FLAP_OPEN)

    def place(t, degrees, depth):
        at, close = skin(FLAP_HINGE + 0.002, degrees, 0.0, 0.0), skin(FLAP_HINGE + 0.002, degrees + 0.1, 0.0, 0.0)
        n = (at[2] - close[2], close[0] - at[0])
        size = math.hypot(*n)
        reach, lift = chord * t * math.cos(swing) + depth * math.sin(swing), chord * t * math.sin(swing) - depth * math.cos(swing)
        return (at[0] + n[0] / size * lift, at[1] - reach, at[2] + n[1] / size * lift)

    grid = lambda depth: [[place(t, a, depth) for a in angles] for t in (0.0, 0.33, 0.66, 1.0)]
    slab(part, grid(0.0), grid(0.006))
    middle = (angles[0] + angles[-1]) / 2
    at, close = skin(FLAP_HINGE + 0.002, middle, 0.0, 0.0), skin(FLAP_HINGE + 0.002, middle + 0.1, 0.0, 0.0)
    n = (at[2] - close[2], close[0] - at[0])
    size = math.hypot(*n)
    axis = (-n[1] / size, 0.0, n[0] / size)  # aft crossed with outward: positive turns open
    part.joints = [("door_1", at, axis, swing, 1.0, False)]
    return part


def flaps():
    """Four flaps a side, open as on the ground, and the fixed sheets between them."""
    out = []
    for side, word in ((1, "Right"), (-1, "Left")):
        for k, (a, b) in enumerate(zip(FLAP_JOINTS, FLAP_JOINTS[1:])):
            angles = [side * (a + 0.5 + (b - a - 1.0) * i / 6) for i in range(7)]
            out.append(flap_part(f"Cowling/{word}Flap{k + 1}", angles, "SkinLower" if a > 100 else "Skin"))
    for name, low, high, material in (("UpperPanel", -19.0, 19.0, "Skin"), ("LowerPanel", 122.0, 238.0, "SkinLower")):
        panel = Part(f"Cowling/{name}", "nose_cowling", material)
        angles, stations = [low + (high - low) * i / 18 for i in range(19)], (FLAP_HINGE + 0.001, 1.29, 1.36, FLAP_TAIL, 1.50)
        grid = lambda d: [[skin(s, a, d - 0.004, 0.0) for a in angles] for s in stations]
        slab(panel, grid(0.0), grid(0.008))
        out.append(panel)
    return out


def duct():
    """Chin intake and the duct under the cowling that carries it back to the cooler."""
    outer, dark = Part("Cowling/IntakeDuct", "nose_cowling", "CowlLower"), Part("Cowling/ChinIntake", "nose_cowling", "Dark")
    keel = ((LIP + 0.012, -0.500), (LIP + 0.03, -0.525), (0.65, -0.585), (0.72, -0.628), (0.79, -0.652), (0.92, -0.680), (1.05, -0.685), (FLAP_HINGE, -0.668))  # photo langley silhouette
    half = 0.128  # photo ground4

    def ring(s, low, roof, w):
        flat, corner = w - 0.035, 0.035
        path = [(w, roof)] + [(flat + corner * math.cos(a), low + corner - corner * math.sin(a)) for a in (math.pi / 2 * i / 6 for i in range(7))]
        path += [(x, z) for x, z in ((flat * (1 - i / 4), low) for i in range(1, 4))]
        path += [(-x, z) for x, z in reversed(path)]
        return [world(x, s, z) for x, z in path + path[:1]]

    mouth_roof, mouth_low = -0.362, keel[0][1] + 0.010
    rows = [ring(LIP + 0.10, mouth_low, mouth_roof, half - 0.010), ring(keel[0][0], mouth_low, mouth_roof, half - 0.010)]
    rows += [ring(s, z, -0.352 if s < 0.60 else max(-0.352 - (s - 0.60) * 1.3, -0.50), half + 0.03 * max(0.0, (s - 0.9) / 0.3)) for s, z in keel]
    outer.solid(rows, zone=lambda i, j: "Dark" if i < 1 else None)
    for i in range(len(outer.t) - 2 * (len(rows[0]) - 1), len(outer.t) - (len(rows[0]) - 1)):
        outer.zone[i] = "Dark"
    dark.solid([ring(LIP + 0.085, mouth_low + 0.001, mouth_roof - 0.001, half - 0.011), ring(LIP + 0.095, mouth_low + 0.001, mouth_roof - 0.001, half - 0.011)])
    return [outer, dark]


def fittings():
    """Oil cooler scoop, exhausts, gun fairings and the rocker bumps."""
    cooler, rows = Part("Cowling/OilCooler", "nose_cowling", "SkinLower"), []
    for s, drop, half in ((1.295, 0.768, 0.150), (1.36, 0.785, 0.165), (1.50, 0.785, 0.17), (1.65, 0.755, 0.16), (1.90, 0.695, 0.13), (2.15, 0.62, 0.06)):
        rows.append([world(half * math.cos(a), s, -0.50 - (drop - 0.50) * math.sin(a)) for a in (math.pi * i / 16 for i in range(17))])
        rows[-1].append(rows[-1][0])
    cooler.solid(rows)  # photo langley silhouette
    mouth = Part("Cowling/OilCoolerMouth", "nose_cowling", "Dark")
    lip = [world(0.137 * math.cos(a), 1.290, -0.515 - 0.235 * math.sin(a)) for a in (math.pi * i / 16 for i in range(17))]
    mouth.solid([lip + [lip[0]], [(x, y - 0.003, z) for x, y, z in lip + [lip[0]]]])
    out = [cooler, mouth]
    for side, word in ((1, "Right"), (-1, "Left")):
        pipe = Part(f"Cowling/{word}Exhaust", "nose_cowling", "Metal")
        a, b = world(side * 0.24, 1.18, -0.47), world(side * 0.29, 1.53, -0.575)  # photo
        tube(pipe, a, b, 0.052, count=20)
        bore = Part(f"Cowling/{word}ExhaustBore", "nose_cowling", "Dark")
        tube(bore, tuple(p + (q - p) * 0.9 for p, q in zip(a, b)), tuple(p + (q - p) * 1.004 for p, q in zip(a, b)), 0.045, count=20)
        fairing, port = Part(f"Guns/{word}MuzzleFairing", "nose_cowling", "Skin"), Part(f"Guns/{word}Muzzle77", "nose_cowling", "Dark")
        rows = []
        for s, r in ((1.49, 0.046), (1.55, 0.047), (1.62, 0.040), (1.68, 0.022), (1.72, 0.004)):  # place from sep2, size ESTIMATE
            base = skin(s, side * 12.5, 0.0, 0.0)
            rows.append([(base[0] + r * math.sin(a), base[1], base[2] - 0.012 + r * math.cos(a)) for a in (2 * math.pi * (i % 16) / 16 for i in range(17))])
        fairing.solid(rows)
        tube(port, tuple(c + d for c, d in zip(skin(1.49, side * 12.5, 0.0, 0.0), (0, 0.003, -0.010))), tuple(c + d for c, d in zip(skin(1.49, side * 12.5, 0.0, 0.0), (0, -0.01, -0.010))), 0.036)
        out += [pipe, bore, fairing, port]
    bumps = Part("Cowling/RightRockerBumps", "nose_cowling", "Cowl")
    for s in BUMPS:
        lump = lambda i, j, d: (lambda p, q: tuple(a + (b - a) * d for a, b in zip(p, q)))(
            skin(s + 0.040 * math.sin(math.radians(-90 + 22.5 * i)), 99.0 + 9.0 * (j / 5 - 1) * math.cos(math.radians(-90 + 22.5 * i)), 0.004),
            skin(s + 0.040 * math.sin(math.radians(-90 + 22.5 * i)), 99.0 + 9.0 * (j / 5 - 1) * math.cos(math.radians(-90 + 22.5 * i)), -0.012))  # 12 mm ESTIMATE
        height = lambda i, j: 0.25 + 0.75 * math.sqrt(max(0.0, 1 - (j / 5 - 1) ** 2)) * math.cos(math.radians(-90 + 22.5 * i))
        slab(bumps, [[lump(i, j, height(i, j)) for j in range(11)] for i in range(1, 8)], [[lump(i, j, -0.5) for j in range(11)] for i in range(1, 8)])
    return out + [bumps]


def build():
    """Every part ahead of the hull."""
    return [cowl()] + engine() + flaps() + duct() + fittings()
