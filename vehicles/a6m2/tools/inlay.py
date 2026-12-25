"""Cuts narrow bands into a skin mesh and gives them their own material, so joints lie in the surface."""
import math

CELL = 0.06


def _split(poly, point, normal):
    """The pieces of a convex polygon ahead of and behind a plane."""
    ahead, behind = [], []
    for p, q in zip(poly, poly[1:] + poly[:1]):
        a, b = (sum((c - o) * n for c, o, n in zip(v, point, normal)) for v in (p, q))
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


def _area(poly):
    """Twice the area of a polygon."""
    total = [0.0] * 3
    for p, q in zip(poly[1:], poly[2:]):
        a, b = [c - o for c, o in zip(p, poly[0])], [c - o for c, o in zip(q, poly[0])]
        total = [t + v for t, v in zip(total, (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]))]
    return math.sqrt(sum(t * t for t in total))


def _cells(points, pad=0.0):
    """Grid cells touched by the bounds of some points."""
    spans = [range(int(math.floor((min(p[k] for p in points) - pad) / CELL)), int(math.floor((max(p[k] for p in points) + pad) / CELL)) + 1) for k in range(3)]
    return [(i, j, k) for i in spans[0] for j in spans[1] for k in spans[2]]


def _box(a, b, normal, width):
    """The four planes round one straight band, as point and inward direction."""
    along = [q - p for p, q in zip(a, b)]
    size = math.sqrt(sum(c * c for c in along))
    along = [c / size for c in along]
    across = (along[1] * normal[2] - along[2] * normal[1], along[2] * normal[0] - along[0] * normal[2], along[0] * normal[1] - along[1] * normal[0])
    size = math.sqrt(sum(c * c for c in across))
    across = [c / size for c in across]
    shift = lambda p, d, t: tuple(c + e * t for c, e in zip(p, d))
    neg = lambda d: [-c for c in d]
    return [(shift(a, across, -width / 2), across), (shift(a, across, width / 2), neg(across)), (shift(a, along, -width / 2), along), (shift(b, along, width / 2), neg(along))]


def cut(part, bands):
    """Cuts bands `(start, end, outward, width, material)` into a closed mesh and keeps it closed."""
    faces = [([part.v[i] for i in t], part.zone.get(k)) for k, t in enumerate(part.t)]
    where, touched = {}, set()
    for k, (poly, _) in enumerate(faces):
        for cell in _cells(poly):
            where.setdefault(cell, set()).add(k)
    for a, b, outward, width, material in bands:
        planes = _box(a, b, outward, width)
        near = {k for cell in _cells((a, b), 0.02) for k in where.get(cell, ())}
        for k in sorted(near):
            poly, paint = faces[k]
            if poly is None or paint == "Cockpit" or max(sum((c - o) * n for c, o, n in zip(p, a, outward)) for p in poly) < -0.05:
                continue
            inside, rest = poly, []
            for point, normal in planes:
                inside, off = _split(inside, point, normal)
                if len(off) > 2 and _area(off) > 1e-12:
                    rest.append(off)
                if len(inside) < 3 or _area(inside) < 1e-12:
                    inside = None
                    break
            if not inside:
                continue
            faces[k] = (None, None)
            for piece, colour in [(inside, material)] + [(r, paint) for r in rest]:
                faces.append((piece, colour))
                touched.update(piece)
                for cell in _cells(piece):
                    where.setdefault(cell, set()).add(len(faces) - 1)
    _rebuild(part, [f for f in faces if f[0]], touched)


def _rebuild(part, faces, touched):
    """Adds the new corners to every edge they lie on, then triangulates again."""
    grid = {}
    for p in touched:
        grid.setdefault(tuple(int(math.floor(c / CELL)) for c in p), []).append(p)
    index, part.v, part.t, part.zone = {}, [], [], {}

    def add(p):
        key = tuple(round(c, 7) for c in p)
        if key not in index:
            index[key] = len(part.v)
            part.v.append(p)
        return index[key]

    for poly, paint in faces:
        ring = []
        for p, q in zip(poly, poly[1:] + poly[:1]):
            d = [b - a for a, b in zip(p, q)]
            size = sum(c * c for c in d)
            on = []
            for cell in _cells((p, q), 1e-6) if size > 1e-14 else ():
                for w in grid.get(cell, ()):
                    t = sum((c - a) * e for c, a, e in zip(w, p, d)) / size
                    if 0 < t < 1 and sum((c - a - t * e) ** 2 for c, a, e in zip(w, p, d)) < 1e-13:
                        on.append((t, w))
            ring += [p] + [w for _, w in sorted(on)]
        ids = []
        for p in ring:
            i = add(p)
            if not ids or ids[-1] != i:
                ids.append(i)
        if len(ids) > 1 and ids[0] == ids[-1]:
            ids.pop()
        if len(ids) < 3:
            continue
        fans = [ids] if len(ids) == 3 else []
        if not fans:  # a middle point keeps every triangle open when corners lie in line
            middle = add(tuple(sum(part.v[i][k] for i in ids) / len(ids) for k in range(3)))
            fans = [(middle, a, b) for a, b in zip(ids, ids[1:] + ids[:1])]
        for t in fans:
            if paint:
                part.zone[len(part.t)] = paint
            part.t.append(tuple(t))
