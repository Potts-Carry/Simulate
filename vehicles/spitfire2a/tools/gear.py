"""Landing gear: legs, wheels, covers and the castoring tail wheel, with the joints that move them.

The extended leg is solved from m04, m07 and m10. The swing is derived from it: the one turn about the pivot
that lays the leg in its slot and the wheel in its well. The covers are cut from the wing's own skin in the
stowed position, on the outline read in m08 and m09, and then swung down.

Every part keeps a plain exterior role, because the simulator hides its wheel roles once a leg is up and the
Spitfire's wheels stay in sight. The flight model therefore drives the rest through door channels:
2, 3 oleo compression (left, right) over STROKE; 4, 5 main wheel turns; 6 castor angle over a full turn, 0.5
trailing; 7 tail wheel turns.
"""
import math

import wells
from details import add, cross, lathe, orient_from, tube, unit
from shape import ORIGIN_S, Part, lerp, orient, world

TYRE, TYRE_WIDTH = 0.285, 0.19  # m04, m07 and i08, about 10 mm; the NACA circle is 0.317
HUB_X, HUB_S, HUB_Z = 0.889, 2.420, -1.598  # extended and unloaded, solved from m10; track 5 ft 10 in
PIVOT, FOOT = (0.754, 2.575, -0.700), (0.784, 2.425, -1.600)  # leg axis solved from m04, m07 and m10
STOWED = (1.586, 2.912, 0.137)  # x and s of the stowed hub, and its height over the lower skin: least squares on the cover outline, then clear of the well wall
STROKE = 0.125  # metres of oleo travel for a full door channel, ESTIMATE; 0.043 is used at rest
GAP, SHEET = 0.004, 0.007
TAIL_PIVOT, TAIL_AXLE, TAIL_TYRE = (8.385, -0.300), (8.560, -0.351), 0.122  # read from m16


def turn(point, origin, axis, angle):
    """Rotates a point about a unit axis."""
    p = [a - b for a, b in zip(point, origin)]
    c, s, k = math.cos(angle), math.sin(angle), sum(a * b for a, b in zip(p, axis))
    return tuple(o + a * c + b * s + d * k * (1 - c) for o, a, b, d in zip(origin, p, cross(axis, p), axis))


def frame(along, near):
    """Right-handed axes with the first along a direction and the second as close as may be to another."""
    a = unit(along)
    b = unit(add(near, a, -sum(p * q for p, q in zip(near, a))))
    return a, b, cross(a, b)


AXLE = unit((1, 0, 0.05))


def swing():
    """Pivot, unit axis and angle that take the right-hand leg from down to up."""
    pivot, hub = world(*PIVOT), world(HUB_X, HUB_S, HUB_Z)
    x, s, high = STOWED
    at = lambda dx, ds: world(x + dx, s + ds, wells.skin(x + dx, s + ds))
    up = cross(add(at(0.2, 0), at(-0.2, 0), -1), add(at(0, -0.2), at(0, 0.2), -1))
    down = frame(add(hub, pivot, -1), AXLE)
    away = frame(add(world(x, s, wells.skin(x, s) + high), pivot, -1), unit(up))
    m = [[sum(q[i] * p[j] for p, q in zip(down, away)) for j in range(3)] for i in range(3)]
    angle = math.acos((m[0][0] + m[1][1] + m[2][2] - 1) / 2)
    return pivot, unit((m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1])), angle


def torus(part, centre, axis, radius, half, bead, count=48):
    """Tyre as a closed ring with rounded shoulders, down to the bead on the rim."""
    outside = [(0.42, None), (0.62, 0.62), (0.92, 0.71), (1.0, 0.82), (0.93, 0.90), (0.78, 0.955), (0.5, 0.99), (0.25, 0.998)]
    rows = [(-half * d, radius * r if r else bead) for d, r in outside] + [(0.0, radius)] + [(half * d, radius * r if r else bead) for d, r in reversed(outside)]
    side = unit(cross(axis, (0, 0, 1) if abs(axis[2]) < 0.9 else (1, 0, 0)))
    up = cross(side, axis)
    spin = [2 * math.pi * (k % count) / count for k in range(count + 1)]
    part.grid([[add(add(add(centre, axis, d), side, r * math.cos(a)), up, r * math.sin(a)) for a in spin] for d, r in rows + rows[:1]])


def wheel(part, hub, axle):
    """Rim, dished disc and hub cap, with the openings as dark insets (five hearts with the point at the hub, seen in w02; size ESTIMATE)."""
    lathe(part, add(hub, axle, -0.07), add(hub, axle, 0.07), [(0.0, 0.128), (0.012, 0.146), (0.128, 0.146), (0.13, 0.134), (0.105, 0.124), (0.10, 0.055), (0.13, 0.050), (0.135, 0.03)], 40)
    side = unit(cross(axle, (0, 0, 1)))
    up = cross(side, axle)
    outline = [(0.056, 0.0), (0.068, 0.012), (0.082, 0.021), (0.096, 0.024), (0.107, 0.019), (0.111, 0.010), (0.106, 0.0)]
    outline += [(r, -w) for r, w in outline[-2:0:-1]]
    for k in range(5):
        a = 2 * math.pi * k / 5
        out, along = (add(tuple(math.cos(t) * c for c in side), up, math.sin(t)) for t in (a, a + math.pi / 2))
        face = [[add(add(add(hub, out, r), along, w), axle, h) for r, w in outline + outline[:1]] for h in (0.0325, 0.0365)]
        first = len(part.t)
        part.solid(face)
        orient_from(part, first)
        part.zone |= {i: "Dark" for i in range(first, len(part.t))}


def cover_edges(n=8):
    """Rear and front edge of the cover on the stowed skin, from the pivot end to the straight end."""
    front, rear = wells.NOTCH
    end_front, end_rear = (1.808, 2.620), (1.405, 3.105)
    run = lambda p, q: [(p[0] + (q[0] - p[0]) * i / 6, p[1] + (q[1] - p[1]) * i / 6) for i in range(6)]
    return run(wells.SLOT[4], rear) + wells.arc(rear, end_rear, n), run((0.880, 2.535), front) + wells.arc(front, end_front, n)


def cover(part, lowered):
    """A sheet of the wing's lower skin, moved down with the leg."""
    rows = []
    for (xa, sa), (xf, sf) in zip(*cover_edges()):
        size = math.hypot(xf - xa, sf - sa)
        run = [GAP / size + (1 - 2 * GAP / size) * j / 8 for j in range(9)]
        at = lambda k, d: lowered(world(xa + (xf - xa) * k, sa + (sf - sa) * k, wells.skin(xa + (xf - xa) * k, sa + (sf - sa) * k) + d))
        ring = [at(k, 0.0) for k in run] + [at(k, SHEET) for k in reversed(run)]
        rows.append(ring + ring[:1])
    part.solid(rows, zone=lambda i, j: "Metal" if j > 8 else None)


def main_gear(side):
    """Leg, sliding part, wheel and cover of one side, extended and unloaded."""
    word, out = "Right" if side > 0 else "Left", []
    make = lambda name, material: out.append(Part(f"Gear/{word}{name}", "cabin_exterior", material)) or out[-1]
    hub, (pivot, axis, angle), foot = world(HUB_X, HUB_S, HUB_Z), swing(), world(*FOOT)
    down = add(foot, pivot, -1)
    size, along = math.sqrt(sum(c * c for c in down)), unit(down)
    ahead = unit(cross(AXLE, along))
    ahead = ahead if ahead[1] > 0 else tuple(-c for c in ahead)
    at = lambda f, a=0.0, o=0.0: add(add(add(pivot, down, f), ahead, a), AXLE, o)
    leg = make("Leg", "Metal")
    for a, b, r in ((0.0, 0.62, 0.035), (0.05, 0.075, 0.040), (0.57, 0.63, 0.038)):
        tube(leg, at(a), at(b), r, count=24)
    tube(leg, at(0.58, 0.043, -0.026), at(0.58, 0.043, 0.026), 0.011, count=10)
    oleo = make("Oleo", "Metal")
    tube(oleo, at(0.45), at(1.0), 0.028, 0.021, count=20)  # radii ESTIMATE, held to what clears the cover when up
    tube(oleo, at(0.985), add(hub, AXLE, 0.055), 0.021, 0.030, count=20)
    tube(oleo, at(0.94, 0.036, -0.022), at(0.94, 0.036, 0.022), 0.010, count=10)
    for f, g, mesh in ((0.58, 0.76, leg), (0.94, 0.76, oleo)):  # torque links ahead of the leg, seen in i07 and m18
        for o in (-0.016, 0.016):
            tube(mesh, at(f, 0.042, o), at(g, 0.105, o * 0.4), 0.007, count=8)
    tyre, disc = make("Tyre", "Rubber"), make("Wheel", "Metal")
    torus(tyre, hub, AXLE, TYRE, TYRE_WIDTH / 2, 0.145)
    wheel(disc, hub, AXLE)
    cover(make("Cover", "SkinLower"), lambda p: turn(p, pivot, axis, -angle))
    fold = (f"gear_position_{word.lower()}", pivot, axis, -angle, 1.0, False)
    slide = (f"door_{3 if side > 0 else 2}", (0, 0, 0), tuple(-c for c in along), STROKE, 0.0, True)
    roll = (f"door_{5 if side > 0 else 4}", hub, AXLE, -2 * math.pi, 0.0, False)
    leg.joints = out[-1].joints = [fold]
    oleo.joints, tyre.joints, disc.joints = [fold, slide], [fold, slide, roll], [fold, slide, roll]
    if side < 0:
        for part in out:
            part.v, part.t = [(-a, b, c) for a, b, c in part.v], [t[::-1] for t in part.t]
            part.joints = [(name, (-o[0], o[1], o[2]), (-a[0], a[1], a[2]) if slides else (a[0], -a[1], -a[2]), rate, rest, slides) for name, o, a, rate, rest, slides in part.joints]
    return [orient(p) for p in out]


def tail_wheel():
    """Fixed leg with a castoring fork, read from m16. The castor axis is taken as upright on the ground, ESTIMATE."""
    leg, fork = Part("Gear/TailLeg", "cabin_exterior", "Metal"), Part("Gear/TailFork", "cabin_exterior", "Metal")
    s, z = TAIL_PIVOT
    tube(leg, world(0, 8.150, -0.110), world(0, s, z), 0.030, 0.026)
    orient(leg)
    first = len(leg.t)
    tube(leg, world(0, s, z + 0.022), world(0, s, z - 0.030), 0.031, count=20)
    orient_from(leg, first)
    tube(fork, world(0, s, z - 0.028), world(0, s + 0.004, z - 0.052), 0.032, count=20)
    orient(fork)
    for side in (1, -1):
        first = len(fork.t)
        outline = [(8.362, -0.330), (8.372, -0.362), (8.545, -0.374), (8.582, -0.360), (8.584, -0.336), (8.555, -0.326), (8.420, -0.330), (8.362, -0.330)]
        fork.solid([[world(side * 0.055 + k, a, b) for a, b in outline] for k in (-0.004, 0.004)])
        orient_from(fork, first)
    first = len(fork.t)
    fork.solid([[world(x, a, b) for a, b in ((8.360, -0.328), (8.372, -0.364), (8.412, -0.366), (8.416, -0.332), (8.360, -0.328))] for x in (-0.055, 0.055)])
    orient_from(fork, first)
    first = len(fork.t)
    tube(fork, world(-0.066, *TAIL_AXLE), world(0.066, *TAIL_AXLE), 0.010, count=12)
    orient_from(fork, first)
    tyre, hub = Part("Gear/TailTyre", "cabin_exterior", "Rubber"), Part("Gear/TailHub", "cabin_exterior", "Metal")
    torus(tyre, world(0, *TAIL_AXLE), (1, 0, 0), TAIL_TYRE, 0.045, 0.073, 36)
    lathe(hub, world(-0.046, *TAIL_AXLE), world(0.046, *TAIL_AXLE), [(0.0, 0.02), (0.008, 0.074), (0.084, 0.074), (0.092, 0.02)], 24)
    lean = math.radians(11.2)
    castor = ("door_6", world(0, s, z), (0.0, math.sin(lean), math.cos(lean)), 2 * math.pi, 0.5, False)
    fork.joints = [castor]
    tyre.joints = hub.joints = [castor, ("door_7", world(0, *TAIL_AXLE), (1, 0, 0), -2 * math.pi, 0.0, False)]
    return [leg, fork, orient(tyre), orient(hub)]


def build(extended=True):
    """Every gear part."""
    return tail_wheel() + (main_gear(1) + main_gear(-1) if extended else [])


def stow(part):
    """The part with the legs up, for comparison with photographs taken in flight."""
    for name, origin, axis, rate, rest, slides in part.joints:
        if name.startswith("gear_position"):
            part.v = [turn(p, origin, axis, (0.0 - rest) * rate) for p in part.v]
    return part
