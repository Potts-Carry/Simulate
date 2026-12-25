"""Mesh parts, smooth surfaces with real openings, and simple solids for the G4M1 generator.

A surface is a function of two parameters (u, v). `sheet` tessellates it and cuts convex
windows out of it exactly along their edges; the cut-out pieces become the glass, so a
pane always fits its frame. All lengths are metres, x right, y forward, z up.
"""
import numpy as np


class Part:
    """One prim: world-space triangles with normals, a role, a material and a local frame."""

    def __init__(self, path, role, material, origin=(0, 0, 0), axes=None, joints=(), attrs=None):
        self.path, self.role, self.material = path, role, material
        self.origin = np.array(origin, float)
        self.axes = np.eye(3) if axes is None else np.array(axes, float)  # rows: local x, y, z
        self.joints, self.attrs = list(joints), dict(attrs or {})
        self.uv = None  # maps points of the local frame to texture coordinates
        self.points, self.normals, self.triangles = [], [], []

    def add(self, points, normals, triangles):
        """Adds vertices with their normals; triangles are wound to agree with the normals."""
        p, n, t = np.asarray(points, float), np.asarray(normals, float), np.asarray(triangles, int).reshape(-1, 3)
        if not len(t):
            return self
        face = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
        area = np.linalg.norm(face, axis=1)
        t, face = t[area > 1e-10], face[area > 1e-10]
        back = (face * n[t].sum(1)).sum(1) < 0
        t[back] = t[back][:, ::-1]
        base = sum(len(q) for q in self.points)
        self.points.append(p), self.normals.append(n), self.triangles.append(t + base)
        return self

    def merged(self):
        """The part's points, unit normals and triangles as arrays."""
        n = np.concatenate(self.normals)
        n = n / (np.linalg.norm(n, axis=1, keepdims=True) + 1e-30)
        return np.concatenate(self.points), n, np.concatenate(self.triangles)

    def grid(self, rows, outward=None):
        """A quad grid through rows of points with averaged normals.

        `outward` gives a point inside the body, or one per row, that normals point away from.
        """
        r = np.asarray(rows, float)
        du, dv = np.gradient(r, axis=0), np.gradient(r, axis=1)
        if np.allclose(r[:, 0], r[:, -1]):  # closed section: difference across the seam
            dv[:, 0] = dv[:, -1] = (r[:, 1] - r[:, -2]) / 2
        n = np.cross(du, dv)
        size = np.linalg.norm(n, axis=2, keepdims=True)
        n = np.where(size > 1e-12, n / (size + 1e-30), 0)
        if outward is not None:
            c = np.asarray(outward, float)
            c = c[:, None, :] if c.ndim == 2 else c
            if ((r - c) * n).sum() < 0:
                n = -n
        a, b = r.shape[:2]
        i = np.arange(a * b).reshape(a, b)
        q = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
        return self.add(r.reshape(-1, 3), n.reshape(-1, 3), np.concatenate([q[:, :3], q[:, [0, 2, 3]]]))

    def face(self, loop, normal):
        """A flat fan over a loop of points."""
        p = np.asarray(loop, float)
        if np.allclose(p[0], p[-1]):
            p = p[:-1]
        c = np.vstack([p, p.mean(0)])
        k = len(p)
        return self.add(c, np.tile(np.asarray(normal, float), (k + 1, 1)), [(k, i, (i + 1) % k) for i in range(k)])

    def box(self, centre, size, axes=None):
        """A box with flat faces; `axes` rows are its unit axes."""
        c, h, a = np.array(centre, float), np.array(size, float) / 2, np.eye(3) if axes is None else np.array(axes, float)
        for k in range(3):
            i, j = (k + 1) % 3, (k + 2) % 3
            for s in (1, -1):
                o = c + s * a[k] * h[k]
                self.face([o + p * a[i] * h[i] + q * a[j] * h[j] for p, q in ((1, 1), (-1, 1), (-1, -1), (1, -1))], s * a[k])
        return self

    def turned(self, base, axis, profile, n=24):
        """A solid of revolution: profile is (distance along axis, radius); caps close it."""
        base, d = np.array(base, float), np.array(axis, float)
        d /= np.linalg.norm(d)
        h = np.array([1.0, 0, 0]) if abs(d[0]) < 0.8 else np.array([0, 1.0, 0])
        u = np.cross(d, h)
        u /= np.linalg.norm(u)
        v = np.cross(d, u)
        a = np.linspace(0, 2 * np.pi, n + 1)
        ring = np.cos(a)[:, None] * u + np.sin(a)[:, None] * v
        pr = np.array(profile, float)
        for (l0, r0), (l1, r1) in zip(pr[:-1], pr[1:]):  # one band per segment keeps edges crisp
            slope = np.array([l1 - l0, r1 - r0])
            m = ring * slope[0] - d * slope[1]
            self.add(np.vstack([base + d * l0 + ring * r0, base + d * l1 + ring * r1]), np.vstack([m, m]),
                     [t for i in range(n) for t in ((i, i + 1, n + 2 + i), (i, n + 2 + i, n + 1 + i))])
        return self

    def tube(self, a, b, r, n=12, r1=None):
        """A capped cylinder or cone frustum between two points."""
        a, b = np.array(a, float), np.array(b, float)
        length = np.linalg.norm(b - a)
        r1 = r if r1 is None else r1
        return self.turned(a, b - a, [(0, 0), (0, r), (length, r1), (length, 0)], n)


def smooth(x, y):
    """Shape-preserving cubic through points (Fritsch-Carlson); returns a vectorised function."""
    x, y = np.asarray(x, float), np.asarray(y, float)
    order = np.argsort(x)
    x, y = x[order], y[order]
    h, d = np.diff(x), np.diff(y) / np.diff(x)
    m = np.zeros(len(x))
    w1, w2 = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
    same = d[1:] * d[:-1] > 0
    m[1:-1][same] = ((w1 + w2)[same]) / (w1[same] / d[:-1][same] + w2[same] / d[1:][same])
    m[0], m[-1] = d[0], d[-1]

    def f(q):
        q = np.clip(np.asarray(q, float), x[0], x[-1])
        i = np.clip(np.searchsorted(x, q, side="right") - 1, 0, len(h) - 1)
        t = (q - x[i]) / h[i]
        return ((1 + 2 * t) * (1 - t) ** 2 * y[i] + t * (1 - t) ** 2 * h[i] * m[i]
                + t * t * (3 - 2 * t) * y[i + 1] + t * t * (t - 1) * h[i] * m[i + 1])
    return f


def ccw(poly):
    """The polygon with positive area."""
    p = np.asarray(poly, float)
    x, y = p[:, 0], p[:, 1]
    return p if (x * np.roll(y, -1) - np.roll(x, -1) * y).sum() > 0 else p[::-1]


def _split(poly, a, b):
    """Parts of a convex polygon left of and right of the directed line a-b."""
    side = [(b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) for p in poly]
    left, right = [], []
    for i, p in enumerate(poly):
        q, u, v = poly[(i + 1) % len(poly)], side[i], side[(i + 1) % len(poly)]
        if abs(u) < 1e-12:
            left.append(p), right.append(p)
            continue
        (left if u > 0 else right).append(p)
        if u * v < 0 and abs(v) >= 1e-12:
            t = u / (u - v)
            c = (p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1]))
            left.append(c), right.append(c)
    return left, right


def _area(poly):
    return abs(sum(p[0] * q[1] - q[0] * p[1] for p, q in zip(poly, poly[1:] + poly[:1]))) / 2


def normal_of(f, u, v, h=1e-4):
    """Unit normals of a surface from central differences (sign as du x dv)."""
    n = np.cross(f(u + h, v) - f(u - h, v), f(u, v + h) - f(u, v - h))
    return n / (np.linalg.norm(n, axis=-1, keepdims=True) + 1e-30)


def _emit(part, f, polys, sign, inset):
    index, uv, tris = {}, [], []
    for poly in polys:
        ids = []
        for p in poly:
            key = (round(p[0], 7), round(p[1], 7))
            if key not in index:
                index[key] = len(uv)
                uv.append(p)
            ids.append(index[key])
        tris += [(ids[0], ids[i], ids[i + 1]) for i in range(1, len(ids) - 1)]
    if tris:
        w = np.array(uv)
        n = normal_of(f, w[:, 0], w[:, 1]) * sign
        part.add(f(w[:, 0], w[:, 1]) - n * inset, n, tris)


def sheet(f, us, vs, skin, holes=(), glass=None, sign=1.0, reveal=0.03, inset=0.006, frame=None):
    """Tessellates f over us x vs into `skin`, cutting convex `holes` given in (u, v).

    Each hole is (polygon, glazed) or (polygon, glazed, rim). Its corners join the grid, so straight window edges leave
    no hairline cracks. Edges get a reveal `reveal` deep in `frame` (default `skin`) unless rim is False.
    """
    rims = [ccw(h[0]) for h in holes if len(h) < 3 or h[2]]
    holes = [(ccw(h[0]), h[1]) for h in holes]
    for p, _ in holes:
        us, vs = np.r_[us, p[:, 0]], np.r_[vs, p[:, 1]]
    tidy = lambda a: np.unique(np.round(a, 6))
    us, vs = tidy(us), tidy(vs)
    skins, panes = [], []
    for i in range(len(us) - 1):
        for j in range(len(vs) - 1):
            u0, u1, v0, v1 = us[i], us[i + 1], vs[j], vs[j + 1]
            todo = [[(u0, v0), (u1, v0), (u1, v1), (u0, v1)]]
            for p, glazed in holes:
                if p[:, 0].max() <= u0 or p[:, 0].min() >= u1 or p[:, 1].max() <= v0 or p[:, 1].min() >= v1:
                    continue
                rest = []
                for cell in todo:
                    for k in range(len(p)):
                        cell, out = _split(cell, p[k], p[(k + 1) % len(p)])
                        if len(out) > 2 and _area(out) > 1e-10:
                            rest.append(out)
                        if len(cell) < 3 or _area(cell) < 1e-10:
                            cell = None
                            break
                    if cell and glazed:
                        panes.append(cell)
                todo = rest
            skins += todo
    _emit(skin, f, skins, sign, 0.0)
    if glass is not None:
        _emit(glass, f, panes, sign, inset)
    for p in rims:
        middle = f(*p.mean(0)[:, None])[0]
        for a, b in zip(p, np.roll(p, -1, 0)):
            k = max(2, int(np.ceil(max(abs(b - a) / [0.12, 6.0]))) + 1)
            w = a + (b - a) * np.linspace(0, 1, k)[:, None]
            n = normal_of(f, w[:, 0], w[:, 1]) * sign
            q = f(w[:, 0], w[:, 1])
            (frame or skin).grid([q, q - n * reveal], outward=2 * q.mean(0) - middle)
