"""Canopy, propeller, landing gear, guns, cooler and other exterior details of the A6M2.

Positions marked `photo` are rays through the cameras in design/photo_solution.json, on the
propeller axis. ESTIMATE marks values that no source states.
"""
import math

from shape import BOTTOM as HULL_BOTTOM
from shape import TOP as HULL_TOP
from shape import WIDTH as HULL_WIDTH
from shape import (FIREWALL, FLAP_LINE, LEG_X, LENGTH, ORIGIN_S, SIDE, TROUGH, WHEEL, Part, circle, edge, hull_height, hull_ring, lerp,
                   section, well_half)

RAIL_X = 0.34  # photo: hood sill half width 0.33 to 0.36
FRAMES = (2.70, 3.09, 3.48, 3.86, 4.23, 4.50)  # photo: hoops along the sill, front to rear
SCREEN = (2.245, 2.51)  # photo: windscreen centre foot and side corner
REAR_FOOT = 4.62
HOOD_TRAVEL = 0.76
PROP_S, PROP_R = 0.37, 1.45  # plane from the photo solve; radius from a secondary 2.90 m diameter
AXLE = (1.86, 1.97, -1.45)  # photo: tyre contact and wheel cover boss
TYRE_R, TYRE_W = 0.30, 0.175  # TTT 8, 600 by 175 mm
PIVOT = (LEG_X, 2.11, -0.32)  # photo langley: the leg rakes forward about 7 degrees; height ESTIMATE
TOPS = [(r[0] * LENGTH, r[1] * LENGTH) for r in SIDE if SCREEN[0] <= r[0] * LENGTH <= REAR_FOOT and not 4.18 < r[0] * LENGTH < 4.36]


def world(x, s, z):
    """A point from x, distance aft of the spinner tip, and height."""
    return (x, ORIGIN_S - s, z)


def box(part, lows, highs):
    """An axis-aligned block between two (x, s, z) corners."""
    (a, c, e), (b, d, f) = lows, highs
    ring = lambda s: [world(x, s, z) for x, z in ((a, e), (a, f), (b, f), (b, e), (a, e))]
    part.solid([ring(c), ring(d)])


def tube(part, start, end, radius, end_radius=None, count=14):
    """A closed round bar between two world points."""
    axis = [b - a for a, b in zip(start, end)]
    size = math.sqrt(sum(c * c for c in axis))
    w = [c / size for c in axis]
    seed = (1, 0, 0) if abs(w[0]) < 0.8 else (0, 1, 0)
    u = [w[1] * seed[2] - w[2] * seed[1], w[2] * seed[0] - w[0] * seed[2], w[0] * seed[1] - w[1] * seed[0]]
    size = math.sqrt(sum(c * c for c in u))
    u = [c / size for c in u]
    v = [w[1] * u[2] - w[2] * u[1], w[2] * u[0] - w[0] * u[2], w[0] * u[1] - w[1] * u[0]]
    rows = []
    for centre, r in ((start, radius), (end, radius if end_radius is None else end_radius)):
        angles = [2 * math.pi * (i % count) / count for i in range(count + 1)]
        rows.append([tuple(c + r * (math.cos(a) * p + math.sin(a) * q) for c, p, q in zip(centre, u, v)) for a in angles])
    part.solid(rows, True)


def arch(s, grow=0.0, count=24, scale=1.0):
    """Points over the canopy from the right sill to the left one."""
    sill = hull_height(RAIL_X, s) - 0.015
    top = max(lerp(TOPS, s) * scale + grow, sill + 0.03)
    narrow = min(1.0, max(0.12, (REAR_FOOT + 0.05 - s) / 0.6)) if s > REAR_FOOT - 0.55 else 1.0
    out = []
    for i in range(count + 1):
        a = math.pi * i / count
        c, n = math.cos(a), math.sin(a)
        out.append(world((RAIL_X * narrow + grow) * math.copysign(abs(c) ** 0.72, c), s, sill + (top - sill) * abs(n) ** 0.80))
    return out


def slab(part, outer, inner):
    """A closed sheet between two matching point grids."""
    rows, first = [list(o) + list(reversed(i)) + [o[0]] for o, i in zip(outer, inner)], len(part.t)
    part.grid(rows)
    last = len(part.v) - len(rows[0])
    for base, flip in ((last - (len(rows) - 1) * len(rows[0]), True), (last, False)):  # strips, since a fan would fill the arch
        n = len(outer[0])
        for j in range(n - 1):
            a, b, c, d = base + j, base + j + 1, base + 2 * n - 2 - j, base + 2 * n - 1 - j
            part.t += [(c, b, a), (d, c, a)] if not flip else [(a, b, c), (a, c, d)]
    volume = 0.0
    for t in part.t[first:]:
        a, b, c = (part.v[i] for i in t)
        volume += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    if volume < 0:  # the sheet may run either way round the aircraft; keep its faces outward
        part.t[first:] = [t[::-1] for t in part.t[first:]]


def hoop(part, s, grow, width=0.028):
    """One canopy frame."""
    slab(part, [arch(s - width / 2, grow), arch(s + width / 2, grow)], [arch(s - width / 2, grow - 0.014), arch(s + width / 2, grow - 0.014)])


def stringer(part, start, end, index, grow):
    """A lengthwise frame along one arch point."""
    for side in (index, 24 - index):
        stations = [start + (end - start) * i / 8 for i in range(9)]
        pick = lambda s, g: [arch(s, g)[side + k] for k in ((-1, 0) if side else (0, 1))]
        mid = lambda s, g: (lambda a, b: [tuple(p + (q - p) * t for p, q in zip(a, b)) for t in (0.3, 0.7)])(*pick(s, g))
        slab(part, [mid(s, grow) for s in stations], [mid(s, grow - 0.014) for s in stations])


def canopy():
    """Windscreen, sliding hood and fixed rear section, each with separate panes and frames."""
    out = []
    slide = [("canopy_hatch", (0, 0, 0), (0, -1, 0), HOOD_TRAVEL, 0.0, True)]
    groups = (("Hood", FRAMES[0:3], 0.012, slide), ("Rear", FRAMES[2:6] + (REAR_FOOT,), 0.0, []))
    for name, stations, grow, joints in groups:
        frame = Part(f"Canopy/{name}Frames", "cabin_exterior", "Frame")
        frame.joints = list(joints)
        for k, s in enumerate(stations[:-1] if name == "Rear" else stations):
            inset = 0.016 if name == "Hood" and k in (0, 2) else 0.0
            hoop(frame, s + (inset if k == 0 else -inset), grow)
        for index in (1, 6):
            stringer(frame, stations[0], stations[-1] - 0.05, index, grow)
        out.append(frame)
        for k, (a, b) in enumerate(zip(stations, stations[1:])):
            for label, low, high in (("Right", 1, 6), ("Top", 6, 18), ("Left", 18, 23)):
                pane = Part(f"Canopy/{name}{label}Pane{k + 1}", "cabin_glass", "Glass")
                pane.joints = list(joints)
                pane.grid([arch(a + (b - a) * i / 6, grow - 0.006)[low : high + 1] for i in range(7)])
                out.append(pane)
    screen = Part("Canopy/ScreenFrames", "cabin_exterior", "Frame")
    hoop(screen, FRAMES[0] - 0.02, 0.0)
    top = max(p[2] for p in arch(FRAMES[0] - 0.03))
    foot, corner = hull_height(0.13, SCREEN[0]), hull_height(RAIL_X, SCREEN[1])
    for side in (1, -1):
        low, high = world(side * 0.14, SCREEN[0], foot), world(side * 0.12, FRAMES[0] - 0.05, top - 0.02)
        rear, base = world(side * 0.30, FRAMES[0] - 0.03, 0.56 * top + 0.44 * corner), world(side * RAIL_X, SCREEN[1], corner)
        sill = world(side * RAIL_X, FRAMES[0] - 0.03, hull_height(RAIL_X, FRAMES[0]))
        for a, b in ((low, high), (low, base), (high, rear), (base, rear), (base, sill)):
            tube(screen, a, b, 0.010, count=8)
        for label, corners in (("Side", (low, base, rear, high)), ("Quarter", (base, sill, rear))):
            pane = Part(f"Canopy/Screen{label}{'Right' if side > 0 else 'Left'}", "cabin_glass", "Glass")
            pane.v, pane.t = list(corners), [(0, i, i + 1) for i in range(1, len(corners) - 1)]
            out.append(pane)
    front = Part("Canopy/ScreenFlat", "cabin_glass", "Glass")
    front.v = [world(-0.14, SCREEN[0], foot), world(0.14, SCREEN[0], foot), world(0.12, FRAMES[0] - 0.05, top - 0.02), world(-0.12, FRAMES[0] - 0.05, top - 0.02)]
    front.t = [(0, 1, 2), (0, 2, 3)]
    mast = Part("Canopy/AerialMast", "cabin_exterior", "Frame")
    tube(mast, world(0, 4.30, 0.60), world(0, 4.25, 1.10), 0.022, 0.016)  # photo
    return out + [screen, front, mast]


def propeller():
    """Three metal blades. Chord and twist are ESTIMATES from the photographs."""
    blades = Part("Propeller/Blades", "propeller_blades", "Blade")
    shape = ((0.14, 0.09, 0.075), (0.30, 0.14, 0.055), (0.55, 0.20, 0.030), (0.85, 0.225, 0.020), (1.15, 0.205, 0.014),
             (1.32, 0.155, 0.011), (1.42, 0.085, 0.008), (PROP_R, 0.02, 0.005))
    pitch = 0.75 * PROP_R * math.tan(math.radians(29))
    for k in range(3):
        spin, rows = 2 * math.pi * k / 3, []
        for r, chord, thick in shape:
            twist, ring = math.atan2(pitch, r), []
            for i in range(15):
                a = 2 * math.pi * (i % 14) / 14
                p, q = chord / 2 * math.cos(a), thick / 2 * math.sin(a)
                across, along = p * math.cos(twist) - q * math.sin(twist), p * math.sin(twist) + q * math.cos(twist)
                ring.append(world(r * math.sin(spin) + across * math.cos(spin), PROP_S - along, r * math.cos(spin) - across * math.sin(spin)))
            rows.append(ring)
        blades.solid(rows, True)
    return [blades]


def wheel_ring(x, s, z, r, w):
    """Rows of a tyre section swept round its axle."""
    profile = [(r * 0.55, -w * 0.36), (r * 0.86, -w * 0.5), (r * 0.97, -w * 0.3), (r, 0), (r * 0.97, w * 0.3), (r * 0.86, w * 0.5), (r * 0.55, w * 0.36), (r * 0.55, -w * 0.36)]
    return [[world(x + d, s + q * math.sin(a), z + q * math.cos(a)) for q, d in profile] for a in (2 * math.pi * (i % 32) / 32 for i in range(33))]


def cross(a, b):
    """Vector product."""
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def turn(point, origin, axis, angle):
    """Rotates a point about a unit axis."""
    p = [a - b for a, b in zip(point, origin)]
    c, s, k = math.cos(angle), math.sin(angle), sum(a * b for a, b in zip(p, axis))
    return tuple(o + a * c + b * s + d * k * (1 - c) for o, a, b, d in zip(origin, p, cross(axis, p), axis))


def under(x, s):
    """Height of the lowest outer skin, wing or belly, at a point of the right-hand side."""
    ring = section(x, 1, count=60)[60:-1]
    y, height = ORIGIN_S - s, 9.0
    for a, b in zip(ring, ring[1:]):
        if b[1] <= y <= a[1]:
            height = a[2] + (b[2] - a[2]) * (a[1] - y) / max(a[1] - b[1], 1e-9)
    f = s / LENGTH
    top, bottom, half = lerp(HULL_TOP, f), lerp(HULL_BOTTOM, f), lerp(HULL_WIDTH, f) * LENGTH
    if x < half:
        height = min(height, (top + bottom) / 2 - (top - bottom) / 2 * math.sqrt(1 - (x / half) ** 2))
    return height


def stowage():
    """Swing axis, angle and stowed wheel centre that lay the leg along the skin."""
    down = (AXLE[0] - PIVOT[0], PIVOT[1] - AXLE[1], AXLE[2] - PIVOT[2])
    reach = math.sqrt(sum(c * c for c in down))
    x = WHEEL[0]
    for _ in range(12):
        z = under(x, WHEEL[1]) + 0.120
        x = PIVOT[0] - math.sqrt(reach**2 - (z - PIVOT[2]) ** 2 - (WHEEL[1] - PIVOT[1]) ** 2)
    up = (x - PIVOT[0], PIVOT[1] - WHEEL[1], z - PIVOT[2])
    axis = cross(down, up)
    size = math.sqrt(sum(c * c for c in axis))
    angle = math.acos(sum(a * b for a, b in zip(down, up)) / reach**2)
    return tuple(c / size for c in axis), angle, (x, WHEEL[1], z)


def cover(part, xs, half, place):
    """A sheet that closes flush with the skin, then moved by `place`."""
    grid = lambda d: [[place(world(x, WHEEL[1] + half(x) * (2 * j / 10 - 1), under(x, WHEEL[1] + half(x) * (2 * j / 10 - 1)) + d)) for j in range(11)] for x in xs]
    slab(part, grid(0.0), grid(0.007))


def main_gear(side):
    """Leg, wheel, covers and inner door for one side; all swing inboard on gear_position."""
    word, out = ("Right" if side > 0 else "Left"), []
    pivot, (axis, angle, _) = world(*PIVOT), stowage()
    make = lambda name, material: out.append(Part(f"Gear/{word}{name}", "cabin_exterior", material)) or out[-1]
    x, s, z = AXLE
    knee = tuple(a + (b - a) * 0.68 for a, b in zip(PIVOT, (x - 0.13, s, z)))
    leg = make("Leg", "Metal")
    tube(leg, pivot, world(*knee), 0.048)
    tube(leg, world(*knee), world(x - 0.13, s, z), 0.034)
    tube(leg, world(x - 0.13, s, z), world(x + 0.05, s, z), 0.030)
    tyre, hub = make("Tyre", "Rubber"), make("Hub", "Metal")
    tyre.grid(wheel_ring(x, s, z, TYRE_R, TYRE_W))
    tube(hub, world(x - 0.05, s, z), world(x + 0.05, s, z), TYRE_R * 0.56, count=28)
    lowered = lambda p: turn(p, pivot, axis, -angle)
    split, top = WHEEL[0] - 0.18, WHEEL[0] + WHEEL[2] - 0.02  # flat lower edge of the wheel cover: photo langley
    span = lambda a, b, n: [a + (b - a) * i / n for i in range(n + 1)]
    cover(make("WheelCover", "SkinLower"), span(split, top, 24), lambda x: well_half(x) - 0.006, lowered)
    cover(make("LegCover", "SkinLower"), span(top + 0.006, TROUGH[1] - 0.006, 12), lambda x: TROUGH[0] - 0.006, lowered)
    for part in out:
        part.joints = [("gear_position", pivot, axis, -angle, 1.0, False)]
    door = Part(f"Gear/{word}InnerDoor", "cabin_exterior", "SkinLower")
    inner = WHEEL[0] - WHEEL[2] + 0.006
    hinge, open_angle = world(inner, WHEEL[1], under(inner, WHEEL[1])), math.radians(85)
    cover(door, span(inner, split - 0.006, 12), lambda x: max(well_half(x) - 0.006, 0.004), lambda p: turn(p, hinge, (0, 1, 0), open_angle))
    door.joints = [("gear_position", hinge, (0, 1, 0), open_angle, 1.0, False)]
    out.append(door)
    if side < 0:  # mirror the right-hand gear
        for part in out:
            part.v, part.t = [(-a, b, c) for a, b, c in part.v], [t[::-1] for t in part.t]
            part.joints = [(name, (-o[0], o[1], o[2]), (a[0], -a[1], -a[2]), rate, rest, slides) for name, o, a, rate, rest, slides in part.joints]
    return out


def tail_gear():
    """Retracting tail wheel and the arrestor hook."""
    pivot = world(0, 8.25, -0.08)
    fork, tyre = Part("Gear/TailFork", "cabin_exterior", "Metal"), Part("Gear/TailTyre", "cabin_exterior", "Rubber")
    tube(fork, pivot, world(0.05, 8.66, -0.36), 0.026)
    tube(fork, world(-0.05, 8.66, -0.36), world(0.055, 8.66, -0.36), 0.018)
    tyre.grid(wheel_ring(0, 8.66, -0.36, 0.076, 0.07))  # TTT 8: about 6 in solid tyre
    for part in (fork, tyre):
        part.joints = [("gear_position", pivot, (1, 0, 0), math.radians(38), 1.0, False)]
    hook = Part("Gear/ArrestorHook", "cabin_exterior", "Metal")  # photo tip; no loader channel lowers it yet
    tube(hook, world(0, 7.05, -0.315), world(0, 7.93, -0.215), 0.016)
    tube(hook, world(0, 7.93, -0.215), world(0, 7.99, -0.26), 0.022, 0.012)
    return [fork, tyre, hook]


def cowl_flaps():
    """Separate flaps round the cowling exit, open at the bottom. Their number is an ESTIMATE."""
    out = []
    for k in range(10):
        part = Part(f"Cowling/Flap{k + 1}", "nose_cowling", "SkinLower" if k in (0, 9) else "Skin")  # no loader channel opens them yet
        first = -20 + k * 4
        rows = [FLAP_LINE + 0.0005 + (FIREWALL - 0.004 - FLAP_LINE) * i / 3 for i in range(4)]
        pick = lambda f, d: [hull_ring(f, shrink=d)[(first + j) % 48] for j in range(5)]
        slab(part, [pick(f, 0.0) for f in rows], [pick(f, 0.010) for f in rows])
        out.append(part)
    panel = Part("Cowling/LowerPanel", "nose_cowling", "SkinLower")  # fixed skin behind the oil cooler
    rows = [FLAP_LINE + 0.0005 + (FIREWALL + 0.002 - FLAP_LINE) * i / 3 for i in range(4)]
    pick = lambda f, d: hull_ring(f, shrink=d)[20:29]
    slab(panel, [pick(f, 0.012) for f in rows], [pick(f, 0.020) for f in rows])
    return out + [panel]


def fittings():
    """Oil cooler, intake, exhausts, guns and pitot tube."""
    cooler = Part("Cowling/OilCooler", "nose_cowling", "SkinLower")
    rows = []
    for s, drop, half in ((1.29, 0.77, 0.165), (1.45, 0.785, 0.17), (1.65, 0.76, 0.16), (1.90, 0.70, 0.13), (2.15, 0.62, 0.06)):
        rows.append([world(half * math.cos(a), s, -0.50 - (drop - 0.50) * math.sin(a)) for a in (math.pi * i / 16 for i in range(17))])
        rows[-1].append(rows[-1][0])
    cooler.solid(rows)  # photo: intake at 1.29 m, z from -0.53 to -0.77
    mouth = Part("Cowling/OilCoolerMouth", "nose_cowling", "Dark")
    lip = [world(0.148 * math.cos(a), 1.286, -0.515 - 0.235 * math.sin(a)) for a in (math.pi * i / 16 for i in range(17))]
    mouth.solid([lip + [lip[0]], [(x, y - 0.003, z) for x, y, z in lip + [lip[0]]]])
    intake = Part("Cowling/ChinIntake", "nose_cowling", "Dark")
    box(intake, (-0.10, 0.535, -0.47), (0.10, 0.60, -0.36))  # photo centre; size ESTIMATE
    out = [cooler, mouth, intake]
    for side in (1, -1):
        word = "Right" if side > 0 else "Left"
        pipe = Part(f"Cowling/{word}Exhaust", "nose_cowling", "Dark")
        tube(pipe, world(side * 0.24, 1.18, -0.47), world(side * 0.29, 1.53, -0.575), 0.050)  # photo
        trough = Part(f"Guns/{word}Trough77", "nose_cowling", "Dark")
        for i in range(8):
            a, b = 0.95 + 0.085 * i, 0.95 + 0.085 * (i + 1)
            tube(trough, world(side * 0.17, a, hull_height(0.17, a) - 0.008), world(side * 0.17, b, hull_height(0.17, b) - 0.008), 0.016, count=8)
        gun = Part(f"Guns/{word}Cannon20", "wing_hardware", "Dark")  # x from the ONI front view; length ESTIMATE
        nose = section(1.96, side)[16]
        tube(gun, (nose[0], nose[1] - 0.10, nose[2]), (nose[0], nose[1] + 0.13, nose[2]), 0.021)
        out += [pipe, trough, gun]
    pitot = Part("Wing/Pitot", "wing_hardware", "Metal")
    nose = section(4.75, -1)[16]
    tube(pitot, (nose[0], nose[1] - 0.05, nose[2]), (nose[0], nose[1] + 0.42, nose[2]), 0.013, 0.009)  # ONI plan
    return out + [pitot]


def build():
    """Every detail part."""
    return canopy() + propeller() + main_gear(1) + main_gear(-1) + tail_gear() + cowl_flaps() + fittings()
