"""Openings and joints cut into the skins: wheel wells, gun troughs, cooling slots, covers and doors.

Positions are photo rays met with the hull or wing, from stbd_side, low_front, dg200_flight, port_front_quarter and
stbd_front_quarter (see design/airframe.json, `openings`). No joint is drawn on the rear fuselage: the photographs show none there.
"""
import math

import details
import skin
import wing
from shape import ORIGIN_S, Part, cross, half_section, hull_x, unit

LINE = 0.004  # ESTIMATE: every joint is thinner than one photograph pixel
WELL = (1.505, 2.420, 0.345, 1.850)  # centre x and s, radius, straight outer edge: PHOTO dg200_flight, low_front; shape 1190


def roof(x, s):
    """Height of the upper hull skin at a distance from the centre line."""
    half = half_section(s)
    for (x0, z0), (x1, z1) in zip(half, half[1:]):
        if x0 <= abs(x) <= x1:
            return z0 + (z1 - z0) * (abs(x) - x0) / max(x1 - x0, 1e-9)
    return half[0][1]


def side_point(side, s, z):
    """Point of the hull side at a height."""
    return (side * hull_x(s, z), ORIGIN_S - s, z)


def top_point(x, s):
    """Point of the hull top."""
    return (x, ORIGIN_S - s, roof(x, s))


def normal_at(place, a, b, away):
    """Outward normal of a surface `place(a, b)`, turned towards the direction `away`."""
    p, q, r = place(a, b), place(a + 0.01, b), place(a, b + 0.01)
    n = unit(cross(tuple(u - v for u, v in zip(q, p)), tuple(u - v for u, v in zip(r, p))))
    return n if sum(u * v for u, v in zip(n, away)) > 0 else tuple(-c for c in n)


def recess(cutter, ring, axis, depth, name, material, only=None, below=0.05):
    """Cuts a convex opening and gives it a flat-bottomed pocket."""
    taken = cutter.cut(skin.prism(ring, axis, below), ring, only=only)
    return skin.bay(taken, lambda p: tuple(c - depth * a for c, a in zip(p, axis)), name, material, Part)


def joint(cutter, path, axis, width=LINE, material="Line"):
    """Cuts one joint line; `axis` is a direction or a function of a point."""
    for a, b in zip(path, path[1:]):
        way = axis(a) if callable(axis) else axis
        cutter.cut(skin.strip(a, b, way, width), (a, b), material, only=("Skin", "SkinLower", "Cowl"))


def along(place, *corners, step=0.05):
    """Points of a surface along straight pieces between corners given as its two coordinates."""
    out = [place(*corners[0])]
    for a, b in zip(corners, corners[1:]):
        n = max(1, math.ceil(math.dist(a, b) / step))
        out += [place(*(p + (q - p) * i / n for p, q in zip(a, b))) for i in range(1, n + 1)]
    return out


def hull_of(points):
    """Convex outline round points of a plane."""
    points, chains = sorted(points), []
    for row in (points, points[::-1]):
        chain = []
        for p in row:
            while len(chain) > 1 and (chain[-1][0] - chain[-2][0]) * (p[1] - chain[-2][1]) <= (chain[-1][1] - chain[-2][1]) * (p[0] - chain[-2][0]):
                chain.pop()
            chain.append(p)
        chains += chain[:-1]
    return chains


def softened(ring, corners):
    """A ring with a curve in place of each corner in `corners`, which gives its reach along both sides."""
    out = []
    for before, at, after in zip(ring[-1:] + ring[:-1], ring, ring[1:] + ring[:1]):
        if at not in corners:
            out.append(at)
            continue
        ends = [tuple(c + (e - c) * min(0.45, corners[at] / math.dist(at, end)) for c, e in zip(at, end)) for end in (before, after)]
        for t in (k / 8 for k in range(9)):
            out.append(tuple((1 - t) ** 2 * p + 2 * t * (1 - t) * c + t * t * q for p, c, q in zip(ends[0], at, ends[1])))
    return out


def wells(cutters, side, word):
    """Wheel well and leg trough in the lower wing skin, with ribs under the roof."""
    x0, s0, r, edge = WELL
    round_part = [(x0 + r * math.sin(a), s0 + r * math.cos(a)) for a in (2 * math.pi * i / 64 for i in range(64))]
    corners = {(edge, s0 - 0.18): 0.05, (edge, s0 + 0.21): 0.10}  # PHOTO stbd_low: straight outboard edge, the rear corner rounder
    ring = [wing.point_at(side, x, s) for x, s in softened(hull_of(round_part + list(corners)), corners)]
    outline = lambda d, w: details.stow(details.cover_point(d, w, 0.0))
    leg = (((0.02, 0.112), (0.35, 0.077), (0.35, -0.108), (0.02, -0.159)), ((0.35, 0.077), (0.72, 0.062), (0.72, -0.106), (0.35, -0.108)))
    troughs = [[wing.point_at(side, max(p[0], wing.ROOT_X + 0.006), ORIGIN_S - p[1]) for p in (outline(*q) for q in quad)] for quad in leg]
    cutter, down = cutters[f"Wing/{word}Panel"], (side * wing.DIHEDRAL, 0.0, -1.0)
    down = unit(down)
    taken = [piece for shape in (ring, *troughs) for piece in cutter.cut(skin.prism(shape, down, 0.08, 0.08), shape, only=("SkinLower",))]

    def sink(p):
        x, s = abs(p[0]), ORIGIN_S - p[1]
        return (p[0], p[1], max(p[2] + 0.02, wing.skin_z(x, s, 1) - 0.014))

    bay = skin.bay(taken, sink, f"Wing/{word}Well", "Interior", Part)
    ribs = Part(f"Wing/{word}WellRibs", "cabin_exterior", "Interior")
    for x in (x0 - 0.13, x0 + 0.13):  # two stiffeners across the roof: photo of W.Nr 1190
        reach = math.sqrt(r * r - (x - x0) ** 2) - 0.01
        ends = [(side * x, ORIGIN_S - s, wing.skin_z(x, s, 1) - 0.022) for s in (s0 - reach, s0, s0 + reach)]
        for a, b in zip(ends, ends[1:]):
            ribs.box(a, b, 0.020, 0.018)
    return [bay, ribs]


def wing_items(cutters, side, word):
    """Cannon port, drum blister, tip joint and ejection slot of the wing guns."""
    out, panel = [], cutters[f"Wing/{word}Panel"]
    x, s = 2.06, wing.lead(2.06)
    z = wing.point(x, 0.0, 1)[2]
    barrel = Part(f"Wing/{word}Cannon", "wing_hardware", "Dark")  # PHOTO low_front: the muzzle just clears the leading edge
    barrel.tube([(side * x, ORIGIN_S - s - 0.08, z), (side * x, ORIGIN_S - s + 0.012, z)], [0.020, 0.020], 16)
    lip = Part(f"Wing/{word}CannonPort", "wing_hardware", "Dark")
    lip.tube([(side * x, ORIGIN_S - s - 0.05, z), (side * x, ORIGIN_S - s + 0.002, z)], [0.036, 0.034], 24)
    blister = Part(f"Wing/{word}Blister", "wing_hardware", "SkinLower")  # size and place: 1190 and low_front
    rows, (cx, front, back, half, deep) = [], (2.115, 2.29, 2.93, 0.205, 0.060)
    for i in range(21):
        t = (1 - math.cos(math.pi * i / 20)) / 2
        st = front + (back - front) * t
        fat = (4 * t * (1 - t)) ** 0.45
        row = []
        for j in range(17):
            u = -1 + 2 * j / 16
            bx = cx + half * max(fat, 0.02) * u
            row.append((side * bx, ORIGIN_S - st, wing.skin_z(bx, st, -1) + 0.004 - (deep + 0.004) * math.sqrt(max(fat, 0.0)) * math.sqrt(max(0.0, 1 - u * u))))
        rows.append(row)
    blister.grid(rows, side > 0)
    out += [barrel, lip, blister]
    low = lambda a, b: wing.point_at(side, a, b)
    down = unit((side * wing.DIHEDRAL, 0.0, -1.0))
    joint(panel, along(low, (2.02, 3.05), (2.20, 3.05), (2.20, 3.11), (2.02, 3.11), (2.02, 3.05)), down)  # case chute cover, place ESTIMATE from low_front
    return out


def cowl_items(cutters, side, word):
    """Joints, slots and gun troughs of the engine cowling on one side."""
    out, cowl, hull = [], cutters["Fuselage/Cowling"], cutters["Fuselage/Hull"]
    flank = lambda s, z: side_point(side, s, z)
    out_at = lambda p: normal_at(flank, ORIGIN_S - p[1], p[2], (side, 0, 0))
    top = lambda x, s: top_point(side * x, s)
    up_at = lambda x, s: normal_at(top, x, s, (0, 0, 1))
    for path in (((0.385, -0.055), (1.875, -0.055)), ((0.68, -0.050), (0.68, 0.045), (1.76, 0.045), (1.76, -0.050)), ((0.45, -0.205), (1.875, -0.205)), ((1.139, -0.055), (1.139, 0.30)),
                 ((0.52, -0.05), (0.52, 0.08), (0.505, 0.11), (0.455, 0.12), (0.405, 0.11), (0.39, 0.08), (0.39, -0.05))):
        joint(cowl, along(flank, *path), out_at)
    joint(hull, along(flank, (1.885, -0.205), (1.94, -0.205)), out_at)
    joint(hull, along(flank, (2.72, 0.425), (2.26, 0.425), (2.26, -0.137), (1.885, -0.137)), out_at)
    chin = [flank(0.894, -0.225), flank(0.896, -0.311), flank(0.897, -0.378)]
    joint(cowl, chin, out_at)
    for s, z0, z1 in ((0.535, -0.050, 0.055), (1.73, -0.050, 0.055)):  # fasteners
        joint(cowl, along(flank, (s, z0), (s, z1)), out_at, 0.014, "Metal")
    joint(hull, along(flank, (2.052, -0.120), (2.052, -0.010)), out_at, 0.014, "Metal")
    ring = [top(*p) for p in ((0.044, 0.541), (0.077, 0.619), (0.148, 0.609), (0.192, 0.585), (0.183, 0.544), (0.119, 0.535))]
    out.append(recess(cowl, ring, up_at(0.12, 0.575), 0.035, f"Fuselage/{word}CoolingSlot", "Dark"))
    # gun trough: a half round that shallows forward, and the muzzle slot behind it
    groove = [(0.172, 0.70), (0.158, 0.70), (0.185, 1.47), (0.270, 1.47)]
    ring, axis = [top(*p) for p in groove], up_at(0.215, 1.2)
    taken = cowl.cut(skin.prism(ring, axis, 0.06, 0.06), ring)
    taken = [piece for poly in taken for piece in skin.refine(poly, 0.012)]

    def sink(p):
        s = ORIGIN_S - p[1]
        t = min(1.0, max(0.0, (s - 0.70) / 0.77))
        inner, outer = 0.158 + 0.027 * t, 0.172 + 0.098 * t
        u = min(1.0, abs((abs(p[0]) - (inner + outer) / 2) / ((outer - inner) / 2)))
        deep = 0.002 + 0.040 * t * math.sqrt(1 - u * u)
        return tuple(c - deep * a for c, a in zip(p, axis))

    out.append(skin.bay(taken, sink, f"Fuselage/{word}GunTrough", "Cowl", Part))
    ring = [top(*p) for p in ((0.196, 1.472), (0.186, 1.50), (0.190, 1.54), (0.215, 1.57), (0.245, 1.565), (0.268, 1.53), (0.270, 1.49), (0.262, 1.472))]
    out.append(recess(cowl, ring, up_at(0.23, 1.5), 0.055, f"Fuselage/{word}GunSlot", "Dark"))
    barrel = Part(f"Fuselage/{word}Barrel", "cabin_exterior", "Metal")
    a, b = top(0.226, 1.60), top(0.224, 1.40)
    barrel.tube([tuple(p + q for p, q in zip(e, (0, 0, d))) for e, d in ((a, -0.034), (b, -0.017))], [0.013, 0.013], 12)
    out.append(barrel)
    belly = lambda x, s: (side * x, ORIGIN_S - s, -roof_below(x, s))
    ring = [belly(*p) for p in ((0.045, 0.42), (0.045, 0.56), (0.065, 0.58), (0.120, 0.57), (0.135, 0.54), (0.135, 0.44), (0.115, 0.41), (0.065, 0.405))]
    out.append(recess(cowl, ring, normal_at(belly, 0.09, 0.49, (0, 0, -1)), 0.05, f"Fuselage/{word}ChinSlot", "Dark"))
    ring = [flank(1.94 + 0.018 * math.cos(a), 0.32 + 0.018 * math.sin(a)) for a in (2 * math.pi * i / 16 for i in range(16))]
    out.append(recess(hull, ring, out_at(ring[0]), 0.03, f"Fuselage/{word}ScoopHole", "Dark"))
    scoop = Part(f"Fuselage/{word}Scoop", "cabin_exterior", "SkinLower")
    rows = []
    for i in range(13):
        t = i / 12
        s, fat = 1.99 + 0.19 * t, 0.020 * (math.sin(math.pi * min(1.0, 0.12 + t * 0.88)) ** 0.6 if t < 1 else 0.0)
        c, n = flank(s, 0.32), out_at(flank(s, 0.32))
        rows.append([tuple(q + fat * math.cos(a) * m - 0.002 * m + (0, 0, fat * 1.05 * math.sin(a))[k] for k, (q, m) in enumerate(zip(c, n))) for a in (2 * math.pi * (j % 16) / 16 for j in range(17))])
    scoop.solid(rows, side < 0, ends="Dark")
    return out + [scoop]


def roof_below(x, s):
    """Depth of the lower hull skin under the propeller axis at a distance from the centre line."""
    half = half_section(s)[::-1]
    for (x0, z0), (x1, z1) in zip(half, half[1:]):
        if x0 <= abs(x) <= x1:
            return -(z0 + (z1 - z0) * (abs(x) - x0) / max(x1 - x0, 1e-9))
    return -half[0][1]


def single_items(cutters):
    """Items found on one side only."""
    cowl, hull, out = cutters["Fuselage/Cowling"], cutters["Fuselage/Hull"], []
    port, starboard = (lambda s, z: side_point(-1, s, z)), (lambda s, z: side_point(1, s, z))
    ring = [port(*p) for p in ((1.741, 0.242), (1.741, 0.258), (1.872, 0.258), (1.872, 0.242))]
    out.append(recess(cowl, ring, normal_at(port, 1.8, 0.25, (-1, 0, 0)), 0.03, "Fuselage/PortSlot", "Dark"))
    for n, (s0, s1, z0, z1) in enumerate(((1.938, 1.952, 0.166, 0.268), (1.962, 1.978, -0.05, 0.11))):  # PHOTO stbd_side
        ring = [starboard(*p) for p in ((s0, z0), (s0, z1), (s1, z1), (s1, z0))]
        out.append(recess(hull, ring, normal_at(starboard, s0, (z0 + z1) / 2, (1, 0, 0)), 0.02, f"Fuselage/StarboardSlot{n + 1}", "Dark"))
    joint(cowl, along(starboard, (1.67, -0.05), (1.67, 0.26), (1.75, 0.26), (1.75, -0.05)), lambda p: normal_at(starboard, ORIGIN_S - p[1], p[2], (1, 0, 0)))
    ring = [top_point(*p) for p in ((-0.16, 2.00), (-0.16, 2.035), (-0.02, 2.035), (-0.02, 2.00))]
    out.append(recess(hull, ring, (0.0, 0.0, 1.0), 0.03, "Fuselage/DeckSlot", "Dark"))
    for side, word in ((1, "Right"), (-1, "Left")):  # lifting tube through the rear fuselage: PHOTO stbd_side; the port end is ASSUMED
        flank = lambda s, z, side=side: side_point(side, s, z)
        ring = [flank(7.054 + 0.020 * math.cos(a), 0.318 + 0.020 * math.sin(a)) for a in (2 * math.pi * i / 16 for i in range(16))]
        out.append(recess(hull, ring, normal_at(flank, 7.054, 0.318, (side, 0, 0)), 0.04, f"Fuselage/{word}LiftTube", "Dark"))
    return out


def cut(parts):
    """Cuts everything; returns the finished faces by part name and the parts behind the openings."""
    names = ("Fuselage/Hull", "Fuselage/Cowling", "Wing/RightPanel", "Wing/LeftPanel")
    cutters = {p.name: skin.Skin(p) for p in parts if p.name in names}
    extra = single_items(cutters)
    for side, word in ((1, "Right"), (-1, "Left")):
        for make in (wells, wing_items, cowl_items):
            extra += make(cutters, side, word)
    return cutters, extra
