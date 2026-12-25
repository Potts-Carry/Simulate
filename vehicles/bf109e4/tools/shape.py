"""Shared mesh tools and the fuselage of the Bf 109 E-4. Metres: x right, y forward, z up.

`s` is metres aft of the spinner nose; y = ORIGIN_S - s; z = 0 on the propeller axis.
Basis of each value is in design/airframe.json: PHOTO is design/photo_solution.json, PLAN the manual's levelling
plan at its own 10.71 mm per pixel, FIG5 the section drawing of the RAE report at 11.5 mm per pixel.
"""
import math

ORIGIN_S = 2.50  # near the centre of gravity: 24.8 in aft of the root leading edge
LENGTH, HALF_SPAN = 8.76, 4.95


def pchip(table, x):
    """Monotone cubic lookup, held at the ends."""
    if x <= table[0][0]:
        return table[0][1]
    if x >= table[-1][0]:
        return table[-1][1]
    i = next(k for k in range(len(table) - 1) if x <= table[k + 1][0])
    rise = lambda k: (table[k + 1][1] - table[k][1]) / (table[k + 1][0] - table[k][0])

    def slope(k):
        if k in (0, len(table) - 1):
            return rise(min(k, len(table) - 2))
        a, b = rise(k - 1), rise(k)
        return 0.0 if a * b <= 0 else 2 * a * b / (a + b)

    h = table[i + 1][0] - table[i][0]
    t = (x - table[i][0]) / h
    return ((1 + 2 * t) * (1 - t) ** 2 * table[i][1] + t * (1 - t) ** 2 * h * slope(i)
            + t * t * (3 - 2 * t) * table[i + 1][1] + t * t * (t - 1) * h * slope(i + 1))


def lerp(table, x):
    """Piecewise linear lookup, held at the ends."""
    if x <= table[0][0]:
        return table[0][1]
    for (a, p), (b, q) in zip(table, table[1:]):
        if x <= b:
            return p + (q - p) * (x - a) / (b - a)
    return table[-1][1]


class Part:
    """A named mesh with its simulator role and material."""

    def __init__(self, name, role, material):
        self.name, self.role, self.mat, self.joints, self.v, self.t = name, role, material, [], [], []
        self.ghosts = []  # triangles of the adjoining skin, for the shading only
        self.zone = {}  # triangle index to a material other than the part's own

    def tri(self, a, b, c, paint=None):
        """One triangle by vertex index."""
        if paint:
            self.zone[len(self.t)] = paint
        self.t.append((a, b, c))

    def grid(self, rows, flip=False, zone=None):
        """Skin between successive rows of points; `zone(row, column)` may name another material."""
        base, width = len(self.v), len(rows[0])
        for row in rows:  # a repeated point is stored once more unchanged, so that no sliver appears
            last = self.v[-width:] if len(self.v) > base else row
            self.v += [p if math.dist(p, q) < 1e-5 else q for p, q in zip(last, row)]
        for i in range(len(rows) - 1):
            for j in range(width - 1):
                a, c = base + i * width + j, base + (i + 1) * width + j
                paint = zone(i, j) if zone else None
                if paint == "Open":
                    continue
                for tri in ((a, a + 1, c + 1), (a, c + 1, c)):
                    if len({self.v[k] for k in tri}) < 3:
                        continue
                    self.tri(*(tri if flip else tri[::-1]), paint)

    def ghost(self, rows, flip=False):
        """Lets the skin that goes on beyond this part's edge take part in its shading."""
        for a, b in zip(rows, rows[1:]):
            for j in range(len(a) - 1):
                for tri in ((a[j], a[j + 1], b[j + 1]), (a[j], b[j + 1], b[j])):
                    self.ghosts.append(tri if flip else tri[::-1])

    def cap(self, ring, flip, paint=None):
        """Close a ring with a fan from its middle."""
        base, points = len(self.v), ring[:-1]
        self.v += points + [tuple(sum(p[k] for p in points) / len(points) for k in range(3))]
        for j in range(len(points)):
            tri = (base + len(points), base + j, base + (j + 1) % len(points))
            self.tri(*(tri if flip else tri[::-1]), paint)

    def solid(self, rows, flip=False, zone=None, ends=None):
        """Skin plus both end caps, turned to face outward."""
        first = len(self.t)
        self.grid(rows, flip, zone)
        self.cap(rows[0], not flip, ends)
        self.cap(rows[-1], flip, ends)
        middle = [sum(p[k] for p in rows[0]) / len(rows[0]) for k in range(3)]  # near the solid, to keep digits
        volume = 0.0
        for tri in self.t[first:]:
            a, b, c = (sub(self.v[i], middle) for i in tri)
            volume += sum(p * q for p, q in zip(a, cross(b, c)))
        if volume < 0:
            self.t[first:] = [t[::-1] for t in self.t[first:]]

    def box(self, a, b, width, depth, up=(0, 0, 1), ends=None):
        """Bar of rectangular section from a to b; `depth` is measured along `up`."""
        d = unit(sub(b, a))
        side = unit(cross(d, up)) or (1, 0, 0)
        top = cross(side, d)
        ring = lambda p: [add(p, side, i * width / 2, top, j * depth / 2) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1), (-1, -1))]
        self.solid([ring(a), ring(b)], True, ends=ends)

    def tube(self, path, radii, count=16):
        """Round bar through points, with a radius for each."""
        rows = []
        for i, p in enumerate(path):
            d = unit(sub(path[min(i + 1, len(path) - 1)], path[max(i - 1, 0)]))
            side = unit(cross(d, (0, 0, 1) if abs(d[2]) < 0.9 else (0, 1, 0)))
            top = cross(side, d)
            rows.append([add(p, side, radii[i] * math.cos(2 * math.pi * k / count), top, radii[i] * math.sin(2 * math.pi * k / count)) for k in range(count)])
            rows[-1].append(rows[-1][0])
        self.solid(rows, True)


def sub(a, b):
    """Difference of two points."""
    return tuple(p - q for p, q in zip(a, b))


def add(p, *terms):
    """Point plus scaled vectors given as vector, factor, vector, factor."""
    out = list(p)
    for v, k in zip(terms[::2], terms[1::2]):
        out = [a + k * b for a, b in zip(out, v)]
    return tuple(out)


def cross(a, b):
    """Vector product."""
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    """The vector at length one, or None for a vanishing one."""
    n = math.sqrt(sum(c * c for c in a))
    return tuple(c / n for c in a) if n > 1e-12 else None


# Crest and keel on the centre line. PHOTO: silhouette of stbd_side and manston on the plane x = 0; ahead of 1.8 m also FIG5.
CREST = [(0.37, 0.322), (0.45, 0.388), (0.55, 0.436), (0.70, 0.475), (1.0, 0.512), (1.4, 0.548), (1.84, 0.578), (2.25, 0.605), (2.72, 0.640),
         (2.98, 0.840), (3.09, 0.865), (4.16, 0.863), (4.5, 0.850), (5.0, 0.823), (5.5, 0.793), (6.0, 0.758), (6.5, 0.718), (7.05, 0.677), (8.09, 0.640)]
KEEL = [(0.37, -0.322), (0.6, -0.385), (0.95, -0.452), (1.3, -0.487), (1.84, -0.497), (3.2, -0.492), (3.8, -0.470), (4.45, -0.418), (5.0, -0.326), (5.5, -0.234),
        (6.0, -0.141), (6.5, -0.048), (7.0, 0.050), (7.4, 0.132), (7.62, 0.180), (8.09, 0.258)]
HALF = [(0.37, 0.322), (0.6, 0.352), (0.9, 0.382), (1.3, 0.408), (1.84, 0.425), (2.4, 0.432), (3.6, 0.430), (4.4, 0.402), (5.0, 0.362), (5.55, 0.322), (6.5, 0.240),
        (7.45, 0.155), (7.8, 0.105), (8.09, 0.055)]  # PLAN and FIG5; PHOTO 0.459 at 2.26 m includes the cover's raised edge
# Half sections as (share of the half width, share of the height from the top), eleven matching points each. FIG5.
ROUND = [(math.sin(math.pi * k / 10), (1 - math.cos(math.pi * k / 10)) / 2) for k in range(11)]
FORMS = [
    (0.37, ROUND),
    (1.15, [(0, 0), (.25, .01), (.48, .04), (.69, .09), (.83, .20), (.93, .36), (.985, .55), (1, .70), (.94, .86), (.64, .965), (0, 1)]),
    (2.00, [(0, 0), (.25, .01), (.48, .04), (.70, .12), (.88, .25), (.95, .37), (.985, .55), (1, .72), (.90, .88), (.55, .97), (0, 1)]),
    (2.72, [(0, 0), (.25, .01), (.48, .04), (.70, .12), (.88, .25), (.95, .37), (.985, .55), (1, .72), (.90, .88), (.55, .97), (0, 1)]),
    (3.09, [(0, 0), (.20, .0), (.36, .003), (.43, .022), (.57, .14), (.72, .308), (.89, .517), (1, .70), (.93, .87), (.60, .97), (0, 1)]),
    (3.90, [(0, 0), (.20, .0), (.36, .003), (.43, .022), (.57, .14), (.73, .308), (.89, .517), (1, .70), (.93, .87), (.60, .97), (0, 1)]),
    (4.45, [(0, 0), (.20, .015), (.39, .06), (.60, .17), (.78, .335), (.90, .52), (.97, .69), (1, .80), (.90, .915), (.55, .98), (0, 1)]),
    (5.55, [(0, 0), (.25, .015), (.50, .09), (.72, .22), (.88, .38), (.97, .53), (1, .66), (.96, .79), (.80, .90), (.45, .975), (0, 1)]),
    (8.09, [(0, 0), (.25, .015), (.50, .08), (.72, .20), (.88, .36), (.97, .52), (1, .66), (.96, .79), (.80, .90), (.45, .975), (0, 1)]),
]
ARCH = 0.030  # the deck arches this far above the hood's rear lower corners
SILL, HOOD_FRONT, HOOD_REAR = 0.447, 2.72, (3.81, 4.13)  # PHOTO RGL, FPWS, MASTB
SIDES = 60  # columns round the hull
DECK = 8  # columns of each half that cross the opening under the hood
FINE = 6  # points of a half section for each column


def spline(points, count):
    """Smooth curve through points, sampled `count` times per piece."""
    out = []
    for i in range(len(points) - 1):
        a, b, c, d = points[max(i - 1, 0)], points[i], points[i + 1], points[min(i + 2, len(points) - 1)]
        for k in range(count):
            t = k / count
            out.append(tuple(0.5 * (2 * q + (r - p) * t + (2 * p - 5 * q + 4 * r - w) * t * t + (3 * q - p - 3 * r + w) * t**3) for p, q, r, w in zip(a, b, c, d)))
    return out + [points[-1]]


CURVES = [(s, spline([(-f[1][0], f[1][1])] + f + [(-f[-2][0], f[-2][1])], FINE * SIDES // 20)[FINE * SIDES // 20: -(FINE * SIDES // 20)]) for s, f in FORMS]


import cockpit  # noqa: E402  the cockpit needs the names above; this module needs only its tub


def half_section(s):
    """Right half of the hull outline as (x, z) from top to bottom."""
    top, bottom, half = pchip(CREST, s), pchip(KEEL, s), pchip(HALF, s)
    i = max(0, min(len(CURVES) - 2, sum(s >= c[0] for c in CURVES) - 1))
    (a, p), (b, q) = CURVES[i], CURVES[i + 1]
    t = min(1.0, max(0.0, (s - a) / (b - a)))
    t = t * t * (3 - 2 * t)
    return [(half * max(0.0, u[0] + (v[0] - u[0]) * t), top - (top - bottom) * (u[1] + (v[1] - u[1]) * t)) for u, v in zip(p, q)]


def cut_height(s):
    """Height of the hull opening below the hood, or None where the deck is closed."""
    if HOOD_FRONT < s < HOOD_REAR[1]:
        return SILL + (pchip(CREST, HOOD_REAR[1]) - ARCH - SILL) * max(0.0, (s - HOOD_REAR[0]) / (HOOD_REAR[1] - HOOD_REAR[0]))
    return None


def crossing(half, height):
    """Fractional index at which a half section passes below a height."""
    k = max(1, next(i for i, p in enumerate(half) if p[1] < height))
    return k - 1 + min(1.0, max(0.0, (half[k - 1][1] - height) / max(half[k - 1][1] - half[k][1], 1e-9)))


def hull_ring(s, grow=0.0):
    """Closed fuselage section; under the hood it is cut level with the sill."""
    half, cut = half_section(s), cut_height(s)
    if grow:
        half = [(x * (1 + grow / max(pchip(HALF, s), 0.05)), z + grow * (1 - 2 * k / (len(half) - 1))) for k, (x, z) in enumerate(half)]
    if s >= HOOD_FRONT:  # behind the hood the columns keep the places they have at its rear end
        count, last = SIDES // 2 - DECK, len(half) - 1
        at = crossing(half, cut) if cut is not None else crossing(half, SILL) if s == HOOD_FRONT else crossing(half_section(HOOD_REAR[1]), cut_height(HOOD_REAR[1] - 1e-6))
        along = lambda i: tuple(p + (q - p) * (i - min(int(i), last - 1)) for p, q in zip(half[min(int(i), last - 1)], half[min(int(i), last - 1) + 1]))
        rest = [along(at + (last - at) * i / count) for i in range(count + 1)]
        deck = [(rest[0][0] * i / DECK, cut) if cut is not None else along(at * i / DECK) for i in range(DECK)]
        if cockpit.TUB[0] < s < cockpit.TUB[1]:
            deck = cockpit.tub_half(s, rest[0][0])[:DECK]
        half = deck + rest
    else:
        half = half[::FINE]
    y = ORIGIN_S - s
    return [(x, y, z) for x, z in half] + [(-x, y, z) for x, z in half[-2::-1]]


def hull_x(s, z):
    """Half width of the hull at a height."""
    half = half_section(s)
    for (x0, z0), (x1, z1) in zip(half, half[1:]):
        if z1 <= z <= z0:
            return x0 + (x1 - x0) * (z0 - z) / max(z0 - z1, 1e-9)
    return 0.0


COWL_JOINT, GUN_COWL_REAR, FIREWALL = 1.88, 2.72, 2.26  # PHOTO FPRU, FPWS; the joint from manston and stbd_side
COOLER = [(1.08, 0.236, -0.450, -0.532), (1.15, 0.242, -0.440, -0.570), (1.3, 0.250, -0.440, -0.588), (1.5, 0.250, -0.440, -0.582), (1.7, 0.240, -0.440, -0.558),
          (1.84, 0.215, -0.440, -0.530), (1.98, 0.19, -0.44, -0.487)]  # s, half width, top, bottom: PHOTO front_gear and manston, FIG5


def circle(s, radius, z=0.0, count=48):
    """Closed round section."""
    return [(radius * math.sin(2 * math.pi * (i % count) / count), ORIGIN_S - s, z + radius * math.cos(2 * math.pi * (i % count) / count)) for i in range(count + 1)]


def rounded(s, half, top, bottom, corner, count=5, rake=0.0):
    """Closed rectangle with rounded corners across the fuselage; `rake` carries the lower edge aft."""
    mid, tall = (top + bottom) / 2, (top - bottom) / 2
    r, ring = min(corner, half * 0.98, tall * 0.98), []
    for q, (cx, cz) in enumerate(((1, 1), (1, -1), (-1, -1), (-1, 1))):
        for i in range(count + 1):
            a = math.pi / 2 * (q + i / count)
            z = mid + cz * (tall - r) + r * math.cos(a)
            ring.append((cx * (half - r) + r * math.sin(a), ORIGIN_S - s - rake * (top - z) / (top - bottom), z))
    return ring + [ring[0]]


def in_cover(z, s):
    """Whether a point of the hull aft of the joint belongs to the detachable covers."""
    return (s < GUN_COWL_REAR and z > 0.425) or (s < FIREWALL and z > -0.137)


def fuselage():
    """Hull, engine cowling, oil cooler and spinner."""
    hull, cowl = Part("Fuselage/Hull", "cabin_exterior", "Skin"), Part("Fuselage/Cowling", "cabin_exterior", "Cowl")
    steps = lambda a, b, n: [a + (b - a) * i / n for i in range(n + 1)]
    fore = [0.37 + 0.33 * (i / 8) ** 1.6 for i in range(8)] + steps(0.70, COWL_JOINT - 0.003, 20)
    lip = [hull_ring(0.38, -0.035), hull_ring(0.375, -0.012)]
    cowl.solid(lip + [hull_ring(s) for s in fore], ends="Dark")
    aft = steps(COWL_JOINT + 0.003, FIREWALL, 6) + steps(FIREWALL, GUN_COWL_REAR, 6)[1:]
    aft += [GUN_COWL_REAR + 1e-6] + steps(2.80, 2.96, 3) + [2.985] + steps(3.05, 3.44, 5) + [3.47, 3.55, 3.63, 3.70, 3.76, cockpit.TUB[1] - 1e-6, cockpit.TUB[1] + 1e-6, HOOD_REAR[0]] + steps(HOOD_REAR[0], HOOD_REAR[1] - 1e-6, 8)[1:] + [HOOD_REAR[1] + 1e-6] + steps(4.2, 7.0, 36) + steps(7.05, 8.09, 16)
    rows = [hull_ring(s) for s in aft]

    def zone(i, j):
        s = (aft[i] + aft[i + 1]) / 2
        z = sum(rows[i + a][j + b][2] for a in (0, 1) for b in (0, 1)) / 4
        if min(j, SIDES - 1 - j) < DECK and aft[i] == GUN_COWL_REAR:
            return "Open"  # the footwell closes this step
        if cut_height(s) is not None and min(j, SIDES - 1 - j) < DECK:
            return "Cockpit"
        if in_cover(z, s):
            return "Cowl"
        return None

    hull.solid(rows, zone=zone, ends="Dark")
    k = aft.index(GUN_COWL_REAR)
    around = lambda ring: ring[-1 - DECK:-1] + ring[:DECK + 1]
    hull.grid(cockpit.footwell(around(rows[k]), around(rows[k + 1])), zone=lambda i, j: "Cockpit")
    cowl.ghost([hull_ring(fore[-1]), hull_ring(aft[0])])
    hull.ghost([hull_ring(fore[-1]), hull_ring(aft[0])])
    cooler = Part("Fuselage/OilCooler", "cabin_exterior", "Cowl")
    ring = [rounded(s, h, t, b, 0.05, rake=max(0.0, 0.07 * (1.3 - s) / 0.22)) for s, h, t, b in COOLER]
    cooler.grid([rounded(1.19, 0.20, -0.470, -0.552, 0.02), rounded(1.085, 0.222, -0.462, -0.524, 0.03, rake=0.07)] + ring, zone=lambda i, j: "Dark" if i == 0 else None)
    cooler.cap(rounded(1.19, 0.20, -0.470, -0.552, 0.02), True, "Dark")
    cooler.cap(ring[-1], False)
    return [hull, cowl, cooler]


SPINNER = [(0.0, 0.060), (0.0, 0.086), (0.012, 0.106), (0.04, 0.137), (0.09, 0.180), (0.16, 0.228), (0.24, 0.274), (0.31, 0.304), (0.355, 0.316)]  # PHOTO, FIG5
PROP_S = 0.20  # PHOTO: blade axis in manston
