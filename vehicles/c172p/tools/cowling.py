"""1982-1987 C172P O-320-D2J cowling, carb-air chin scoop, port exhaust, and 75x57 McCauley prop."""

from collections import Counter

import numpy as np
from pxr import UsdGeom
from stations import DISC_Y, INCH, THRUST_Z, apron
from surfaces import Mesh, X, Y, Z, circle, rounded, unit, weighted_normals

# Join forward nose bowl cleanly at Y = 1.754 m; Bezier profile hugs both 172P nose cheatlines.
JOIN = 1.754
# Published McCauley 1C160/DTM7557 dimensions in design/mccauley_1c160_dtm7557.json.
PROP_DIAMETER_IN = 75.0
PROP_PITCH_IN = 57.0
RADIUS = PROP_DIAMETER_IN * INCH / 2.0


def _shoulder_weights(points):
    """Return smoothed round-shoulder positions and smoothstep displacement weight [0, 1]."""
    x, y, z = points.T
    levels = [1.12, 1.25, 1.40, 1.50, 1.60, 1.70, JOIN]
    upper = z > 0.04
    rx = np.where(
        upper,
        np.interp(y, levels, [0.524, 0.521, 0.514, 0.496, 0.479, 0.454, 0.441]),
        np.interp(y, levels, [0.534, 0.522, 0.502, 0.483, 0.461, 0.436, 0.417]),
    )
    rx = rx - np.where(upper & (x < 0), 0.005, 0.0)
    anchor = np.where(upper, 0.04, -0.24)
    height = np.where(
        upper,
        np.interp(y, levels, [0.341, 0.344, 0.342, 0.334, 0.325, 0.318, 0.312]),
        np.interp(y, levels, [-0.739, -0.716, -0.688, -0.648, -0.602, -0.553, -0.528]),
    )
    t = np.where(upper, (y - 1.12) / 0.57, (y - 1.31) / 0.44)
    z_ramp = np.where(upper, (z - 0.04) / 0.06, (-0.24 - z) / 0.06)
    z_ramp = np.clip(z_ramp, 0.0, 1.0)
    z_smooth = z_ramp * z_ramp * (3.0 - 2.0 * z_ramp)
    t = np.where((z > 0.04) | (z < -0.24), np.clip(t, 0.0, 1.0), 0.0)
    smooth = t * t * (3.0 - 2.0 * t) * z_smooth
    dz = z - anchor
    length = ((np.abs(x) / rx) ** 2.3 + np.abs(dz / (height - anchor)) ** 2.3) ** (1.0 / 2.3)
    correction = ((1.0 / np.maximum(0.01, length)) - 1.0) * smooth
    moved = points + np.outer(correction * x, X) + np.outer(correction * dz, Z)
    return moved, smooth


def round_shoulders(points):
    """Fair the upper and lower cowl corners with tangent elliptical shoulders."""
    return _shoulder_weights(points)[0]


def close_port_exhaust_cutout(vertices, indices):
    """Seal the rough generic port exhaust hole so our sculpted O-320 stack seats watertight."""
    pts, ids = np.unique(vertices[:, :3], axis=0, return_inverse=True)
    edges = Counter((a, b) for face in ids[indices] for a, b in zip(face, np.roll(face, -1)))
    rim = [
        (b, a)
        for a, b in edges
        if (b, a) not in edges
        and all(-0.29 < x < -0.18 and 1.63 < y < 1.75 and z < -0.4 for x, y, z in pts[[a, b]])
    ]
    if len(rim) != 22:
        raise ValueError("generic lower cowling exhaust opening has changed")
    _, original = np.unique(ids, return_index=True)
    loop = vertices[original[np.array(rim)]]
    center = loop.mean(axis=(0, 1))
    patch = np.concatenate((loop, np.tile(center, (len(rim), 1, 1))), axis=1)
    a, b, c = patch[:, :, :3].transpose(1, 0, 2)
    if (np.cross(b - a, c - a)[:, 2] >= 0).any():
        raise ValueError("lower cowling patch must face down")
    return patch


def subdivide(tris):
    """Subdivide cowl shoulder triangles twice without shifting hard seam boundaries."""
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
    """Subdivide and round the cowl and adjacent belly while preserving smooth aft shading."""
    bend = (tris[:, :, 1].max(axis=1) > 1.12) & (
        (tris[:, :, 2].max(axis=1) > 0.04) | (tris[:, :, 2].min(axis=1) < -0.240)
    )
    tris = np.vstack((tris[~bend], subdivide(tris[bend])))
    vertices, indices = np.unique(tris.reshape(-1, 6), axis=0, return_inverse=True)
    moved, smooth = _shoulder_weights(vertices[:, :3])
    vertices[:, :3] = moved
    faces = indices.reshape(-1, 3)
    geom_n = weighted_normals(vertices[:, :3], faces)
    orig_len = np.linalg.norm(vertices[:, 3:6], axis=1, keepdims=True)
    orig_n = np.where(orig_len > 1e-6, vertices[:, 3:6] / np.maximum(1e-6, orig_len), geom_n)
    aligned = (orig_n * geom_n).sum(axis=1) > 0.2
    w = np.where(aligned, smooth, 1.0)[:, None]
    normals = unit((1.0 - w) * orig_n + w * geom_n)
    cleaned = Mesh()
    cleaned.add(vertices[:, :3], faces, normals)
    cleaned.write(output)
    at_join = vertices[:, 1] == JOIN
    return vertices[at_join, :3], normals[at_join]


def trim_skin(stage, base, name, islands):
    """Clip at JOIN, discard generic chin scoop and old grab handles, and fair shoulders."""
    path = "/C172/Airframe/" + name
    source = UsdGeom.Mesh(base.GetPrimAtPath(path))
    xyz = np.array(source.GetPointsAttr().Get(), dtype=float)
    data = np.hstack((apron(xyz), np.array(source.GetNormalsAttr().Get())))
    faces = np.array(source.GetFaceVertexIndicesAttr().Get()).reshape(-1, 3)
    result = []
    for component in islands(xyz, faces):
        if np.abs(xyz[component, 0]).max() < 0.09:
            continue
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
        fill = close_port_exhaust_cutout(vertices, indices.reshape(-1, 3))
        tris = np.vstack((tris, fill))
    return fair_skin(UsdGeom.Mesh.Define(stage, path), tris)


def cowl_stations(rim, rim_nrm):
    """Join the polygonal aft lip with G1 tangent continuity to the O-320 nose bowl."""
    _, uniq = np.unique(np.round(rim, 6), axis=0, return_index=True)
    rim, rim_nrm = rim[uniq], rim_nrm[uniq]
    angle = np.arctan2(rim[:, 0], rim[:, 2] + 0.125) % (2 * np.pi)
    order = np.argsort(angle)
    t = np.unique(np.concatenate((angle, np.arange(128) * (2 * np.pi / 128))))
    n = np.searchsorted(angle[order], t, side="right")
    i0, i1 = order[n - 1], order[n % len(order)]
    start, end = rim[i0], rim[i1]
    normal = np.outer(np.cos(t), X) - np.outer(np.sin(t), Z)
    a = ((start + 0.125 * Z) * normal).sum(axis=1)
    b = ((end - start) * normal).sum(axis=1)
    frac = -(a / b)[:, None]
    joined = start + frac * (end - start)
    joined_n = unit(rim_nrm[i0] + frac * (rim_nrm[i1] - rim_nrm[i0]))
    top = np.cos(t)
    side = np.sin(t)
    stretch = (np.abs(side) ** 2.35 + np.abs(top) ** 2.35) ** (-1.0 / 2.35)
    x, z = side * stretch, top * stretch
    front = (
        (DISC_Y - 0.116) * Y
        - 0.040 * Z
        + np.outer(0.335 * x * (1.0 + 0.105 * z), X)
        + np.outer(0.261 * z, Z)
    )
    tangent = np.outer(0.045 * x, X) + np.outer(0.061 * z, Z)
    # Smooth analytic aft-cowl tangent matching lower-cheek taper without angular ripples.
    tail = joined + 0.104 * Y - tangent * 0.56
    lip = front - 0.023 * Y + tangent
    loops = []
    for u in np.linspace(0.0, 1.0, 11):
        v = 1.0 - u
        loops.append(v**3 * joined + 3 * u * v**2 * tail + 3 * u * u * v * lip + u**3 * front)
    return loops, np.searchsorted(t, np.pi), joined_n


def inlet(group, boundary, side):
    """Rolled D-shaped cooling intake leading into shaded O-320 cylinder baffles and fins."""
    centre = side * 0.216 * X + (DISC_Y - 0.093) * Y + 0.051 * Z
    r = boundary - centre
    r[:, 1] = 0.0
    norm = ((np.abs(r[:, 0]) / 0.069) ** 2.65 + (np.abs(r[:, 2]) / 0.096) ** 2.65) ** (1.0 / 2.65)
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
    for h in np.arange(-0.065, 0.066, 0.013):
        group("Oxide").box(centre - 0.073 * Y + h * Z, (0.086, 0.006, 0.004), 0.001)
    for dz in (-0.056, 0.056):
        p = centre - side * 0.099 * X + dz * Z
        group("Fasteners").bar(p - 0.012 * Y, p + 0.0025 * Y, 0.0055, 8)


def carb_air_scoop(group):
    """1980s C172P O-320 chin carburetor-air induction scoop with recessed filter louvre screen."""
    n = unit(Y - 0.420 * Z)
    z = np.cross(X, n)
    center = np.array([0.0, DISC_Y - 0.170, -0.408])
    sections = []
    for y_s, z_s, h, w, r in (
        (1.525, -0.546, 0.114, 0.106, 0.024),
        (1.615, -0.498, 0.168, 0.198, 0.029),
        (DISC_Y - 0.285, -0.422, 0.208, 0.214, 0.036),
        (DISC_Y - 0.192, -0.398, 0.174, 0.184, 0.020),
        (DISC_Y - 0.170, -0.408, 0.142, 0.166, 0.014),
    ):
        profile = rounded(w, h, r, 4)
        sections.append((0.0, y_s, z_s) + np.outer(profile[:, 0], X) - np.outer(profile[:, 1], z))
    group("WhitePaint").loft(sections)
    # Recessed black intake frame and fine carb-air filter mesh grille.
    group("DoorSeal").box(center + 0.002 * n, (0.150, 0.010, 0.124), 0.011, 3, (X, n, z), 0.003)
    group("HardRubber").box(center + 0.006 * n, (0.136, 0.003, 0.110), 0.008, 2, (X, n, z))
    for x in np.linspace(-0.060, 0.060, 13):
        group("Charcoal").box(center + x * X + 0.009 * n, (0.002, 0.002, 0.102), axes=(X, n, z))
    for h in np.linspace(-0.048, 0.048, 9):
        group("Charcoal").box(center + 0.010 * n + h * z, (0.130, 0.002, 0.002), axes=(X, n, z))


def exhaust_port(group):
    """Lycoming O-320-D2J port-side lower cowl exhaust stack and recessed heat shroud."""
    # Authentic C172P O-320 exits port lower cowl (unlike fuel-injected C172S starboard exhaust).
    p = np.array([-0.236, 1.671, -0.473])
    n = unit(-0.240 * X - 0.135 * Y - Z)
    # Flush heat-shield flange ring where stack exits the lower cowling.
    group("Oxide").revolve(
        p,
        n,
        [(0.012, 0.036), (0.022, 0.047), (0.026, 0.047), (0.028, 0.036)],
        24,
        True,
    )
    # Hollow beveled stainless exhaust pipe with dark soot-lined inner bore.
    group("ExhaustSteel").revolve(
        p,
        n,
        [(-0.055, 0.034), (0.148, 0.034), (0.152, 0.032), (0.152, 0.029), (-0.055, 0.029)],
        28,
        True,
    )
    group("HardRubber").bar(p + 0.092 * n, p + 0.094 * n, 0.0295, 24)


def propeller(assembly, base):
    """McCauley 1C160/DTM7557 75-in diameter, 57-in pitch two-blade propeller and white spinner."""
    path = "/C172/Powerplant/PropellerDiscMount/PropellerDisc"
    original = UsdGeom.Mesh(base.GetPrimAtPath(path)).GetPointsAttr().Get()
    disc = UsdGeom.Mesh.Define(assembly.stage, path)
    points = original * (RADIUS / 0.95)
    disc.CreatePointsAttr(points)
    disc.CreateExtentAttr(UsdGeom.PointBased.ComputeExtent(points))

    spinner = assembly.group("Powerplant/PropellerHub", "propeller_spinner")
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
    # 75-inch radius (0.9525 m) and 57-inch constant-pitch helix matching TCDS 3A12 / DTM7557.
    scale = RADIUS / (76.0 * INCH / 2.0)
    sections = (
        (0.092 * scale, 0.072, 0.045),
        (0.144 * scale, 0.083, 0.039),
        (0.194 * scale, 0.103, 0.031),
        (0.247 * scale, 0.126, 0.026),
        (0.320 * scale, 0.140, 0.023),
        (0.442 * scale, 0.145, 0.021),
        (0.570 * scale, 0.139, 0.018),
        (0.710 * scale, 0.129, 0.016),
        (0.836 * scale, 0.118, 0.014),
        (0.902 * scale, 0.104, 0.013),
        (0.928 * scale, 0.087, 0.012),
        (0.947 * scale, 0.063, 0.011),
        (0.960 * scale, 0.036, 0.008),
        (RADIUS, 0.006, 0.003),
    )
    for side in (-1, 1):
        rings = []
        a, b = circle(20)
        for span, chord, thick in sections:
            pitch = np.arctan2(PROP_PITCH_IN * INCH, 2.0 * np.pi * span)
            through = Y * np.cos(pitch) - side * Z * np.sin(pitch)
            along = Y * np.sin(pitch) + side * Z * np.cos(pitch)
            rings.append(
                span * side * X
                + 0.050 * Y
                + np.outer(a * thick * (1.0 + b * 0.29) * 0.5, through)
                + np.outer(b * chord * 0.5, along)
            )
        blade = blades("PropBladeSatinBlack", "PropellerBlades")
        blade.loft(rings[:10], caps=False)
        blade.cap(rings[0][::-1])
        tips = blades("PropTipWhite", "PropellerSafetyTips")
        tips.loft(rings[9:], caps=False)
        tips.cap(rings[-1])


def build(assembly, base, islands):
    assembly.stage.OverridePrim("/C172/Airframe/NoseCowlingIntake").SetActive(False)
    trimmed = [
        trim_skin(assembly.stage, base, name, islands)
        for name in ("NoseCowlingWhite", "NoseCowlingStripe")
    ]
    rim = np.vstack([r[0] for r in trimmed])
    rim_nrm = np.vstack([r[1] for r in trimmed])
    group = assembly.group("Airframe/NoseBowl", "nose_cowling")
    loops, half, joined_n = cowl_stations(rim, rim_nrm)
    group("WhitePaint").loft(loops, caps=False)
    # Weld ring-0 bowl normals directly to aft-cowl rim normals for an invisible JOIN seam.
    group("WhitePaint").normals[0][: len(joined_n)] = joined_n
    front = loops[-1]
    spine = np.linspace(front[half], front[0], 37)[1:-1]
    inlet(group, np.vstack((front[: half + 1], spine)), 1)
    inlet(group, np.vstack((front[half:], front[:1], spine[::-1])), -1)
    group("WhitePaint").revolve(
        (0.0, DISC_Y - 0.095, THRUST_Z),
        Y,
        [(-0.020, 0.127), (0.009, 0.140), (0.017, 0.137), (0.019, 0.134)],
        48,
    )
    group("HardRubber").bar(
        (0.0, DISC_Y - 0.090, THRUST_Z), (0.0, DISC_Y - 0.057, THRUST_Z), 0.060, 32
    )
    fair = group("WhitePaint")
    points = np.vstack(fair.points[:3])
    normals = np.vstack(fair.normals[:3])
    _, ids = np.unique(points.round(6), axis=0, return_inverse=True)
    sums = np.zeros((ids.max() + 1, 3))
    np.add.at(sums, ids, normals)
    fair.normals[:3] = np.split(unit(sums[ids]), np.cumsum([len(a) for a in fair.points[:2]]))
    carb_air_scoop(group)
    exhaust_port(group)
    propeller(assembly, base)
