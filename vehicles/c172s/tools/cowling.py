"""C172S cooling ducts, chin scoop, spinner and propeller in model metres."""

from collections import Counter

import numpy as np
from pxr import UsdGeom
from stations import DISC_Y, THRUST_Z
from surfaces import Mesh, X, Y, Z, circle, rounded, unit

# The two liveries end by +1.721 m. Leave the draped stripes on their original skin.
JOIN = 1.754
# Published nominal diameter in design/mccauley_1a170e_jha7660.json.
RADIUS = 76 * 0.0254 / 2


def apron(points):
    """Round the two angular corners shared by the cowl, cabin and windshield."""
    adjusted = points.copy()
    x, y, z = points.T
    # The original cowl ends in a sharp point high above each glare-shield
    # corner. Keep its centre and the side stripe junctions fixed. Move
    # the shared vertices before subdividing any adjacent skin.
    corner = (abs(abs(x) - 0.474) < 0.005) & (abs(y - 0.928) < 0.002) & (abs(z - 0.29722) < 0.0001)
    adjusted[corner, 0] *= 0.981
    adjusted[corner, 1] -= 0.014
    adjusted[corner, 2] -= 0.024
    return adjusted


def round_shoulders(points):
    """Fair the upper and lower corners with tangent elliptical shoulders."""
    x, y, z = points.T
    levels = [1.12, 1.25, 1.40, 1.50, 1.60, 1.70, JOIN]
    # The centre band stays on the original painted triangles. Span, crown
    # and keel are sampled at each of these stations on the unpainted mesh.
    upper = z > 0.04
    rx = np.where(
        upper,
        np.interp(y, levels, [0.524, 0.521, 0.514, 0.496, 0.479, 0.454, 0.441]),
        np.interp(y, levels, [0.534, 0.520, 0.498, 0.478, 0.459, 0.431, 0.402]),
    )
    rx = rx - np.where(x < 0, 0.005, 0.0)
    anchor = np.where(upper, 0.04, -0.24)
    height = np.where(
        upper,
        np.interp(y, levels, [0.341, 0.344, 0.342, 0.334, 0.325, 0.318, 0.312]),
        np.interp(y, levels, [-0.739, -0.716, -0.688, -0.648, -0.602, -0.553, -0.528]),
    )
    t = np.where(upper, (y - 1.12) / 0.57, (y - 1.31) / 0.44)
    t = np.where((z > 0.04) | (z < -0.24), np.clip(t, 0.0, 1.0), 0.0)
    dz = z - anchor
    length = ((abs(x) / rx) ** 2.3 + abs(dz / (height - anchor)) ** 2.3) ** (1 / 2.3)
    correction = ((1.0 / np.maximum(0.01, length)) - 1.0) * t * t * (3 - 2 * t)
    return points + np.outer(correction * x, X) + np.outer(correction * dz, Z)


def close_old_exhaust(vertices, indices):
    """Fill only the old left pipe opening. The 172S has a starboard exhaust."""
    pts, ids = np.unique(vertices[:, :3], axis=0, return_inverse=True)
    edges = Counter((a, b) for face in ids[indices] for a, b in zip(face, np.roll(face, -1)))
    rim = [
        (b, a)
        for a, b in edges
        if (b, a) not in edges
        and all(-0.29 < x < -0.18 and 1.63 < y < 1.75 and z < -0.4 for x, y, z in pts[[a, b]])
    ]
    if len(rim) != 22:
        raise ValueError("generic lower cowling has changed")
    # Join to the existing edge vertices to preserve winding throughout.
    _, original = np.unique(ids, return_index=True)
    loop = vertices[original[np.array(rim)]]
    center = loop.mean(axis=(0, 1))
    patch = np.concatenate((loop, np.tile(center, (len(rim), 1, 1))), axis=1)
    a, b, c = patch[:, :, :3].transpose(1, 0, 2)
    if (np.cross(b - a, c - a)[:, 2] >= 0).any():
        raise ValueError("lower cowling patch must face down")
    return patch


def subdivide(tris):
    """Add samples for curvature without moving retained points or hard edges."""
    for _ in range(2):
        a, b, c = tris.transpose(1, 0, 2)
        ab, bc, ca = ((a + b) / 2, (b + c) / 2, (c + a) / 2)
        tris = np.vstack(
            [
                np.stack(face, axis=1)
                for face in ((a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca))
            ]
        )
    return tris


def fair_skin(output, tris):
    """Subdivide and round the cowl and adjacent belly along their shared edge."""
    bend = (tris[:, :, 1].max(axis=1) > 1.12) & (
        (tris[:, :, 2].max(axis=1) > 0.04) | (tris[:, :, 2].min(axis=1) < -0.240)
    )
    tris = np.vstack((tris[~bend], subdivide(tris[bend])))
    vertices, indices = np.unique(tris.reshape(-1, 6), axis=0, return_inverse=True)
    vertices[:, :3] = round_shoulders(vertices[:, :3])
    cleaned = Mesh()
    cleaned.add(vertices[:, :3], indices)
    cleaned.write(output)
    return vertices[vertices[:, 1] == JOIN, :3]


def trim_skin(stage, base, name, islands):
    """Clip at JOIN. Split faces at the new station and retain the hard edges."""
    path = "/C172/Airframe/" + name
    source = UsdGeom.Mesh(base.GetPrimAtPath(path))
    xyz = np.array(source.GetPointsAttr().Get(), dtype=float)
    data = np.hstack((apron(xyz), np.array(source.GetNormalsAttr().Get())))
    faces = np.array(source.GetFaceVertexIndicesAttr().Get()).reshape(-1, 3)
    result = []
    for component in islands(xyz, faces):
        # Discard the old induction scoop, including its portion aft of JOIN.
        if np.abs(xyz[component, 0]).max() < 0.09:
            continue
        # The new shoulder also needs new feet on its exposed grab handles.
        x, y, z = xyz[component].reshape(-1, 3).T
        if np.min(np.abs(x)) > 0.39 and z.min() > 0.26 and 0.94 < y.min() < y.max() < 1.07:
            continue
        for tri in data[component]:
            poly = []
            for a, b in zip(tri, np.roll(tri, -1, axis=0)):
                if a[1] < JOIN:
                    poly.append(a)
                if (a[1] < JOIN) != (b[1] < JOIN):
                    t = (JOIN - a[1]) / (b[1] - a[1])
                    cut = a + t * (b - a)
                    cut[1] = JOIN
                    poly.append(cut)
            result.extend([[poly[0], poly[i], poly[i + 1]] for i in range(1, len(poly) - 1)])
    vertices, indices = np.unique(np.vstack(result), axis=0, return_inverse=True)
    tris = vertices[indices.reshape(-1, 3)]
    if name == "NoseCowlingWhite":
        fill = close_old_exhaust(vertices, indices.reshape(-1, 3))
        tris = np.vstack((tris, fill))
    return fair_skin(UsdGeom.Mesh.Define(stage, path), tris)


def cowl_stations(rim):
    """Join the polygonal aft lip without a gap to a rounder, narrower engine face."""
    rim = np.unique(np.round(rim, 6), axis=0)
    angle = np.arctan2(rim[:, 0], rim[:, 2] + 0.125) % (2 * np.pi)
    order = np.argsort(angle)
    # Preserve each break in the original boundary and add evenly spaced stations.
    t = np.unique(np.concatenate((angle, np.arange(128) * (2 * np.pi / 128))))
    n = np.searchsorted(angle[order], t, side="right")
    start, end = rim[order[n - 1]], rim[order[n % len(order)]]
    # Intersect the radial sample with the polygon edge to retain its straight line.
    normal = np.outer(np.cos(t), X) - np.outer(np.sin(t), Z)
    a = ((start + 0.125 * Z) * normal).sum(axis=1)
    b = ((end - start) * normal).sum(axis=1)
    joined = start - (a / b)[:, None] * (end - start)
    top = np.cos(t)
    side = np.sin(t)
    stretch = (abs(side) ** 2.35 + abs(top) ** 2.35) ** (-1 / 2.35)
    x, z = side * stretch, top * stretch
    front = (
        (DISC_Y - 0.116) * Y
        - 0.040 * Z
        + np.outer(0.335 * x * (1 + 0.105 * z), X)
        + np.outer(0.261 * z, Z)
    )
    # Ease the lower chin into the intake and roll the lip back onto the top and sides.
    tangent = np.outer(0.045 * x, X) + np.outer(0.061 * z, Z)
    tail = joined + 0.104 * Y - tangent * 0.51
    lip = front - 0.023 * Y + tangent
    loops = []
    for u in np.linspace(0.0, 1.0, 11):
        v = 1 - u
        loops.append(v**3 * joined + 3 * u * v**2 * tail + 3 * u * u * v * lip + u**3 * front)
    return loops, np.searchsorted(t, np.pi)


def inlet(group, boundary, side):
    """Tunnel from a rolled D-shaped lip into a shaded cavity with cooling fins."""
    centre = side * 0.216 * X + (DISC_Y - 0.093) * Y + 0.051 * Z
    r = boundary - centre
    r[:, 1] = 0.0
    norm = ((np.abs(r[:, 0]) / 0.069) ** 2.65 + (np.abs(r[:, 2]) / 0.096) ** 2.65) ** (1 / 2.65)
    ray = r / norm[:, None]
    lip = centre + ray
    boundary_tangent = np.array(boundary)
    boundary_tangent[:, 1] += 0.010
    boundary_tangent[:, 0] *= 0.94
    boundary_tangent[:, 2] = (boundary_tangent[:, 2] + 0.04) * 0.91 - 0.04
    group("WhitePaint").loft(
        [
            boundary,
            boundary_tangent,
            0.64 * boundary + 0.36 * lip + 0.013 * Y,
            0.36 * boundary + 0.64 * lip + 0.009 * Y,
            lip + 0.055 * ray,
            lip,
            lip - 0.005 * Y - 0.055 * ray,
            lip - 0.014 * Y - 0.085 * ray,
        ],
        caps=False,
    )
    throat = lip - 0.014 * Y - 0.085 * ray
    bottom = lip - 0.092 * Y - 0.125 * ray
    group("DisplayOff").loft([throat, bottom], caps=False)
    group("HardRubber").cap(bottom)
    # Silicone perimeter baffle seal + stacked IO-360 cylinder head cooling fins.
    group("DoorSeal").box(centre - 0.056 * Y + 0.072 * Z, (0.105, 0.022, 0.012), 0.004)
    group("DoorSeal").box(centre - 0.056 * Y - 0.072 * Z, (0.105, 0.022, 0.012), 0.004)
    for i, h in enumerate(np.arange(-0.068, 0.069, 0.0095)):
        mat = "Forging" if i % 2 == 0 else "Oxide"
        group(mat).box(centre - 0.070 * Y + h * Z, (0.092, 0.009, 0.0036), 0.001)
    group("Brushed").bar(centre - 0.076 * Y - 0.055 * Z, centre - 0.076 * Y + 0.055 * Z, 0.018, 16)
    for dz in (-0.056, 0.056):
        p = centre - side * 0.099 * X + dz * Z
        group("Fasteners").bar(p - 0.012 * Y, p + 0.0025 * Y, 0.0055, 10)


def induction(group):
    # Taper the projecting intake back under the belly. The forward plane
    # leans under the chin and carries a crossed grille over the dark duct.
    n = unit(Y - 0.438 * Z)
    z = np.cross(X, n)
    center = np.array([0, DISC_Y - 0.172, -0.412])
    sections = []
    for x, y, h, w, r in (
        (1.528, -0.548, 0.117, 0.100, 0.024),
        (1.618, -0.5, 0.171, 0.194, 0.029),
        (DISC_Y - 0.286, -0.426, 0.212, 0.212, 0.038),
        (DISC_Y - 0.193, -0.402, 0.180, 0.181, 0.022),
        (DISC_Y - 0.172, -0.412, 0.147, 0.162, 0.015),
    ):
        profile = rounded(w, h, r, 4)
        sections.append((0, x, y) + np.outer(profile[:, 0], X) - np.outer(profile[:, 1], z))
    group("WhitePaint").loft(sections)
    group("DoorSeal").box(center + 0.002 * n, (0.146, 0.010, 0.128), 0.012, 3, (X, n, z), 0.003)
    group("HardRubber").box(center + 0.006 * n, (0.133, 0.003, 0.115), 0.009, 2, (X, n, z))
    for x in np.linspace(-0.058, 0.058, 11):
        group("Charcoal").box(center + x * X + 0.009 * n, (0.002, 0.002, 0.105), axes=(X, n, z))
    for h in np.linspace(-0.05, 0.05, 8):
        group("Charcoal").box(center + 0.010 * n + h * z, (0.127, 0.002, 0.002), axes=(X, n, z))


def exhaust(group):
    # The rim and visible bore follow the starboard branch shown in FDK and BSAA,
    # with mounting clamp collar and adjacent crankcase breather stub.
    p = np.array([0.249, 1.654, -0.473])
    n = unit(0.265 * X - 0.127 * Y - Z)
    group("ExhaustSteel").revolve(
        p,
        n,
        [
            (-0.06, 0.035),
            (0.142, 0.035),
            (0.149, 0.0335),
            (0.149, 0.030),
            (0.140, 0.0295),
            (-0.06, 0.030),
        ],
        32,
        True,
    )
    # Welded stainless clamp collar near cowl exit.
    group("Fasteners").revolve(
        p + 0.048 * n,
        n,
        [(-0.008, 0.035), (-0.008, 0.039), (0.008, 0.039), (0.008, 0.035)],
        24,
        True,
    )
    group("HardRubber").bar(p + 0.091 * n, p + 0.093 * n, 0.0298, 28)
    # Smaller crankcase breather stub beside exhaust exit.
    br = np.array([0.182, 1.620, -0.492])
    group("Oxide").revolve(
        br, n, [(-0.04, 0.011), (0.072, 0.011), (0.075, 0.009), (-0.04, 0.009)], 16, True
    )
    group("HardRubber").bar(br + 0.050 * n, br + 0.052 * n, 0.0088, 12)


def propeller(assembly, base):
    path = "/C172/Powerplant/PropellerDiscMount/PropellerDisc"
    original = UsdGeom.Mesh(base.GetPrimAtPath(path)).GetPointsAttr().Get()
    disc = UsdGeom.Mesh.Define(assembly.stage, path)
    points = original * (RADIUS / 0.95)
    disc.CreatePointsAttr(points)
    disc.CreateExtentAttr(UsdGeom.PointBased.ComputeExtent(points))
    spinner = assembly.group("Powerplant/PropellerHub", "propeller_spinner")
    # The blade plane lies 50 mm ahead of the spinner backplate.
    spinner("WhitePaint", "Spinner").revolve(
        np.zeros(3),
        Y,
        [
            (-0.012, 0.129),
            (-0.009, 0.133),
            (0.009, 0.133),
            (0.036, 0.131),
            (0.074, 0.124),
            (0.107, 0.114),
            (0.148, 0.096),
            (0.198, 0.071),
            (0.240, 0.048),
            (0.287, 0.021),
            (0.307, 0.008),
            (0.311, 0.002),
        ],
        64,
    )
    spinner("DoorSeal", "Backplate").revolve(
        np.zeros(3),
        Y,
        [(-0.016, 0.115), (-0.015, 0.134), (-0.009, 0.134), (-0.009, 0.115)],
        48,
        True,
    )
    for t in np.arange(10) * (2 * np.pi / 10):
        normal = np.cos(t) * X + np.sin(t) * Z
        p = 0.132 * normal + 0.007 * Y
        spinner("Fasteners").bar(p, p + 0.002 * normal, 0.0048, 8)
    blades = assembly.group("Powerplant/PropellerHub", "propeller_blades")
    # An elliptical tip and a 60-inch constant-pitch helix. Section,
    # taper and root transition are estimates from the photographs.
    sections = (
        (0.092, 0.072, 0.046),
        (0.144, 0.083, 0.040),
        (0.194, 0.104, 0.032),
        (0.247, 0.128, 0.027),
        (0.32, 0.143, 0.024),
        (0.442, 0.148, 0.022),
        (0.57, 0.142, 0.018),
        (0.71, 0.131, 0.017),
        (0.836, 0.120, 0.014),
        (0.902, 0.106, 0.013),
        (0.928, 0.089, 0.012),
        (0.947, 0.064, 0.011),
        (0.960, 0.037, 0.008),
        (RADIUS, 0.006, 0.003),
    )
    for side in (-1, 1):
        rings = []
        a, b = circle(20)
        for span, chord, thick in sections:
            pitch = np.arctan2(60 * 0.0254, 2 * np.pi * span)
            through = Y * np.cos(pitch) - side * Z * np.sin(pitch)
            along = Y * np.sin(pitch) + side * Z * np.cos(pitch)
            rings.append(
                span * side * X
                + 0.05 * Y
                + np.outer(a * thick * (1 + b * 0.29) * 0.5, through)
                + np.outer(b * chord * 0.5, along)
            )
        blade = blades("PropBladeSatinBlack", "PropellerBlades")
        blade.loft(rings[:10], caps=False)
        blade.cap(rings[0][::-1])
        tips = blades("PropTipWhite", "PropellerSafetyTips")
        tips.loft(rings[9:], caps=False)
        tips.cap(rings[-1])


def build(assembly, base, islands):
    # The generic dark mesh is the entire shell again with reversed winding.
    assembly.stage.OverridePrim("/C172/Airframe/NoseCowlingIntake").SetActive(False)
    rim = np.vstack(
        [
            trim_skin(assembly.stage, base, name, islands)
            for name in ("NoseCowlingWhite", "NoseCowlingStripe")
        ]
    )
    group = assembly.group("Airframe/NoseBowl", "nose_cowling")
    loops, half = cowl_stations(rim)
    group("WhitePaint").loft(loops, caps=False)
    front = loops[-1]
    spine = np.linspace(front[half], front[0], 37)[1:-1]
    inlet(group, np.vstack((front[: half + 1], spine)), 1)
    inlet(group, np.vstack((front[half:], front[:1], spine[::-1])), -1)
    group("WhitePaint").revolve(
        (0, DISC_Y - 0.095, THRUST_Z),
        Y,
        [(-0.020, 0.127), (0.009, 0.140), (0.017, 0.137), (0.019, 0.134)],
        48,
    )
    group("HardRubber").bar((0, DISC_Y - 0.090, THRUST_Z), (0, DISC_Y - 0.057, THRUST_Z), 0.060, 32)
    fair = group("WhitePaint")
    # Match normals at the two half-bowl seams and over the eased shoulder.
    points = np.vstack(fair.points[:3])
    normals = np.vstack(fair.normals[:3])
    _, ids = np.unique(points.round(6), axis=0, return_inverse=True)
    sums = np.zeros((ids.max() + 1, 3))
    np.add.at(sums, ids, normals)
    fair.normals[:3] = np.split(unit(sums[ids]), np.cumsum([len(a) for a in fair.points[:2]]))
    induction(group)
    exhaust(group)
    propeller(assembly, base)
