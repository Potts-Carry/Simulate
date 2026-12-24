"""Indexed USD meshes and 1980s Cessna 172P Skyhawk II materials in airframe metres."""

from collections import defaultdict

import numpy as np
from pxr import Gf, Sdf, UsdGeom, UsdShade, Vt

X, Y, Z = np.identity(3)

# Physical moulded surface grain pitch in metres. The shader filters the grain
# back to the base finish once a pixel covers more than one pore.
GRAIN_PITCH_M = {
    "DoorTrim": 0.00080,
    "InstrumentInsert": 0.00050,
    "Shroud": 0.00072,
    "Yoke": 0.00044,
}

# Finishes with a relief of their own in `relief.wgsl`, and the pitch of its pattern in metres.
RELIEF = {
    "Leather": ("leather", 0.024),
    "Webbing": ("webbing", 0.0020),
    "Textile": ("tweed", 0.0022),
    "Carpet": ("fleece", 0.0048),
    "Panel": ("handled", 0.032),
}

# Approximate linear reflectance, metallic fraction, and perceptual roughness
# tuned for a 1982-1987 Cessna 172P Skyhawk II / Reims F172P cabin.
FINISHES = {
    "Leather": ((0.395, 0.365, 0.328), 0.0, 0.64),
    "Piping": ((0.220, 0.198, 0.175), 0.0, 0.72),
    "DoorTrim": ((0.545, 0.515, 0.455), 0.0, 0.62),
    "Textile": ((0.275, 0.245, 0.215), 0.0, 0.92),
    "Carpet": ((0.132, 0.128, 0.126), 0.0, 0.98),
    "SeamGap": ((0.150, 0.140, 0.128), 0.0, 0.95),
    "Webbing": ((0.112, 0.114, 0.118), 0.0, 0.87),
    "Radio": ((0.095, 0.098, 0.104), 0.08, 0.42),
    "Panel": ((0.208, 0.198, 0.188), 0.04, 0.70),
    "InstrumentInsert": ((0.132, 0.129, 0.126), 0.07, 0.64),
    "Retainer": ((0.105, 0.102, 0.098), 0.68, 0.28),
    "HorizonSky": ((0.072, 0.420, 0.820), 0.0, 0.58),
    "HorizonEarth": ((0.491, 0.203, 0.062), 0.0, 0.60),
    "Placard": ((0.680, 0.645, 0.540), 0.0, 0.60),
    "Shroud": ((0.030, 0.032, 0.036), 0.0, 0.62),
    "HardRubber": ((0.014, 0.015, 0.018), 0.0, 0.82),
    "Yoke": ((0.025, 0.027, 0.032), 0.0, 0.35),
    "Charcoal": ((0.052, 0.054, 0.058), 0.10, 0.44),
    "Brushed": ((0.600, 0.610, 0.620), 0.84, 0.30),
    "Chrome": ((0.860, 0.870, 0.890), 0.96, 0.08),
    "AnodizedBlack": ((0.022, 0.024, 0.028), 0.32, 0.36),
    "Brass": ((0.720, 0.540, 0.180), 0.85, 0.30),
    "Fasteners": ((0.370, 0.368, 0.355), 0.42, 0.38),
    "Selector": ((0.780, 0.745, 0.650), 0.0, 0.40),
    "Red": ((0.730, 0.027, 0.015), 0.0, 0.35),
    "JewelAmber": ((0.880, 0.480, 0.030), 0.0, 0.16),
    "CoverGlass": ((0.840, 0.880, 0.900), 0.0, 0.04, 0.10),
    "VisorTint": ((0.140, 0.180, 0.155), 0.0, 0.12, 0.44),
    "DisplayOff": ((0.008, 0.016, 0.022), 0.05, 0.17),
    "DoorSeal": ((0.080, 0.090, 0.100), 0.0, 0.62),
    "Seam": ((0.310, 0.316, 0.325), 0.0, 0.61),
    "Rib": ((0.615, 0.628, 0.638), 0.0, 0.39),
    "Tread": ((0.024, 0.025, 0.027), 0.0, 0.86),
    "Forging": ((0.460, 0.470, 0.480), 0.78, 0.36),
    "Oxide": ((0.072, 0.062, 0.052), 0.58, 0.52),
}


def unit(v):
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def frame(axis):
    """The first two vectors' cross product is the axis."""
    n = unit(np.asarray(axis, dtype=float))
    a = unit(np.cross(n, X if abs(n[0]) < 0.91 else Y))
    return a, np.cross(n, a), n


def circle(n):
    t = np.arange(n) * (2 * np.pi / n)
    return np.cos(t), np.sin(t)


def fair_curve(knots, samples_total):
    """Chord-length parameterized Catmull-Rom / cubic Hermite resampling."""
    p = np.asarray(knots, dtype=float)
    if len(p) < 2:
        return p.copy()
    seg = np.linalg.norm(np.diff(p, axis=0), axis=1)
    s = np.concatenate(([0.0], np.cumsum(seg)))
    total = s[-1]
    if total <= 1e-12:
        return p.copy()
    # Non-uniform finite-difference tangents for C1 continuity without overshoot.
    m = np.zeros_like(p)
    for i in range(1, len(p) - 1):
        ds0 = s[i] - s[i - 1]
        ds1 = s[i + 1] - s[i]
        d0 = (p[i] - p[i - 1]) / ds0
        d1 = (p[i + 1] - p[i]) / ds1
        m[i] = (ds1 * d0 + ds0 * d1) / (ds0 + ds1)
    m[0] = (p[1] - p[0]) / (s[1] - s[0])
    m[-1] = (p[-1] - p[-2]) / (s[-1] - s[-2])
    u_out = np.linspace(0.0, total, samples_total)
    out = np.empty((samples_total, p.shape[1]), dtype=float)
    idx = np.clip(np.searchsorted(s, u_out, side="right") - 1, 0, len(p) - 2)
    h = s[idx + 1] - s[idx]
    t = (u_out - s[idx]) / h
    t2 = t * t
    t3 = t2 * t
    h00 = 2 * t3 - 3 * t2 + 1
    h10 = t3 - 2 * t2 + t
    h01 = -2 * t3 + 3 * t2
    h11 = t3 - t2
    out = (
        h00[:, None] * p[idx]
        + (h10 * h)[:, None] * m[idx]
        + h01[:, None] * p[idx + 1]
        + (h11 * h)[:, None] * m[idx + 1]
    )
    out[0] = p[0]
    out[-1] = p[-1]
    return out


def retaining_screw(part, p, normal=-Y):
    """Bevelled Phillips retaining screw on a panel or side post, facing the crew."""
    part("Charcoal").bar(p - 0.009 * normal, p + 0.002 * normal, 0.0036, 12)
    part("Fasteners").bar(p + 0.002 * normal, p + 0.0027 * normal, 0.0031, 12, tip=0.00265)
    right = np.cross(Z, normal)
    angle = (p[0] * 143.0 + p[2] * 87.0) % (np.pi * 0.5)
    end = p + 0.00275 * normal
    for axis in (
        np.cos(angle) * right + np.sin(angle) * Z,
        np.cos(angle) * Z - np.sin(angle) * right,
    ):
        part("HardRubber").bar(end - 0.0019 * axis, end + 0.0019 * axis, 0.00048, 5)


def rounded(width, height, radius, segments):
    """Counter-clockwise rounded rectangle."""
    w, h = width * 0.5, height * 0.5
    if radius <= 0:
        return np.array([(w, h), (-w, h), (-w, -h), (w, -h)])
    r = min(radius, w * 0.99, h * 0.99)
    arcs = []
    for i, (sx, sy) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        t = (i + np.linspace(0, 1, segments + 1)) * (np.pi / 2)
        arcs.append(np.stack((sx * (w - r) + r * np.cos(t), sy * (h - r) + r * np.sin(t)), 1))
    return np.vstack(arcs)


def weighted_normals(points, faces):
    """Weight face normals by corner angle, independent of diagonal splits."""
    normals = np.zeros_like(points)
    triangle = points[faces]
    for k in range(3):
        edge = triangle[:, (k + 1) % 3] - triangle[:, k]
        other = triangle[:, (k + 2) % 3] - triangle[:, k]
        cross = np.cross(edge, other)
        angle = np.arctan2(np.linalg.norm(cross, axis=1), (edge * other).sum(axis=1))
        np.add.at(normals, faces[:, k], unit(cross) * angle[:, None])
    return unit(normals)


def triangles(a, b, c, d):
    return np.vstack((np.stack((a, b, c), -1), np.stack((a, c, d), -1))).reshape(-1, 3)


class Mesh:
    """Buffers for a single USD prim. Angles are in radians."""

    def __init__(self):
        self.points = []
        self.faces = []
        self.normals = []
        self.count = 0

    def add(self, points, faces, normals=None):
        points = np.array(points, dtype=float).reshape(-1, 3)
        faces = np.array(faces, dtype=int).reshape(-1, 3)
        self.points.append(points)
        self.faces.append(faces + self.count)
        if normals is None:
            normals = weighted_normals(points, faces)
        if not np.isfinite(normals).all():
            raise ValueError("folded or degenerate triangle")
        self.normals.append(normals)
        self.count += len(points)

    def loft(self, loops, closed=False, caps=True):
        """Join equal sections. Loops wind counter-clockwise looking down the axis."""
        loops = np.array(loops, dtype=float)
        count, n, _ = loops.shape
        rings = np.arange(count * n).reshape(count, n)
        pair = np.roll(rings, -1, axis=1)
        end = None if closed else -1
        a, b = rings[:end], pair[:end]
        c, d = np.roll(pair, -1, axis=0)[:end], np.roll(rings, -1, axis=0)[:end]
        faces = triangles(a, b, c, d)
        if caps or closed:
            xyz = loops - loops[0].mean(axis=0)
            v0, v1, v2 = xyz.reshape(-1, 3)[faces].transpose(1, 0, 2)
            volume = np.sum(v0 * np.cross(v1, v2))
            if not closed:
                tip = xyz[-1]
                volume += np.sum(tip.mean(axis=0) * np.cross(tip, np.roll(tip, -1, axis=0)))
            if volume <= 0:
                raise ValueError("inward or flat loft")
        self.add(loops, faces)
        if caps and not closed:
            self.cap(loops[0, ::-1])
            self.cap(loops[-1])

    def brow(self, loops):
        """Bridge paired edges along the ends of an arched band, avoiding fan overlaps."""
        self.loft(loops, caps=False)
        n = len(loops[0])
        left = np.arange(n // 2 - 1)
        right = n - left - 1
        faces = triangles(left, left + 1, right - 1, right)
        self.add(loops[0], faces[:, ::-1])
        self.add(loops[-1], faces)

    def cap(self, ring):
        """A flat end face, split at the perimeter to retain a crisp edge."""
        ring = np.asarray(ring, dtype=float)
        n = len(ring)
        indexes = np.arange(n)
        self.add(
            np.vstack((ring, ring.mean(axis=0))),
            np.stack((np.full(n, n), indexes, (indexes + 1) % n), axis=1),
        )

    def box(self, center, size, radius=0.0, segments=2, axes=(X, Y, Z), bevel=0.0):
        """Rounded in the first / third axes with an optional rolled front and back lip."""
        x, y, z = axes
        w, d, h = size
        b = min(bevel, d * 0.49, w * 0.3, h * 0.3, radius * 0.95)
        layers = [(-d / 2, b), (d / 2, b)]
        if b > 0:
            layers[1:1] = [(-d / 2 + b, 0), (d / 2 - b, 0)]

        def ring(depth, inset):
            u, v = rounded(w - 2 * inset, h - 2 * inset, radius - inset, segments).T
            return center + depth * y + np.outer(u, x) - np.outer(v, z)

        loops = [ring(*layer) for layer in layers]
        if radius == 0:
            for i in range(4):
                self.cap(
                    np.array([loops[j][(i + k) % 4] for j, k in ((0, 0), (0, 1), (1, 1), (1, 0))])
                )
            self.cap(loops[0][::-1])
            self.cap(loops[-1])
        else:
            self.loft(loops)

    def revolve(self, center, axis, profile, n=24, closed=False):
        """A lathed solid or annulus from ordered (axial, radial) pairs."""
        u, v, w = frame(axis)
        c, s = circle(n)
        rim = np.outer(c, u) + np.outer(s, v)
        self.loft([center + w * offset + rim * radius for offset, radius in profile], closed)

    def bar(self, start, end, radius, n=12, tip=None):
        delta = np.subtract(end, start)
        self.revolve(start, delta, [(0, radius), (np.linalg.norm(delta), tip or radius)], n)

    def sweep(self, path, radius, guide, n=8, closed=False, section=None):
        """Sweep a tube with a fixed reference normal along an open or closed path."""
        points = np.array(path, dtype=float)
        tangent = np.roll(points, -1, axis=0) - np.roll(points, 1, axis=0)
        if not closed:
            tangent[0] = points[1] - points[0]
            tangent[-1] = points[-1] - points[-2]
        v = unit(np.cross(tangent, guide))
        u = unit(np.cross(v, tangent))
        rect = np.array(section) if section is not None else np.stack(circle(n), 1)
        r = np.broadcast_to(radius, (len(points),))
        self.loft(
            [
                point + scale * (np.outer(rect[:, 0], a) + np.outer(rect[:, 1], b))
                for point, scale, a, b in zip(points, r, u, v)
            ],
            closed,
        )

    def dial(self, center, radius):
        """A round printed face leaves the panel visible at the case corners."""
        c, s = circle(64)
        rim = center + radius * (np.outer(c, X) + np.outer(s, Z))
        self.cap(rim)
        return np.vstack((rim, center))

    def insert(self, center, radius, perimeter):
        """Fascia pierced for a horizon drum or altimeter pressure drum."""
        rim = []
        for a, b in zip(perimeter, np.roll(perimeter, -1, axis=0)):
            steps = max(1, int(np.ceil(np.linalg.norm(a - b) / 0.004)))
            rim.extend(np.linspace(a, b, steps, endpoint=False))
        outer = np.array(rim[::-1])
        direction = outer - center
        inner = center + direction * radius / np.linalg.norm(direction, axis=1, keepdims=True)
        self.loft([inner, outer], caps=False)
        self.loft([outer, outer + 0.008 * Y, inner + 0.008 * Y, inner], caps=False)

    def plate(self, center, width, height):
        """A face in the pilot's XZ plane, normal pointing aft."""
        self.add(
            [
                center + x * width / 2 * X + z * height / 2 * Z
                for x, z in ((-1, -1), (1, -1), (1, 1), (-1, 1))
            ],
            [(0, 1, 2), (0, 2, 3)],
        )

    def annulus(self, center, inner, outer, n=64):
        """An aft-facing circular aperture in the XZ plane."""
        c, s = circle(n)
        ring = np.outer(c, X) + np.outer(s, Z)
        points = np.vstack((center + ring * inner, center + ring * outer))
        k = np.arange(n)
        nxt = (k + 1) % n
        self.add(points, triangles(k, k + n, nxt + n, nxt))
        return points

    def write(self, mesh):
        pts = np.vstack(self.points).astype(np.float32)
        faces = np.vstack(self.faces)
        normals = np.vstack(self.normals).astype(np.float32)
        mesh.CreatePointsAttr(Vt.Vec3fArray.FromNumpy(pts))
        mesh.CreateNormalsAttr(Vt.Vec3fArray.FromNumpy(normals))
        mesh.SetNormalsInterpolation("vertex")
        mesh.CreateFaceVertexCountsAttr(Vt.IntArray(len(faces), 3))
        mesh.CreateFaceVertexIndicesAttr(Vt.IntArray.FromNumpy(faces.astype(np.int32).ravel()))
        mesh.CreateExtentAttr(
            [Gf.Vec3f(*pts.min(axis=0).tolist()), Gf.Vec3f(*pts.max(axis=0).tolist())]
        )
        mesh.CreateSubdivisionSchemeAttr("none")


def finish(stage, name):
    """Bind an existing finish or create its linear UsdPreviewSurface once."""
    path = "/C172/Materials/Mat" + name
    if not stage.GetPrimAtPath(path) and name in FINISHES:
        spec = FINISHES[name]
        rgb, metal, rough = spec[0], spec[1], spec[2]
        opacity = spec[3] if len(spec) > 3 else None
        material = UsdShade.Material.Define(stage, path)
        shader = UsdShade.Shader.Define(stage, path + "/PreviewSurface")
        shader.CreateIdAttr("UsdPreviewSurface")
        for key, ty, value in (
            ("diffuseColor", Sdf.ValueTypeNames.Color3f, Gf.Vec3f(*rgb)),
            ("metallic", Sdf.ValueTypeNames.Float, metal),
            ("roughness", Sdf.ValueTypeNames.Float, rough),
        ):
            shader.CreateInput(key, ty).Set(value)
        if opacity is not None:
            shader.CreateInput("opacity", Sdf.ValueTypeNames.Float).Set(opacity)
        material.CreateSurfaceOutput().ConnectToSource(shader.ConnectableAPI(), "surface")
    return Sdf.Path(path)


def controls(prim, joints):
    for index, (channel, origin, axis, per_unit, slides) in enumerate(joints):
        for key, ty, value in (
            ("channel", Sdf.ValueTypeNames.Token, channel),
            ("origin", Sdf.ValueTypeNames.Double3, Gf.Vec3d(*origin)),
            ("axis", Sdf.ValueTypeNames.Double3, Gf.Vec3d(*axis)),
            ("perUnit", Sdf.ValueTypeNames.Double, per_unit),
            ("rest", Sdf.ValueTypeNames.Double, 0.0),
            ("slides", Sdf.ValueTypeNames.Bool, slides),
        ):
            prim.CreateAttribute(f"sim:control{index}:{key}", ty).Set(value)


class Assembly:
    """Group parts by function, motion and finish instead of issuing a draw per screw."""

    def __init__(self, stage):
        self.stage = stage
        self.meshes = defaultdict(Mesh)
        self.metadata = {}
        self.uvs = {}
        self.instruments = {}
        self.origins = {}

    def group(self, path, role="cabin_interior", joints=()):
        def part(material, name=None):
            key = path + "/" + (name or material)
            self.metadata[key] = material, role, joints, None
            return self.meshes[key]

        return part

    def display(self, path, center, width, height, label=None, aperture=0.0):
        self.metadata[path] = "HardRubber", "display_surface", (), label
        if aperture or "/Instruments/" in path:
            shape = self.meshes[path]
            points = (
                shape.annulus(center, aperture, width * 0.5)
                if aperture
                else shape.dial(center, width * 0.5)
            )
            self.uvs[path] = [
                (float(0.5 + x / width), float(0.5 - z / height)) for x, _, z in points - center
            ]
        else:
            self.meshes[path].plate(center, width, height)

    def write(self):
        for name, source in self.meshes.items():
            material, role, joints, label = self.metadata[name]
            path = "/C172/" + name
            mesh = UsdGeom.Mesh.Define(self.stage, path)
            prim = mesh.GetPrim()
            UsdShade.MaterialBindingAPI.Apply(prim)
            prim.CreateRelationship("material:binding").SetTargets([finish(self.stage, material)])
            prim.CreateAttribute("sim:partRole", Sdf.ValueTypeNames.Token).Set(role)
            if material in GRAIN_PITCH_M:
                prim.CreateAttribute("sim:grainPitchM", Sdf.ValueTypeNames.Float).Set(
                    GRAIN_PITCH_M[material]
                )
            if material in RELIEF:
                kind, pitch = RELIEF[material]
                prim.CreateAttribute("sim:relief", Sdf.ValueTypeNames.Token).Set(kind)
                prim.CreateAttribute("sim:grainPitchM", Sdf.ValueTypeNames.Float).Set(pitch)
            if role == "display_surface":
                uv = UsdGeom.PrimvarsAPI(prim).CreatePrimvar(
                    "st", Sdf.ValueTypeNames.TexCoord2fArray, "vertex"
                )
                uv.Set(self.uvs.get(name, [(0, 1), (1, 1), (1, 0), (0, 0)]))
                if label:
                    prim.CreateAttribute("sim:placard", Sdf.ValueTypeNames.String).Set(label)
                if name in self.instruments:
                    case = self.instruments[name]
                    prim.CreateAttribute("sim:instrumentProfile", Sdf.ValueTypeNames.Token).Set(
                        case["profile"]
                    )
                    if "receiver" in case:
                        prim.CreateAttribute("sim:receiver", Sdf.ValueTypeNames.Token).Set(
                            case["receiver"]
                        )
            if name in self.origins:
                UsdGeom.XformCommonAPI(prim).SetTranslate(Gf.Vec3d(*self.origins[name]))
            if material in ("CoverGlass", "VisorTint"):
                mesh.CreateDoubleSidedAttr(True)
            controls(prim, joints)
            source.write(mesh)
