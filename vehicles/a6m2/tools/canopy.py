"""Canopy of the A6M2: windscreen of separate flat panes, sliding hood, fixed rear glazing and what stands inside it.

Joints are triangulated from langley, sep2, sep4 and gpn, all starboard views, with 1 to 6 px left over.
The port side mirrors them. ESTIMATE marks values that no photograph shows.
"""
import math

from details import HOOD_TRAVEL, cross, slab, tube, world
from shape import Part, hull_height, lerp

# s, sill x and z, rail x and z, crown z. Side panes run flat from the sill to the rail.
SECTIONS = ((2.66, 0.352, 0.622, 0.238, 0.935, 1.060), (2.70, 0.350, 0.622, 0.240, 0.935, 1.062), (3.06, 0.338, 0.624, 0.241, 0.934, 1.063),
            (3.44, 0.326, 0.618, 0.212, 0.934, 1.036), (3.805, 0.306, 0.618, 0.158, 0.884, 0.970), (4.19, 0.271, 0.616, 0.111, 0.815, 0.867),
            (4.43, 0.235, 0.612, 0.075, 0.715, 0.750), (4.65, 0.170, 0.590, 0.040, 0.640, 0.657))
ARCH, HOOD, REAR = 2.672, (2.712, 3.06, 3.424), (3.466, 3.805, 4.19, 4.43)  # frame stations
SILL_STEP = 0.545  # height of the hood's lower edge
TRACK_END = 4.10  # rear end of the slot the hood runs in
# Windscreen corners on the starboard side: x, s, z.
FLAT_TOP, FLAT_FOOT = (0.150, 2.541, 0.994), (0.166, 2.236, 0.765)
POST_TOP, POST_FOOT = (0.211, 2.622, 0.951), (0.311, 2.473, 0.750)
QUARTER_FRONT, QUARTER_REAR = (0.321, 2.492, 0.648), (0.345, 2.658, 0.633)
THICK = 0.012
LAP = 0.016  # ESTIMATE: how far the fixed frames run under the hood; langley and gpn show both joints closed


def point(s, v, grow=0.0):
    """Outer canopy surface on the right half: v is 0 at the sill, 1 at the rail and 2 at the crown."""
    x0, z0, x1, z1, top = (lerp([(r[0], r[k]) for r in SECTIONS], s) for k in range(1, 6))
    if v <= 1:
        size = math.hypot(x1 - x0, z1 - z0)
        out, up = (z1 - z0) / size, (x0 - x1) / size
        return (x0 + (x1 - x0) * v + grow * out, s, z0 + (z1 - z0) * v + grow * up)
    a = math.pi / 2 * (v - 1)
    return ((x1 + grow) * math.cos(a), s, z1 + (top - z1 + grow) * math.sin(a))


def sheet(part, ss, vs, grow, side, thick=THICK):
    """A piece of framing between two sets of stations."""
    grid = lambda g: [[world(side * p[0], p[1], p[2]) for p in (point(s, v, g) for v in vs)] for s in ss]
    slab(part, grid(grow), grid(grow - thick))


def steps(a, b, n):
    """n + 1 even values."""
    return [a + (b - a) * i / n for i in range(n + 1)]


FULL = steps(0, 1, 4) + steps(1, 2, 12)[1:]


def bow(part, s, width, grow):
    """One flat frame over the canopy, sill to sill."""
    grid = lambda g: [[world(k * p[0], p[1], p[2]) for k, p in [(1, point(q, v, g)) for v in FULL] + [(-1, point(q, v, g)) for v in FULL[-2::-1]]]
                      for q in (s - width / 2, s + width / 2)]
    slab(part, grid(grow), grid(grow - THICK))


def glazed(name, stations, widths, grow, joints, lap=0.0):
    """Frames, rails, sill strips and separate panes of one section; `lap` carries its front end on under the hood."""
    frame = Part(f"Canopy/{name}Frames", "cabin_exterior", "Frame")
    frame.joints = list(joints)
    ends = (stations[0] - widths[0] / 2 - lap, stations[-1] + widths[-1] / 2)
    for i, (s, width) in enumerate(zip(stations, widths)):
        bow(frame, s - (0 if i else lap / 2), width + (0 if i else lap), grow)
    out = [frame]
    for side, word in ((1, "Right"), (-1, "Left")):
        run = steps(*ends, 12)
        sheet(frame, run, (0.93, 1.0, 1.06, 1.12), grow, side)  # rail, about 32 mm
        sheet(frame, run, (0.0, 0.05, 0.10), grow, side)  # lower frame of the panes
        foot = lambda s, g: [world(side * p[0], p[1], p[2]) for p in (point(s, 0.0, grow - g), (point(s, 0.0, grow - g)[0] + 0.016, s, SILL_STEP + 0.002))]
        slab(frame, [foot(s, 0.0) for s in run], [foot(s, THICK) for s in run])  # sheet metal sill strip
        for k, (a, b) in enumerate(zip(stations, stations[1:])):
            for label, vs in (("Side", steps(0.03, 1.0, 2)), ("Top", steps(1.0, 2.0, 10))):
                pane = Part(f"Canopy/{name}{word}{label}{k + 1}", "cabin_glass", "Glass")
                pane.joints = list(joints)
                pane.grid([[world(side * p[0], p[1], p[2]) for p in (point(s, v, grow - THICK / 2) for v in vs)] for s in steps(a, b, 6)])
                out.append(pane)
    return out


def framed(corners, border, frame, name, radius=0.035):
    """A flat pane with rounded corners inside a frame of even width."""
    n, inner, outer = len(corners), [], []
    minus = lambda a, b: tuple(p - q for p, q in zip(a, b))
    length = lambda a: math.sqrt(sum(c * c for c in a))
    normal = cross(minus(corners[1], corners[0]), minus(corners[2], corners[0]))
    normal = tuple(c / length(normal) for c in normal)
    for i in range(n):
        here, a, b = corners[i], minus(corners[i - 1], corners[i]), minus(corners[(i + 1) % n], corners[i])
        a, b = (tuple(c / length(d) for c in d) for d in (a, b))
        bend = math.acos(max(-1.0, min(1.0, sum(p * q for p, q in zip(a, b)))))
        shift = (border + radius) / math.sin(bend)
        middle = tuple(h + (p + q) * shift for h, p, q in zip(here, a, b))  # centre of the rounded corner
        square = lambda d, other: (lambda w: tuple(c / length(w) for c in w))(tuple(p - q * sum(r * t for r, t in zip(d, other)) for p, q in zip(other, d)))
        start, end = square(a, b), square(b, a)
        for k in range(6):
            mix = tuple(-(p * (1 - k / 5) + q * k / 5) for p, q in zip(start, end))
            inner.append(tuple(m + radius * c / length(mix) for m, c in zip(middle, mix)))
            outer.append(here)
    lift = lambda ring, d: [tuple(p + d * c for p, c in zip(q, normal)) for q in ring + ring[:1]]
    rows, first = [lift(outer, 0.006), lift(inner, 0.006), lift(inner, -0.006), lift(outer, -0.006), lift(outer, 0.006)], len(frame.t)
    frame.grid(rows)
    volume = 0.0
    for t in frame.t[first:]:
        p, q, r = (frame.v[i] for i in t)
        volume += sum(a * b for a, b in zip(p, cross(q, r)))
    if volume < 0:
        frame.t[first:] = [t[::-1] for t in frame.t[first:]]
    pane = Part(f"Canopy/{name}", "cabin_glass", "Glass")
    pane.v, pane.t = list(inner), [(0, i, i + 1) for i in range(1, len(inner) - 1)]
    return pane


def roof(v, k):
    """Windscreen roof from the pane tops (k = 0) to the arch (k = 1); v as in `point`, from 0.97 at the rail to 2 on the crown."""
    corner = [(0.97, POST_TOP), (1.45, FLAT_TOP), (2.0, (0.0, *FLAT_TOP[1:]))]
    front = tuple(lerp([(a, p[i]) for a, p in corner], v) for i in range(3))
    return tuple(a + (b - a) * k for a, b in zip(front, point(ARCH - 0.013, v)))


def windscreen():
    """Flat centre pane, a side pane and a quarter pane each side, roof pane and base skirt."""
    frame = Part("Canopy/ScreenFrames", "cabin_exterior", "Frame")
    bow(frame, ARCH + LAP / 2, 0.030 + LAP, 0.0)
    place = lambda p, side: world(side * p[0], p[1], p[2])
    out = [framed([place(FLAT_FOOT, -1), place(FLAT_FOOT, 1), place(FLAT_TOP, 1), place(FLAT_TOP, -1)], 0.014, frame, "ScreenCentre", 0.02)]
    rail = point(ARCH - 0.013, 0.97)
    # A curved pane closes the roof between the flat panes and the arch: as dark as the other glazing in sep4, sep6 and gpn, and clear in
    # the Smithsonian cockpit photograph of a later Zero.
    pane = Part("Canopy/ScreenTop", "cabin_glass", "Glass")
    row = steps(1.12, 2.0, 12)
    pane.grid([[place((x, s, z - 0.005), side) for side, v in [(1, v) for v in row] + [(-1, v) for v in row[-2::-1]] for x, s, z in (roof(v, k),)] for k in steps(0, 1, 4)])
    out.append(pane)
    for side, word in ((1, "Right"), (-1, "Left")):
        out.append(framed([place(p, side) for p in (FLAT_FOOT, POST_FOOT, POST_TOP, FLAT_TOP)], 0.014, frame, f"ScreenSide{word}", 0.02))
        out.append(framed([place(p, side) for p in (POST_FOOT, QUARTER_FRONT, QUARTER_REAR, rail, POST_TOP)], 0.013, frame, f"ScreenQuarter{word}", 0.025))
        rim = lambda d: [[place((p[0], p[1], p[2] - d), side) for p in row] for row in ([roof(v, k) for v in (0.97, 1.04, 1.12)] for k in (0.0, 0.5, 1.0))]
        slab(frame, rim(0.0), rim(0.010))  # the rail runs on to the pane tops
        ledge = lambda d: [[place((point(s, 0.0, -d)[0] + k * 0.016, s, SILL_STEP + 0.002 if k else 0.640), side) for k in (0, 1)] for s in (2.62, 2.66, ARCH + 0.015 + LAP)]
        slab(frame, ledge(0.0), ledge(THICK))  # sill strip up to the hood
        # skirt from the panes down to the hull
        line = [(0.0, *FLAT_FOOT[1:]), (FLAT_FOOT[0] / 2, *FLAT_FOOT[1:]), FLAT_FOOT] + [tuple(a + (b - a) * t for a, b in zip(FLAT_FOOT, POST_FOOT)) for t in (0.33, 0.66, 1.0)]
        line += [QUARTER_FRONT, QUARTER_REAR]
        spread = (0.0, 0.004, 0.006, 0.014, 0.020, 0.022, 0.016, 0.012)
        ahead = (0.075, 0.070, 0.060, 0.045, 0.030, 0.018, 0.0, 0.0)
        fine = lambda row: [tuple(p + (q - p) * k / 6 for p, q in zip(a, b)) for a, b in zip(row, row[1:]) for k in range(6)] + [row[-1]]
        line, slope = fine(line), fine(list(zip(spread, ahead)))  # short steps, so that the foot follows the curved deck
        low = [(p[0] + 1.5 * q, p[1] - a, hull_height(p[0] + 1.5 * q, p[1] - a) - 0.003) for p, (q, a) in zip(line, slope)]
        low = [(x, s, min(z, p[2] - 0.004)) for (x, s, z), p in zip(low, line)]
        skirt = lambda d: [[place((p[0] - d, p[1] + d, p[2] - d), side) for p in row] for row in (line, low)]
        slab(frame, skirt(0.0), skirt(0.008))
    return [frame] + out


def fairing():
    """Sheet metal behind the last pane, down to the spine."""
    part = Part("Canopy/RearFairing", "cabin_exterior", "Frame")
    grid = lambda g: [[world(k * p[0], p[1], p[2]) for k, p in [(1, point(s, v, g)) for v in FULL] + [(-1, point(s, v, g)) for v in FULL[-2::-1]]]
                      for s in steps(REAR[-1], 4.65, 6)]
    slab(part, grid(0.0), grid(-THICK))
    return part


def rail():
    """Fixed rail the hood runs on: closes the 16 to 39 mm between the hood's lower edge and the hull. Its section is an ESTIMATE."""
    part = Part("Canopy/HoodRail", "cabin_exterior", "Frame")
    for side in (1, -1):
        def face(s, inset):
            top, foot = point(s, 0.0)[0] + 0.001 - inset, point(s, 0.0)[0] + 0.013 - inset
            low = min(SILL_STEP, hull_height(foot, s)) - 0.010
            return [world(side * x, s, z) for x, z in ((top, 0.600), (foot, SILL_STEP), (foot, low))]
        run = steps(2.69, 4.15, 20)
        slab(part, [face(s, 0.0) for s in run], [face(s, 0.010) for s in run])
    return part


def inside():
    """Rollover pylon with headrest, loop aerial and mast, all seen through the glass."""
    pylon = Part("Canopy/RolloverPylon", "cabin_exterior", "Interior")
    side_view = ((3.50, 1.015, 0.09), (3.64, 0.965, 0.09), (3.775, 0.690, 0.13), (3.53, 0.645, 0.13))  # s, z photo langley; half widths ESTIMATE
    ring = lambda k: [world(k * w, s, z) for s, z, w in side_view + side_view[:1]]
    slab(pylon, [ring(1), ring(1)][:0] or [ring(1)[:2], ring(1)[3:1:-1]], [ring(-1)[:2], ring(-1)[3:1:-1]])
    rest = Part("Canopy/Headrest", "cabin_exterior", "Rubber")
    pad = lambda s, g: [world(x, s, z) for x, z in ((-0.08 + g, 0.80 + g), (-0.08 + g, 0.95 - g), (0.08 - g, 0.95 - g), (0.08 - g, 0.80 + g), (-0.08 + g, 0.80 + g))]
    rest.solid([pad(3.445, 0.012), pad(3.46, 0.0), pad(3.53, 0.0)])  # size ESTIMATE
    loop = Part("Canopy/LoopAerial", "cabin_exterior", "Dark")
    centre, radius, rows = (3.95, 0.808), 0.100, []
    for i in range(33):  # photo: 0.23 high and 0.16 wide from the side, so it stands turned by about 45 degrees
        a, row = 2 * math.pi * (i % 32) / 32, []
        for j in range(9):
            b = 2 * math.pi * (j % 8) / 8
            r, w = radius + 0.014 * math.cos(b), 0.022 * math.sin(b)
            across = r * math.sin(a)
            row.append(world((across + w) * 0.707, centre[0] + (across - w) * 0.707, centre[1] + r * math.cos(a)))
        rows.append(row)
    loop.grid(rows)
    tube(loop, world(0, centre[0], 0.66), world(0, centre[0], 0.712), 0.030)
    tube(loop, world(0, centre[0], 0.712), world(0, centre[0], 0.900), 0.010, count=8)
    mast = Part("Canopy/AerialMast", "cabin_exterior", "Frame")
    oval = lambda s, z, c: [world(0.30 * c * math.sin(a), s - c / 2 * math.cos(a), z) for a in (2 * math.pi * (i % 16) / 16 for i in range(17))]
    mast.solid([oval(4.281, 0.66, 0.066), oval(4.221, 1.095, 0.056), oval(4.221, 1.110, 0.040)])  # photo langley
    return [pylon, rest, loop, mast]


def build():
    """Every canopy part."""
    slide = [("canopy_hatch", (0, 0, 0), (0, -1, 0), HOOD_TRAVEL, 0.0, True)]
    hood = glazed("Hood", HOOD, (0.036, 0.037, 0.036), 0.014, slide)
    rear = glazed("Rear", REAR, (0.032, 0.036, 0.040, 0.030), 0.0, [], LAP)
    return windscreen() + hood + rear + [rail(), fairing()] + inside()
