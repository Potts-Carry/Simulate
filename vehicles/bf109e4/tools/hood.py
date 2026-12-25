"""Square-type hood 109.101 of the Bf 109 E-4: frames and panes; frame and source names as in shape.py."""
from shape import HOOD_REAR, ORIGIN_S, SILL, Part, add, sub, unit

# (x, s, z) of the right-hand corners. PHOTO WSL, WST, RGL, MASTB; front panel slope 55 deg from the vertical, manual and RAE Fig 4
ARCH_S, REAR_S = 3.095, HOOD_REAR[0]
SCREEN_LOW, SCREEN_TOP = (0.150, 2.735, 0.640), (0.140, 3.010, 0.838)
SIDE_FOOT = (0.318, 2.735, SILL)
ARCH = [(0.312, ARCH_S, SILL), (0.190, ARCH_S, 0.830), (0.150, ARCH_S, 0.862)]
REAR = [(0.318, REAR_S, SILL), (0.196, REAR_S, 0.830), (0.156, REAR_S, 0.864)]
END = [(0.205, 4.075, 0.795), (0.150, HOOD_REAR[1], 0.863)]


def at(p, side):
    """Model point from (x, s, z)."""
    return (side * p[0], ORIGIN_S - p[1], p[2])


def bar(part, a, b, width=0.028, depth=0.020):
    """Frame bar along a pane edge, broad side outward."""
    part.box(a, b, width, depth, outward(a, b))


def outward(a, b):
    """Direction from the hood's inner line to the middle of an edge."""
    m = tuple((p + q) / 2 for p, q in zip(a, b))
    return unit(sub(m, (0.0, m[1], 0.35))) or (0, 0, 1)


def pane(part, corners):
    """Flat glass pane of 6 mm, set a little inside the frames."""
    middle = tuple(sum(p[k] for p in corners) / len(corners) for k in range(3))
    d = outward(middle, middle)
    rings = [[add(p, d, k) for p in corners] for k in (0.002, -0.004)]
    part.solid([r + [r[0]] for r in rings])


def hood():
    """Windscreen, hinged middle section and fixed rear section."""
    out = []
    names = (("Windscreen", "fixed"), ("HoodMiddle", "moves"), ("HoodRear", "fixed"))
    frames = {n: Part(f"Hood/{n}", "cabin_exterior", "Frame") for n, _ in names}
    glass = {n: Part(f"Hood/{n}Glass", "cabin_glass", "Glass") for n, _ in names}
    f, g = frames["Windscreen"], glass["Windscreen"]
    low, top, arch = [at(SCREEN_LOW, k) for k in (1, -1)], [at(SCREEN_TOP, k) for k in (1, -1)], [[at(p, k) for p in ARCH] for k in (1, -1)]
    bar(f, *low), bar(f, *top)
    pane(g, [low[0], low[1], top[1], top[0]])
    pane(g, [top[0], top[1], arch[1][2], arch[0][2]])
    bar(f, arch[0][2], arch[1][2])
    for k, side in enumerate((1, -1)):
        foot, a = at(SIDE_FOOT, side), arch[k]
        for p, q in ((low[k], top[k]), (foot, low[k]), (foot, a[0]), (a[0], a[1]), (a[1], a[2]), (top[k], a[2]), (low[k], add(a[0], (0, 0, 1), 0.02))):
            bar(f, p, q)
        pane(g, [low[k], top[k], a[2], a[1]])
        pane(g, [low[k], a[1], a[0]])
        pane(g, [foot, low[k], a[0]])
    f, g, gap = frames["HoodMiddle"], glass["HoodMiddle"], 0.030
    shift = lambda p, d: (p[0], p[1] + d, p[2])
    for k, side in enumerate((1, -1)):
        a, b = [shift(at(p, side), -gap) for p in ARCH], [shift(at(p, side), gap) for p in REAR]
        middle = [tuple((p + q) / 2 for p, q in zip(u, v)) for u, v in zip(a, b)]
        for i in range(3):
            bar(f, a[i], b[i])
        for line in (a, b):
            bar(f, line[0], line[1]), bar(f, line[1], line[2])
        bar(f, middle[0], middle[1], 0.020, 0.014)
        pane(g, [a[0], b[0], b[1], a[1]])
        pane(g, [a[1], b[1], b[2], a[2]])
        if side > 0:
            other = [[shift(at(p, -1), -gap) for p in ARCH][2], [shift(at(p, -1), gap) for p in REAR][2]]
            bar(f, a[2], other[0]), bar(f, b[2], other[1])
            pane(g, [a[2], b[2], other[1], other[0]])
    f, g = frames["HoodRear"], glass["HoodRear"]
    for side in (1, -1):
        r, e = [at(p, side) for p in REAR], [at(p, side) for p in END]
        for p, q in ((r[0], r[1]), (r[1], r[2]), (r[0], e[0]), (e[0], e[1]), (r[1], e[0]), (r[2], e[1])):
            bar(f, p, q)
        pane(g, [r[0], e[0], r[1]])
        pane(g, [r[1], e[0], e[1], r[2]])
    r, e = [at(REAR[2], k) for k in (1, -1)], [at(END[1], k) for k in (1, -1)]
    bar(f, *r), bar(f, *e)
    pane(g, [r[0], e[0], e[1], r[1]])
    for part in (frames["HoodMiddle"], glass["HoodMiddle"]):  # opens to starboard; the angle is ASSUMED
        part.joints = [("canopy_hatch", at(ARCH[0], 1), (0.0, 1.0, 0.0), 1.65, 0.0, False)]
    for n, _ in names:
        out += [frames[n], glass[n]]
    return out
