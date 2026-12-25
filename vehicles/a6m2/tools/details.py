"""Propeller, landing gear, guns and the mesh helpers of the A6M2; nose.py and canopy.py hold the rest.

Positions marked `photo` are rays through the cameras in design/photo_solution.json, on the
propeller axis. ESTIMATE marks values that no source states.
"""
import math

from shape import BOTTOM as HULL_BOTTOM
from shape import TOP as HULL_TOP
from shape import WIDTH as HULL_WIDTH
from shape import LEG_X, LENGTH, ORIGIN_S, TROUGH, WHEEL, Part, lerp, section, well_half

HOOD_TRAVEL = 0.76
PROP_S, PROP_R = 0.37, 1.45  # plane from the photo solve; radius from the 9.52 ft diameter in taic-1
AXLE = (1.86, 1.97, -1.45)  # photo: tyre contact and wheel cover boss, langley and gpn
TYRE_R, TYRE_W = 0.30, 0.175  # TTT 8, 600 by 175 mm
PIVOT = (LEG_X, 2.11, -0.290)  # photo langley: the leg rakes forward about 7 degrees; height ESTIMATE, set by the stowed wheel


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


def propeller():
    """Three metal blades. Chord from 0.45 m out is fitted to the Langley photograph, see design/sumitomo_hamilton_3b.json; twist, thickness and the root are ESTIMATES."""
    blades = Part("Propeller/Blades", "propeller_blades", "Blade")
    shape = ((0.14, 0.09, 0.075), (0.30, 0.12, 0.055), (0.45, 0.140, 0.040), (0.65, 0.166, 0.026), (0.85, 0.188, 0.020),
             (1.0875, 0.165, 0.015), (1.25, 0.126, 0.012), (1.36, 0.086, 0.010), (1.43, 0.050, 0.007), (PROP_R, 0.012, 0.005))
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
    # Above 330 rev/min the loader draws this disc in place of the blades. It counts the blades by the name: "P38" in the path
    # means three, and any path it does not know means two. Nothing of the P-38 is used here.
    blur = Part("Propeller/DiscAsP38ThreeBlade", "propeller_disc", "Blade")
    turn = [2 * math.pi * (k % 48) / 48 for k in range(49)]
    blur.grid([[world(r * math.sin(a), PROP_S, r * math.cos(a)) for a in turn] for r in (0.10, PROP_R)])
    # The texture spans the unit disc. The blur's first blade lies along +u, and the blade drawn first points up.
    blur.uv = [(p[2] / PROP_R, -p[0] / PROP_R) for p in blur.v]
    return [blades, blur]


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
    make = lambda name, material, role="cabin_exterior": out.append(Part(f"Gear/{word}{name}", role, material)) or out[-1]
    x, s, z = AXLE
    knee = tuple(a + (b - a) * 0.68 for a, b in zip(PIVOT, (x - 0.13, s, z)))
    leg = make("Leg", "Metal")
    tube(leg, pivot, world(*knee), 0.048)
    tube(leg, world(*knee), world(x - 0.13, s, z), 0.034)
    tube(leg, world(x - 0.13, s, z), world(x + 0.05, s, z), 0.030)
    rolling = f"wheel_{word.lower()}"  # the loader spins this role about its own axle, then retracts it
    tyre, hub = make("Tyre", "Rubber", rolling), make("Hub", "Metal", rolling)
    tyre.at = hub.at = world(x, s, z)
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
            if hasattr(part, "at"):
                part.at = (-part.at[0], *part.at[1:])
            part.joints = [(name, (-o[0], o[1], o[2]), (a[0], -a[1], -a[2]), rate, rest, slides) for name, o, a, rate, rest, slides in part.joints]
    return out


def tail_gear():
    """Retracting tail wheel in its canvas boot, and the arrestor hook. Stations are photo langley and gpn, scaled to 9.05 m."""
    pivot, axle = world(0, 8.20, -0.09), (8.592, -0.352)
    fork, tyre = Part("Gear/TailFork", "cabin_exterior", "Metal"), Part("Gear/TailTyre", "nose_wheel", "Rubber")  # the flight model lists the tail wheel as unit 0
    tube(fork, pivot, world(0.0, axle[0] - 0.10, axle[1] + 0.075), 0.034, 0.028)
    tube(fork, world(0.0, axle[0] - 0.05, -0.16), world(0.0, axle[0] - 0.06, axle[1] + 0.085), 0.018)
    for side in (1, -1):
        tube(fork, world(side * 0.02, axle[0] - 0.12, axle[1] + 0.085), world(side * 0.048, *axle), 0.013)
    tube(fork, world(-0.055, *axle), world(0.055, *axle), 0.014)
    tyre.grid(wheel_ring(0, *axle, 0.076, 0.07))  # TTT 8: about 6 in solid tyre
    tyre.at = world(0, *axle)
    boot, rows = Part("Gear/TailBoot", "cabin_exterior", "Canvas"), []
    for s, low, half in ((8.19, -0.150, 0.045), (8.28, -0.180, 0.060), (8.40, -0.200, 0.062), (8.51, -0.216, 0.055), (8.60, -0.150, 0.050), (8.69, -0.055, 0.030)):
        rows.append([world(half * math.cos(a), s, -0.03 + (low + 0.03) * max(0.0, math.sin(a)) + (0.02 if math.sin(a) < 0 else 0.0)) for a in (2 * math.pi * (i % 20) / 20 for i in range(21))])
    boot.solid(rows)  # widths ESTIMATE
    for part in (fork, tyre, boot):  # photos sep4 and sep6: in flight the boot lies flush with the hull
        part.joints = [("gear_position", pivot, (1, 0, 0), math.radians(38), 1.0, False)]
    hook = Part("Gear/ArrestorHook", "cabin_exterior", "Metal")  # photo tip
    tube(hook, world(0, 7.05, -0.325), world(0, 7.93, -0.215), 0.016)
    tube(hook, world(0, 7.93, -0.215), world(0, 7.99, -0.26), 0.022, 0.012)
    hook.joints = [("door_7", world(0, 7.05, -0.325), (1, 0, 0), math.radians(50), 0.0, False)]  # lowered angle ESTIMATE
    return [fork, tyre, boot, hook]


def guns():
    """Wing cannons and the pitot tube."""
    out = []
    for side in (1, -1):
        gun = Part(f"Guns/{'Right' if side > 0 else 'Left'}Cannon20", "wing_hardware", "Dark")  # x from the ONI front view; the short barrel ends inside the wing, photos sep4 and langley show only its port
        nose = section(1.96, side)[16]
        tube(gun, (nose[0], nose[1] - 0.10, nose[2]), (nose[0], nose[1] + 0.006, nose[2]), 0.032)
        out.append(gun)
    pitot = Part("Wing/Pitot", "wing_hardware", "Metal")
    nose = section(4.75, -1)[16]
    tube(pitot, (nose[0], nose[1] - 0.05, nose[2]), (nose[0], nose[1] + 0.42, nose[2]), 0.013, 0.009)  # ONI plan
    return out + [pitot]


def build():
    """Every detail part."""
    return propeller() + main_gear(1) + main_gear(-1) + tail_gear() + guns()
