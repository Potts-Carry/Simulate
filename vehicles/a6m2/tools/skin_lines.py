"""Panel joints, access covers and hinge brackets, laid just proud of the skin where the photographs show them.

Fuselage and fin lines were read from starboard views (langley, gpn, sep2, sep4) and mirrored to port.
Nothing is drawn where no photograph shows it, so the port cowling and the upper wing stay plain. No rivets are drawn.
"""
import math

import nose
from details import slab, under, world
from shape import AILERON, COWL_LIP, DIHEDRAL, FLAP_HINGE, LENGTH, ORIGIN_S, Part, edge, fin_outline, hinge_fraction, hull_ring, lerp, section

WIDTH = 0.005  # ESTIMATE: the joints are thinner than one photograph pixel
LIFT = 0.0012


def strip(part, path, normal, width=WIDTH, lift=LIFT):
    """A thin raised ribbon along world points; `normal(point)` gives the outward direction."""
    rows = []
    for i, p in enumerate(path):
        a, b = path[max(i - 1, 0)], path[min(i + 1, len(path) - 1)]
        along, n = [q - r for q, r in zip(b, a)], normal(p)
        across = (along[1] * n[2] - along[2] * n[1], along[2] * n[0] - along[0] * n[2], along[0] * n[1] - along[1] * n[0])
        size = math.sqrt(sum(c * c for c in across))
        rows.append((p, n, [c / size * width / 2 for c in across]))
    grid = lambda d: [[tuple(q + k * c + d * m for q, c, m in zip(p, side, n)) for k in (-1, 1)] for p, n, side in rows]
    slab(part, grid(lift), grid(-lift))


def on_hull(s, degrees):
    """A point of the hull skin."""
    ring, at = hull_ring(s / LENGTH), degrees / 7.5 % 48
    i, t = int(at), at - int(at)
    return tuple(a + (b - a) * t for a, b in zip(ring[i], ring[i + 1]))


def outward(p):
    """Rough outward direction of the fuselage at a point."""
    size = math.hypot(p[0], p[2])
    return (p[0] / size, 0.0, p[2] / size)


HULL = (  # station and angle from the top in degrees
    ((4.11, 39.0), (4.30, 38.0), (4.49, 36.5), (4.58, 32.0)),  # behind the hood track
    ((2.46, 58.0), (3.00, 56.0), (3.50, 54.5), (3.95, 56.0), (4.48, 57.0)),  # long joint under the canopy
    ((4.487, 30.0), (4.487, 60.0), (4.487, 100.0), (4.487, 118.0)),  # frame joint ahead of the star
    ((2.385, 14.0), (2.385, 32.0), (2.385, 50.0), (2.08, 48.0), (2.08, 28.0), (2.08, 8.0)),  # cover behind the engine
    ((2.485, 85.6), (2.90, 85.2), (3.33, 84.8), (3.37, 100.0)),  # wing root panel, photo gpn
    ((3.24, 43.0), (3.40, 43.0), (3.40, 50.0), (3.24, 50.0), (3.24, 43.0)),  # hand hold cover
    ((1.51, 101.0), (1.60, 102.0), (1.79, 104.0)),  # lower joint of the fixed ring
)
FIN = (  # station and height, photos langley and gpn within 15 mm
    ((7.915, 1.676), (7.945, 1.459), (7.703, 1.112), (7.369, 0.571), (7.385, 0.470)),
    ((8.10, 0.534), (7.645, 0.540), (7.39, 0.519)),
)


def dense(path, gap=0.04):
    """The same path with more points on it."""
    out = [path[0]]
    for a, b in zip(path, path[1:]):
        n = max(1, int(max(abs(b[0] - a[0]) / gap, abs(b[1] - a[1]) / (6.0 if abs(b[1] - a[1]) > 2 else gap))))
        out += [tuple(p + (q - p) * i / n for p, q in zip(a, b)) for i in range(1, n + 1)]
    return out


def fuselage_lines(side):
    """Joints of the hull, the hood track, the round cover and the cowling seams."""
    word, out = ("Right" if side > 0 else "Left"), []
    lines, track = Part(f"Fuselage/{word}Joints", "cabin_exterior", "Line"), Part(f"Fuselage/{word}HoodTrack", "cabin_exterior", "Dark")
    for path in HULL:
        for a, b in zip(path, path[1:]):  # corners stay square
            strip(lines, [on_hull(s, side * d) for s, d in dense((a, b))], outward)
    ring = [(3.856 + 0.058 * math.cos(a), 47.0 + math.degrees(0.058 / 0.53) * math.sin(a)) for a in (math.pi * i / 12 for i in range(25))]
    strip(lines, [on_hull(s, side * d) for s, d in ring[:-1] + ring[:1]], outward)
    strip(track, [on_hull(3.47 + 0.63 * i / 14, side * 40.6) for i in range(15)], outward, 0.012)
    seams = Part(f"Cowling/{word}Joints", "nose_cowling", "Line")
    edges = [COWL_LIP * LENGTH + nose.LIP_DEPTH] + ([s + k * 0.045 for s in nose.BUMPS[1:] for k in (-1, 1)] if side > 0 else []) + [FLAP_HINGE - 0.004]
    for a, b in zip(edges[::2], edges[1::2]):
        strip(seams, [nose.skin(a + (b - a) * i / 10, side * nose.SEAM) for i in range(11)], outward)
    strip(seams, [nose.skin(COWL_LIP * LENGTH + nose.LIP_DEPTH + 0.004, side * (104 + 5 * i)) for i in range(11)], outward)
    return [lines, track, seams]


def fin_lines(side):
    """Leading edge joint and root joint of the fin."""
    part, (_, front, back) = Part(f"Tail/{'Right' if side > 0 else 'Left'}FinJoints", "cabin_exterior", "Line"), fin_outline()

    def place(s, z):
        lead, trail = lerp(front, z), lerp(back, z)
        u = min(1.0, max(0.0, (s - lead) / (trail - lead)))
        half = (trail - lead) * 0.4 * (0.2969 * math.sqrt(u) - 0.126 * u - 0.3516 * u * u + 0.2843 * u**3 - 0.1036 * u**4)
        return world(side * half, s, z)

    for path in FIN:
        for a, b in zip(path, path[1:]):
            strip(part, [place(*p) for p in dense((a, b))], lambda p: (side, 0.0, 0.0))
    return [part]


UNDER = (  # x and station on the wing underside, photo sep4
    ((1.40, 2.60), (1.38, 3.13), (1.39, 3.32)), ((1.41, 2.55), (2.03, 2.53)), ((2.70, 2.74), (2.70, 3.04)),
)
HINGES = (2.78, 4.03, 5.27)  # aileron brackets, photo sep4


def wing_lines(side):
    """Joints and covers under the wing, with the aileron brackets and the balance arm above it."""
    word = "Right" if side > 0 else "Left"
    lines, metal = Part(f"Wing/{word}UnderJoints", "wing_structure", "Line"), Part(f"Wing/{word}Brackets", "wing_hardware", "Metal")
    low = lambda x, s: (side * x, ORIGIN_S - s, under(x, s))
    down = lambda p: (-side * DIHEDRAL * -1, 0.0, -1.0)
    for path in UNDER:
        for a, b in zip(path, path[1:]):
            strip(lines, [low(*p) for p in dense((a, b), 0.05)], down)
    oval = [low(1.87 + 0.050 * math.sin(a), 3.14 + 0.085 * math.cos(a)) for a in (2 * math.pi * (i % 24) / 24 for i in range(25))]
    strip(lines, oval, down)
    for x in HINGES:
        s = edge(2, x) + hinge_fraction(x) * (edge(3, x) - edge(2, x))
        z = under(x, s - 0.02)
        block = lambda s, d: [world(side * (x + a), s, z + b) for a, b in ((-0.008, 0.004), (0.008, 0.004), (0.008, -d), (-0.008, -d), (-0.008, 0.004))]
        metal.solid([block(s - 0.07, 0.004), block(s - 0.03, 0.022), block(s + 0.02, 0.026), block(s + 0.035, 0.012)], side < 0)  # size ESTIMATE
    x = 3.86  # photo sep13; gpn puts it at 3.7 with a poorer angle
    lead, chord = edge(2, x), edge(3, x) - edge(2, x)
    roof = lambda s: min(section(x, 1, count=60)[:61], key=lambda p: abs(ORIGIN_S - s - p[1]))[2]
    s = lead + hinge_fraction(x) * chord
    arm = lambda s, d: [world(side * (x + a), s, roof(s) + b) for a, b in ((-0.007, -0.01), (0.007, -0.01), (0.007, d), (-0.007, d), (-0.007, -0.01))]
    metal.solid([arm(s - 0.13, 0.030), arm(s - 0.10, 0.052), arm(s - 0.03, 0.040), arm(s + 0.05, 0.006)], side > 0)  # size ESTIMATE
    return [lines, metal]


def root_fairings(side):
    """Rounded fairing behind each tailplane root, where the elevators join: photos langley and gpn."""
    part, rows = Part(f"Tail/{'Right' if side > 0 else 'Left'}RootFairing", "cabin_exterior", "Skin"), []
    for i in range(11):
        t = i / 10
        s, r = 8.12 + 0.33 * t, 0.055 * math.sqrt(max(0.0, 1 - max(0.0, (t - 0.35) / 0.65) ** 2)) + 0.001
        rows.append([world(side * (0.085 - 0.03 * t) + r * math.cos(a), s, 0.182 + r * math.sin(a)) for a in (2 * math.pi * (k % 14) / 14 for k in range(15))])
    part.solid(rows, True)
    return [part]


def build():
    """Every surface detail."""
    return [p for side in (1, -1) for make in (fuselage_lines, fin_lines, wing_lines, root_fairings) for p in make(side)]
