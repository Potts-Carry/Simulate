"""Cuts paint boundaries into the skins: camouflage and underside as zones, markings as thin lifted pieces of the same skin."""
import json
import math

import inlay
import shape

DESIGN = json.loads((shape.DESIGN / "paint.json").read_text(encoding="utf-8"))
PAINTS = (None, "SkinBrown", "SkinLower", "SkinPort")
LIFT = 0.0025  # metres between a marking and the skin under it
PORT_UNDER = ("Wing/LeftPanel", "Wing/LeftFlap", "Wing/LeftAileron", "Wing/LeftFillet", "Cooling/OilCooler", "Cooling/OilCoolerFairing", "Gear/LeftCover", "Wing/LeftGunFairing1", "Wing/LeftGunFairing2")


def rounded(corners, turns=2):
    """A closed outline with its corners cut away evenly (Chaikin)."""
    for _ in range(turns):
        corners = [tuple(p[k] * a + q[k] * (1 - a) for k in (0, 1)) for p, q in zip(corners, corners[1:] + corners[:1]) for a in (0.75, 0.25)]
    return corners


def polygon(corners):
    """Signed distance to a closed outline, negative inside."""
    edges = [(a, b, (b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2) for a, b in zip(corners, corners[1:] + corners[:1])]

    def distance(u, v):
        best, inside = math.inf, False
        for (ax, ay), (bx, by), size in edges:
            t = min(1.0, max(0.0, ((u - ax) * (bx - ax) + (v - ay) * (by - ay)) / size)) if size else 0.0
            best = min(best, (u - ax - t * (bx - ax)) ** 2 + (v - ay - t * (by - ay)) ** 2)
            if (ay > v) != (by > v) and u < ax + (v - ay) * (bx - ax) / (by - ay):
                inside = not inside
        return -math.sqrt(best) if inside else math.sqrt(best)

    return distance


def circle(u0, v0, radius):
    """Signed distance to a disc."""
    return lambda u, v: math.hypot(u - u0, v - v0) - radius


def stroke(points, width):
    """Signed distance to a line of even width with round ends."""
    runs = [(a, b, (b[0] - a[0]) ** 2 + (b[1] - a[1]) ** 2) for a, b in zip(points, points[1:])]

    def distance(u, v):
        best = math.inf
        for (ax, ay), (bx, by), size in runs:
            t = min(1.0, max(0.0, ((u - ax) * (bx - ax) + (v - ay) * (by - ay)) / size)) if size else 0.0
            best = min(best, math.hypot(u - ax - t * (bx - ax), v - ay - t * (by - ay)))
        return best - width / 2

    return distance


def union(*shapes):
    """Everything inside any of the shapes."""
    return lambda u, v: min(f(u, v) for f in shapes)


def both(*shapes):
    """What lies inside all of the shapes."""
    return lambda u, v: max(f(u, v) for f in shapes)


def side_map(p):
    """Station and height, for hull, fin and rudder."""
    return shape.ORIGIN_S - p[1], p[2]


def plan_map(p):
    """Span and station, for wing and tailplane."""
    return abs(p[0]), shape.ORIGIN_S - p[1]


def hull_map(side):
    """Map to station and height; over the nose deck the pattern runs across at a slant, so that both sides meet on the centreline (ESTIMATE)."""
    def place(p):
        s, z = side_map(p)
        if s > 3.3 or z < 0.1:
            return s, z
        near = max(0.0, 1 - abs(p[0]) / (0.75 * shape.HALF(s)))
        return s - side * 0.39 * near * min(1.0, (3.3 - s) / 0.4), z

    return place


def _parts_of(tri, f, step, out):
    """Splits a triangle along the zero line of `f`, after halving it down to `step` near that line."""
    d = [f(p) for p in tri]
    sizes = [math.dist(tri[k], tri[(k + 1) % 3]) for k in range(3)]
    longest = max(sizes)
    if min(map(abs, d)) > longest:
        out.append((list(tri), d[0] < 0))
        return
    if longest > step:
        k = sizes.index(longest)
        a, b, c = tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]
        middle = tuple((x + y) / 2 for x, y in zip(a, b))
        halves = []
        _parts_of((a, middle, c), f, step, halves)
        _parts_of((middle, b, c), f, step, halves)
        flags = {flag for _, flag in halves}
        out += halves if len(flags) == 2 else [(list(tri), flags.pop())]
        return
    if all(x <= 0 for x in d) or all(x >= 0 for x in d):
        out.append((list(tri), sum(d) < 0))
        return
    inside, outside = [], []
    for k in range(3):
        p, q, a, b = tri[k], tri[(k + 1) % 3], d[k], d[(k + 1) % 3]
        if a <= 0:
            inside.append(p)
        if a >= 0:
            outside.append(p)
        if a * b < 0:
            if q < p:  # the same arithmetic from both sides of a shared edge
                p, q, a, b = q, p, b, a
            middle = tuple(x + (y - x) * a / (a - b) for x, y in zip(p, q))
            inside.append(middle)
            outside.append(middle)
    out += [(ring, flag) for ring, flag in ((inside, True), (outside, False)) if len(ring) > 2]


def cut(part, jobs):
    """Paints `(material, distance, map, side, step, eligible)` in turn; `side` keeps to one side of the airframe."""
    faces = [(tuple(part.v[i] for i in t), part.zone.get(k)) for k, t in enumerate(part.t)]
    touched = set()
    for material, distance, to_map, side, step, eligible in jobs:
        known, after = {}, []

        def f(p):
            if p not in known:
                known[p] = distance(*to_map(p))
            return known[p]

        for poly, zone in faces:
            if zone not in eligible or (side and sum(p[0] for p in poly) * side < 0):
                after.append((poly, zone))
                continue
            for tri in [poly] if len(poly) == 3 else [(poly[0], poly[k], poly[k + 1]) for k in range(1, len(poly) - 1)]:
                pieces = []
                _parts_of(tri, f, step, pieces)
                if len(pieces) == 1:
                    after.append((tri, material if pieces[0][1] else zone))
                    continue
                for ring, flag in pieces:
                    touched.update(ring)
                    after.append((tuple(ring), material if flag else zone))
        faces = after
    if touched:
        inlay._rebuild(part, [(list(p), z) for p, z in faces], touched)
    else:
        part.zone = {k: z for k, (_, z) in enumerate(faces) if z}
    return part


def seam(u, v):
    """Height over the edge of the underside paint on the hull."""
    return v - shape.lerp(DESIGN["underside_edge"]["points"], u)


def camouflage(parts):
    """Two-colour upper pattern, underside paint and the separately coloured port wing underside."""
    for part in parts:
        if part.name in PORT_UNDER:
            part.zone = {k: "SkinPort" if part.zone.get(k, part.mat) == "SkinLower" else part.zone.get(k) for k in range(len(part.t))}
            part.zone = {k: z for k, z in part.zone.items() if z}
        if part.mat != "Skin":
            continue
        surface = {"Tail/Rudder": "rudder", "Fuselage/Mast": None}.get(part.name, "hull")
        if part.name.startswith("Wing/") and "Fillet" not in part.name:
            surface = "wing"
        elif "Tailplane" in part.name or "Elevator" in part.name:
            surface = "tail"
        elif part.name == "Tail/Fin":
            surface = "fin"
        jobs = []
        if surface == "hull" and "Fillet" not in part.name:
            jobs.append(("SkinLower", seam, side_map, 0, 0.05, (None,)))
        to_map = plan_map if surface in ("wing", "tail") else None if surface == "hull" else side_map
        for word, side in (("port", -1), ("starboard", 1)):
            for outline in DESIGN["brown"].get(surface, {}).get(word, []):
                jobs.append(("SkinBrown", polygon(rounded([tuple(p) for p in outline])), to_map or hull_map(side), side, 0.05, (None,)))
        cut(part, jobs)
    return parts


def lifted(part, name, jobs):
    """Markings on one painted skin, one piece per colour, resting just above it."""
    copy = shape.Part(part.name, part.role, part.mat)
    copy.v, copy.t, copy.zone = list(part.v), list(part.t), dict(part.zone)
    cut(copy, jobs)
    normal = {}
    for t in copy.t:
        a, b, c = (copy.v[i] for i in t)
        u, w = [q - p for p, q in zip(a, b)], [q - p for p, q in zip(a, c)]
        area = (u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0])
        for p in (a, b, c):
            total = normal.setdefault(tuple(round(k, 5) for k in p), [0.0] * 3)
            for k in range(3):
                total[k] += area[k]

    def rise(p):
        n = normal.get(tuple(round(k, 5) for k in p), (0, 0, 0))
        size = math.sqrt(sum(k * k for k in n)) or 1.0
        return tuple(a + LIFT * b / size for a, b in zip(p, n))

    high, out = [rise(p) for p in copy.v], []
    for material in dict.fromkeys(j[0] for j in jobs):
        piece = shape.Part(f"Markings/{name}{material}", "cabin_exterior", material)
        piece.v, piece.whole = high, copy.t
        piece.t = [t for k, t in enumerate(copy.t) if copy.zone.get(k) == material]
        if piece.t:
            out.append(piece)
    return out
