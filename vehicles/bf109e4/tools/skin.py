"""Cuts openings, joints and paint edges into finished skins without disturbing their shading.

A face is `[corners, material]`; a corner is (x, y, z, nx, ny, nz). Smooth normals are worked out on the uncut
part and carried along by every cut, so that a joint line or an opening leaves no step in the light around it.
"""
import collections
import math

CREASE = math.cos(math.radians(32))
CELL = 0.08


def cross(a, b):
    """Vector product."""
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    """The vector at length one, or None for a vanishing one."""
    n = math.sqrt(sum(c * c for c in a))
    return tuple(c / n for c in a) if n > 1e-12 else None


def dot(a, b):
    """Scalar product of the first three components."""
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def faces(part):
    """Faces of a part with smooth normals, split where faces meet at a crease. `part.ghosts` are the
    neighbouring skin's triangles: they take part in the shading and are not drawn."""
    key = lambda p: tuple(round(k, 5) for k in p)
    around, found = collections.defaultdict(list), []
    for i, tri in enumerate([[part.v[k] for k in t] for t in part.t] + part.ghosts):
        a, b, c = tri
        area = cross([b[k] - a[k] for k in range(3)], [c[k] - a[k] for k in range(3)])
        n = unit(area)
        if n is None or math.sqrt(dot(area, area)) < 1e-9:
            continue
        for p in tri:
            around[key(p)].append((area, n))
        if i < len(part.t):
            found.append((tri, n, part.zone.get(i, part.mat)))
    out = []
    for tri, n, paint in found:
        corners = []
        for p in tri:
            total = (0.0, 0.0, 0.0)
            for area, other in around[key(p)]:
                if dot(n, other) > CREASE:
                    total = (total[0] + area[0], total[1] + area[1], total[2] + area[2])
            corners.append(tuple(p) + (unit(total) or n))
        out.append([corners, paint])
    return out


def split(poly, value):
    """The pieces of a convex polygon where `value(corner)` is positive and where it is negative."""
    ahead, behind, values = [], [], [value(p) for p in poly]
    for i, p in enumerate(poly):
        q, a, b = poly[(i + 1) % len(poly)], values[i], values[(i + 1) % len(poly)]
        if a >= -1e-9:
            ahead.append(p)
        if a <= 1e-9:
            behind.append(p)
        if (a > 1e-9 and b < -1e-9) or (a < -1e-9 and b > 1e-9):
            if q < p:  # the same arithmetic from both sides of a shared edge
                p, q, a, b = q, p, b, a
            cut = tuple(c + (d - c) * a / (a - b) for c, d in zip(p, q))
            ahead.append(cut)
            behind.append(cut)
    return ahead, behind


def area(poly):
    """Twice the area of a polygon."""
    total = [0.0] * 3
    for p, q in zip(poly[1:], poly[2:]):
        total = [t + v for t, v in zip(total, cross([p[k] - poly[0][k] for k in range(3)], [q[k] - poly[0][k] for k in range(3)]))]
    return math.sqrt(sum(t * t for t in total))


def cells(points, pad=0.0):
    """Grid cells touched by the bounds of some points."""
    spans = [range(math.floor((min(p[k] for p in points) - pad) / CELL), math.floor((max(p[k] for p in points) + pad) / CELL) + 1) for k in range(3)]
    return [(i, j, k) for i in spans[0] for j in spans[1] for k in spans[2]]


def prism(ring, axis, below=0.05, above=0.05):
    """Inward planes round a convex ring of points, reaching `above` and `below` it along the outward `axis`."""
    middle = [sum(p[k] for p in ring) / len(ring) for k in range(3)]
    planes = []
    for p, q in zip(ring, ring[1:] + ring[:1]):
        n = unit(cross(axis, [b - a for a, b in zip(p, q)]))
        if n is None:
            continue
        if sum((m - a) * c for m, a, c in zip(middle, p, n)) < 0:
            n = tuple(-c for c in n)
        planes.append((n, dot(n, p)))
    high, low = max(dot(axis, p) for p in ring), min(dot(axis, p) for p in ring)
    return planes + [(tuple(axis), low - below), (tuple(-c for c in axis), -high - above)]


def strip(a, b, axis, width):
    """Inward planes round one straight joint line."""
    along = unit([q - p for p, q in zip(a, b)])
    side = unit(cross(along, axis))
    half = width / 2
    corner = lambda p, u, v: tuple(c + u * d + v * e for c, d, e in zip(p, along, side))
    return prism([corner(a, -half, -half), corner(b, half, -half), corner(b, half, half), corner(a, -half, half)], axis, 0.03, 0.03)


def refine(poly, fine):
    """Halves the longest side of a polygon until every side is shorter than `fine`."""
    done, todo = [], [poly]
    while todo:
        piece = todo.pop()
        sides = [math.dist(p[:3], q[:3]) for p, q in zip(piece, piece[1:] + piece[:1])]
        if max(sides) <= fine:
            done.append(piece)
            continue
        i = sides.index(max(sides))
        p, q = sorted((piece[i], piece[(i + 1) % len(piece)]))
        turned = piece[i + 1:] + piece[:i + 1]  # starts behind the long side and ends at its first corner
        middle = tuple((a + b) / 2 for a, b in zip(p, q))
        if len(turned) == 3:
            todo += [[middle, turned[0], turned[1]], [middle, turned[1], turned[2]]]
        else:
            half = len(turned) // 2
            todo += [[middle] + turned[:half + 1], [middle] + turned[half:]]
    return done


class Skin:
    """A part's faces while they are being cut."""

    def __init__(self, part):
        self.part, self.faces, self.where = part, [], collections.defaultdict(set)
        for corners, paint in faces(part):
            self.keep(corners, paint)

    def keep(self, poly, paint):
        """Files one more face."""
        for cell in cells(poly):
            self.where[cell].add(len(self.faces))
        self.faces.append([poly, paint])

    def cut(self, planes, reach, paint=None, only=None):
        """Cuts the convex region inside `planes` near the points `reach`: painted if `paint` is given, else taken out.

        Returns the pieces inside; `only` limits the cut to faces of one material, and faces turned away from
        the region's outward axis are left alone."""
        axis, taken = planes[-2][0], []
        for k in sorted({k for cell in cells(reach, 0.05) for k in self.where.get(cell, ())}):
            poly, colour = self.faces[k]
            if poly is None or (only and colour not in only) or dot(poly[0][3:], axis) <= 0.02:
                continue
            inside, rest = poly, []
            for normal, limit in planes:
                inside, off = split(inside, lambda p, n=normal, d=limit: dot(p, n) - d)
                if len(off) > 2 and area(off) > 1e-10:
                    rest.append(off)
                if len(inside) < 3 or area(inside) < 1e-10:
                    inside = None
                    break
            if not inside:
                continue
            self.faces[k] = [None, None]
            for piece in rest:
                self.keep(piece, colour)
            if paint:
                self.keep(inside, paint)
            taken.append(inside)
        return taken

    def tones(self, field, levels, only, fine=0.03):
        """Repaints faces of the materials in `only` by a smooth `field(point)`: `levels` is a list of
        (threshold, material) in rising order, and each edge follows the field's contour."""
        for k in range(len(self.faces)):
            poly, colour = self.faces[k]
            if poly is None or colour not in only:
                continue
            self.faces[k] = [None, None]
            for piece in refine(poly, fine):
                last = colour
                for limit, paint in levels:
                    above, below = split(piece, lambda p, d=limit: field(p) - d)
                    if len(below) > 2 and area(below) > 1e-10:
                        self.keep(below, last)
                    piece, last = above, paint
                    if len(piece) < 3 or area(piece) < 1e-10:
                        piece = None
                        break
                if piece:
                    self.keep(piece, last)

    def close(self):
        """Triangles that share every corner with their neighbours, as `[corners, material]`."""
        return triangles([f for f in self.faces if f[0]])


def triangles(polygons):
    """Adds each corner to every edge it lies on, then cuts the polygons into triangles."""
    grid = collections.defaultdict(dict)
    for poly, _ in polygons:
        for p in poly:
            grid[tuple(math.floor(c / CELL) for c in p[:3])][tuple(round(c, 7) for c in p[:3])] = p[:3]
    out = []
    for poly, paint in polygons:
        ring = []
        for p, q in zip(poly, poly[1:] + poly[:1]):
            d = [q[k] - p[k] for k in range(3)]
            size, on = dot(d, d), []
            for cell in cells((p, q), 1e-6) if size > 1e-12 else ():
                for w in grid.get(cell, {}).values():
                    t = ((w[0] - p[0]) * d[0] + (w[1] - p[1]) * d[1] + (w[2] - p[2]) * d[2]) / size
                    if 1e-5 < t < 1 - 1e-5 and sum((w[k] - p[k] - t * d[k]) ** 2 for k in range(3)) < 1e-12:
                        on.append((t, w))
            ring.append(p)
            for t, w in sorted(on):
                ring.append(tuple(w) + tuple(a + (b - a) * t for a, b in zip(p[3:], q[3:])))
        slim = [p for i, p in enumerate(ring) if math.dist(p[:3], ring[i - 1][:3]) > 1e-6]
        if len(slim) == 3:
            out.append([slim, paint])
        elif len(slim) > 3:
            middle = tuple(sum(p[k] for p in slim) / len(slim) for k in range(6))
            out += [[[middle, p, q], paint] for p, q in zip(slim, slim[1:] + slim[:1])]
    return out


def bay(taken, sink, name, material, make):
    """Walls and floor behind an opening: the pieces taken out are moved to `sink(point)`, and every edge
    that no second piece shares grows a wall."""
    pieces = triangles([[poly, None] for poly in taken])
    part, edges = make(name, "cabin_exterior", material), {}
    key = lambda p: tuple(round(c, 5) for c in p[:3])
    index = {}

    def put(p):
        k = key(p)
        if k not in index:
            index[k] = len(part.v)
            part.v.append(tuple(p[:3]))
        return index[k]

    for (a, b, c), _ in pieces:
        part.t.append((put(sink(a)), put(sink(b)), put(sink(c))))
        for p, q in ((a, b), (b, c), (c, a)):
            edges[(key(p), key(q))] = (p, q)
    for (u, v), (p, q) in edges.items():
        if (v, u) in edges:
            continue
        i, j, k, m = put(q), put(p), put(sink(q)), put(sink(p))
        part.t += [t for t in ((j, i, m), (i, k, m)) if len(set(t)) == 3]
    return part
