"""1980s Cessna 172P cabin glazing, reveals, headliner, upholstery, doors, and seats."""

from collections import Counter

import c172_upholstery as upholstery
import canopy
import numpy as np
from pxr import UsdGeom
from surfaces import Mesh, X, Y, Z, fair_curve, rounded, unit


def glazing(assembly, base):
    """Build single double-sided panes and trace exterior seals and interior reveals."""
    glass_path = "/C172/Airframe/CabinGlass"
    glass = UsdGeom.Mesh(base.GetPrimAtPath(glass_path))
    vertices, ids = np.unique(np.array(glass.GetPointsAttr().Get()), axis=0, return_inverse=True)
    original = ids[np.array(glass.GetFaceVertexIndicesAttr().Get()).reshape(-1, 3)]
    faces = np.unique(np.sort(original, axis=1), axis=0)
    surface = Mesh()
    edges = Counter(tuple(sorted((i, j))) for face in faces for i, j in zip(face, np.roll(face, 1)))
    rim = [pair for pair, n in edges.items() if n == 1]
    cabin = assembly.group("Cabin/WindowReveals")
    outer = assembly.group("Airframe/WindowSurrounds", "cabin_exterior")
    while rim:
        loop = list(rim.pop())
        while loop[-1] != loop[0]:
            e = next(e for e in rim if loop[-1] in e)
            loop.append(e[1] if loop[-1] == e[0] else e[0])
            rim.remove(e)
        path = vertices[loop[:-1]]
        if path[:, 1].max() > 0.8:
            canopy.windscreen(assembly, surface, path)
            continue
        inset_window(surface, outer, cabin, path)
    mesh = UsdGeom.Mesh.Define(assembly.stage, glass_path)
    surface.write(mesh)
    mesh.CreateDoubleSidedAttr(True)


def inset_window(glass, outer, cabin, rim):
    """Rounded inset opening with a continuous molded interior return and outer seal."""
    normal = unit(np.cross(rim, np.roll(rim, -1, axis=0)).sum(0))
    if normal @ (rim.mean(0) - [0, -0.25, 0.22]) < 0:
        rim = rim[::-1]
        normal = -normal
    path = []
    for a, b, c in zip(np.roll(rim, 1, axis=0), rim, np.roll(rim, -1, axis=0)):
        d1, d2 = a - b, c - b
        start = b + d1 * min(0.43, 0.044 / np.linalg.norm(d1))
        end = b + d2 * min(0.43, 0.044 / np.linalg.norm(d2))
        bend = np.dot(unit(d1), unit(d2))
        if bend < -0.97:
            path.append(b)
            continue
        samples = 4 if bend > -0.60 else 2
        for t in np.linspace(0, 1, samples):
            path.append((1 - t) ** 2 * start + 2 * t * (1 - t) * b + t * t * end)
    path = np.asarray(path)
    ids = np.arange(len(path))
    faces = np.stack((ids, np.roll(ids, -1), np.full_like(ids, len(path))), 1)
    glass.add(np.vstack((path, path.mean(0))), faces)
    tangent = unit(np.roll(path, -1, axis=0) - np.roll(path, 1, axis=0))
    inward = unit(np.cross(normal, tangent))
    normals = np.broadcast_to(normal, path.shape)

    def band(mesh, profile):
        canopy.surround(mesh, path, inward, normals, profile, closed=True)

    band(outer("WhitePaint"), [(-0.012, -0.005), (0.001, -0.005), (0.001, 0.002), (-0.011, 0.001)])
    band(
        outer("DoorSeal"),
        [(-0.004, -0.006), (0.006, -0.005), (0.007, 0.001), (0.004, 0.004), (-0.004, 0.003)],
    )
    band(
        cabin("DoorTrim"),
        [
            (-0.013, -0.039),
            (-0.002, -0.039),
            (0.004, -0.035),
            (0.006, -0.025),
            (0.006, -0.008),
            (-0.012, -0.008),
        ],
    )
    band(
        cabin("DoorSeal"),
        [(0, -0.012), (0.008, -0.014), (0.009, -0.004), (0.006, -0.003), (0, -0.003)],
    )


def door_rails(part, side):
    """Fit upper and lower door mouldings between the front and centre pillars."""
    upper = [
        (-0.654, 0.442, 0.526),
        (-0.577, 0.450, 0.565),
        (-0.510, 0.472, 0.580),
        (0.045, 0.524, 0.667),
        (0.115, 0.528, 0.677),
        (0.207, 0.488, 0.665),
        (0.271, 0.482, 0.648),
    ]

    def rail(y, z, ceiling):
        return [
            (side * x, y, h)
            for x, h in [
                (0.530, z),
                (0.504, z),
                (0.493, z + 0.003),
                (0.485, z + 0.013),
                (0.479, z + 0.026),
                (0.473, ceiling - 0.025),
                (0.468, ceiling),
                (0.519, ceiling),
            ]
        ]

    canopy.section(part("DoorTrim"), [rail(*sample) for sample in upper])
    lower = [
        (-0.641, 0.085),
        (-0.558, 0.085),
        (-0.480, 0.065),
        (-0.162, 0.090),
        (0.250, 0.142),
        (0.316, 0.148),
        (0.416, 0.153),
        (0.557, 0.148),
        (0.660, 0.120),
    ]

    def ledge(y, z):
        return [
            (side * x, y, h)
            for x, h in [
                (0.520, z - 0.096),
                (0.471, z - 0.096),
                (0.471, z - 0.030),
                (0.469, z - 0.015),
                (0.474, z - 0.005),
                (0.486, z),
                (0.506, z + 0.001),
                (0.522, z),
            ]
        ]

    canopy.section(part("DoorTrim"), [ledge(*sample) for sample in lower])
    jamb = []
    section = rounded(0.040, 0.047, 0.009, 2)
    for y, z in [(0.306, 0.134), (0.310, 0.181), (0.276, 0.255), (0.193, 0.477), (0.177, 0.516)]:
        jamb.append([(side * (0.509 + x), y + v, z) for x, v in section])
    canopy.section(part("DoorTrim"), jamb)


def rear_belts(part, side, y):
    """Short rear lap straps and outboard buckles resting on the bench cushion."""
    strap = [
        (side * x, y + dy, z)
        for x, dy, z in (
            (0.014, -0.200, -0.300),
            (0.021, -0.158, -0.243),
            (0.050, -0.132, -0.238),
            (0.085, -0.118, -0.236),
            (0.130, -0.112, -0.236),
            (0.175, -0.108, -0.236),
        )
    ]
    part("Webbing").sweep(strap, 1.0, Z, section=rounded(0.042, 0.006, 0.002, 2))
    buckle = np.array(strap[-1])
    part("Yoke").box(buckle, (0.044, 0.020, 0.050), 0.005, bevel=0.004)
    part("Brushed").box(buckle + 0.009 * Y, (0.028, 0.006, 0.036), 0.003)
    part("Charcoal").box(buckle + 0.012 * Y, (0.021, 0.003, 0.026), 0.002)


def seat_pair(assembly, front):
    """1980s Cessna 172P Skyhawk II front bucket seats or split-back rear bench."""
    part = assembly.group("Cabin/" + ("FrontSeats" if front else "RearBench"))
    y = 0.004 if front else -0.870
    centre = 0.225 if front else 0.201
    for side in (-1, 1):
        x = side * centre
        upright = np.array([0, -0.135, 0.99085])
        ahead = np.cross(upright, X)
        back = np.array([x, y - 0.238, 0.029 if front else -0.034])
        height = 0.648 if front else 0.532
        # Vinyl bolsters and head end around a woven tweed centre in two channels.
        low, shoulder = -height / 2, height / 2 - 0.130
        upholstery.padded(
            part("Leather"),
            back,
            0.405 if front else 0.391,
            height,
            0.126,
            (-X, upright, ahead),
            seams=[
                ((-0.112, low), (-0.112, height / 2)),
                ((0.112, low), (0.112, height / 2)),
                ((-0.112, shoulder), (0.112, shoulder)),
                ((-0.112, -0.060), (0.112, -0.060)),
            ],
            bolster=0.112 if front else None,
            cloth=(part("Textile"), [((-0.112, low + 0.060), (0.112, shoulder))]),
            gap=part("SeamGap"),
        )
        for dx in (-0.068, 0.068):
            p = back + dx * X + (height * 0.5 - 0.027) * upright
            part("Chrome").bar(p, p + 0.106 * upright, 0.0065)
        head = back + (height * 0.5 + 0.088) * upright
        upholstery.padded(part("Leather"), head, 0.253, 0.133, 0.125, (-X, upright, ahead))
        if front:
            upholstery.padded(
                part("Leather"),
                np.array([x, y, -0.324]),
                0.410,
                0.488,
                0.141,
                seams=[
                    ((-0.114, -0.244), (-0.114, 0.244)),
                    ((0.114, -0.244), (0.114, 0.244)),
                    ((-0.114, 0.110), (0.114, 0.110)),
                    ((-0.114, -0.040), (0.114, -0.040)),
                ],
                bolster=0.114,
                cloth=(part("Textile"), [((-0.114, -0.196), (0.114, 0.110))]),
                gap=part("SeamGap"),
            )
        for dx in (-0.129, 0.129):
            part("Brushed").box((x + dx, y, -0.468), (0.023, 0.555, 0.017), 0.003)
            part("Charcoal").box((x + dx, y, -0.420), (0.023, 0.332, 0.090), 0.008)
        part("Webbing").box((x, y, -0.392), (0.344, 0.399, 0.034), 0.015)
        if front:
            buckle = np.array([x - side * 0.174, y - 0.130, -0.209])
            part("Webbing").box(buckle - 0.042 * Z, (0.028, 0.050, 0.128), 0.011)
            part("Yoke").box(buckle, (0.033, 0.057, 0.057), 0.008, bevel=0.004)
            part("Red").box(buckle + 0.028 * Z, (0.022, 0.037, 0.005), 0.002)
        else:
            rear_belts(part, side, y)
        belt = upholstery.shoulder_belt(side, centre, y, back, height, ahead, upright)
        part("Webbing").sweep(belt, 1.0, X, section=rounded(0.038, 0.004, 0.001, 1))
        part("Webbing").bar(np.array(belt[0]) - 0.065 * Y - 0.046 * Z, belt[0], 0.009)
        part("Fasteners").box(np.array(belt[0]), (0.043, 0.019, 0.027), 0.004)
        part("Fasteners").box(np.array(belt[3]) + 0.007 * Y, (0.041, 0.009, 0.032), 0.004)
        part("Charcoal").box(np.array(belt[3]) + 0.012 * Y, (0.034, 0.006, 0.023), 0.004)
        if front:
            p = back - 0.066 * ahead - 0.125 * upright
            part("Leather").box(p, (0.296, 0.017, 0.222), 0.027, 3, (X, ahead, upright), 0.007)
            p = p + 0.104 * upright - 0.007 * ahead
            part("Piping").bar(p - 0.134 * X, p + 0.134 * X, 0.003)
    if not front:
        # Two places divided by a raised strip, with the front seats' tweed in each.
        seams, tweed = [], []
        for side in (-1, 1):
            inner, outer = side * 0.078, side * 0.318
            tweed.append(((min(inner, outer), -0.190), (max(inner, outer), 0.110)))
            seams += [
                ((inner, -0.2395), (inner, 0.2395)),
                ((outer, -0.2395), (outer, 0.2395)),
                ((inner, 0.110), (outer, 0.110)),
                ((inner, -0.040), (outer, -0.040)),
            ]
        upholstery.padded(
            part("Leather"),
            np.array([0, y, -0.324]),
            0.830,
            0.479,
            0.141,
            seams=seams,
            cloth=(part("Textile"), tweed),
            gap=part("SeamGap"),
        )


def side_walls(part, side):
    """Interior door trims, textile panels, sculpted armrests, latches, and B-pillars."""
    axes = (Y, -X, Z)
    part("DoorTrim").box(
        (side * 0.495, -0.101, -0.193), (0.918, 0.019, 0.497), 0.059, 4, axes, 0.009
    )
    part("Textile").box(
        (side * 0.482, -0.151, -0.096), (0.723, 0.012, 0.150), 0.041, 3, axes, 0.003
    )
    part("Leather").box(
        (side * 0.467, -0.191, -0.180), (0.565, 0.072, 0.065), 0.027, 3, axes, 0.019
    )
    part("Carpet").box((side * 0.477, -0.100, -0.429), (0.900, 0.036, 0.105), 0.036, 2, axes)
    part("Carpet").box((side * 0.477, 0.591, -0.289), (0.496, 0.032, 0.396), 0.014, 3, axes, 0.004)
    part("Shroud").box((side * 0.475, -0.092, -0.309), (0.480, 0.021, 0.152), 0.017, 3, axes, 0.004)
    part("Piping").box((side * 0.465, -0.092, -0.237), (0.478, 0.018, 0.013), 0.006, 2, axes)
    # Recessed door handle pocket and brushed latch lever.
    part("Yoke").box((side * 0.474, 0.126, -0.085), (0.105, 0.024, 0.042), 0.013, 2, axes)
    part("Brushed").box((side * 0.461, 0.119, -0.082), (0.072, 0.012, 0.015), 0.006, 2, axes)
    part("DoorTrim").box((side * 0.445, -0.898, -0.213), (0.646, 0.032, 0.475), 0.031, 3, axes)
    part("Textile").box((side * 0.429, -0.872, -0.111), (0.458, 0.014, 0.116), 0.037, 3, axes)
    part("DoorTrim").box(
        (side * 0.505, -0.612, 0.071), (0.069, 0.027, 0.972), 0.028, 3, axes, 0.007
    )
    door_rails(part, side)
    # Hinged window latch handle.
    part("Yoke").bar((side * 0.508, -0.379, 0.085), (side * 0.483, -0.379, 0.085), 0.017, 16)
    part("Brushed").bar((side * 0.483, -0.379, 0.085), (side * 0.483, -0.321, 0.089), 0.005, 12)


def interior(assembly):
    """Floor carpet, firewall kick, smooth curved headliner, dome console, visors, side walls."""
    part = assembly.group("Cabin/Lining")
    part("Carpet").box((0, -0.194, -0.490), (0.961, 2.161, 0.026), 0.010, 3)
    part("Carpet").box((0, 0.834, -0.245), (0.981, 0.041, 0.484), 0.048, 3)
    part("Carpet").box((0, -1.371, -0.166), (0.796, 0.046, 0.641), 0.024, 3)
    part("DoorTrim").box((0, -1.530, 0.129), (0.727, 0.397, 0.021), 0.009, 3)

    # Sculpted curved headliner tucked strictly inside the high-wing roof skin.
    roof = [
        (-0.911, 0.610, 0.475),
        (-0.756, 0.642, 0.494),
        (-0.230, 0.709, 0.506),
        (0.102, 0.747, 0.506),
        (0.292, 0.761, 0.501),
        (0.390, 0.745, 0.472),
    ]
    loops = []
    for y_r, z_r, w_r in roof:
        loops.append(
            [
                (w_r * u, y_r, z_r + dz)
                for u, dz in [
                    (-1.0, -0.101),
                    (-0.87, -0.012),
                    (0.0, 0.015),
                    (0.87, -0.012),
                    (1.0, -0.101),
                    (1.0, -0.125),
                    (0.86, -0.032),
                    (0.0, -0.005),
                    (-0.86, -0.032),
                    (-1.0, -0.125),
                ]
            ]
        )
    part("DoorTrim").brow(loops)

    # Overhead cabin speaker / dome-light console.
    part("Textile").box((0, 0.087, 0.724), (0.142, 0.347, 0.045), 0.021, 3)
    part("Charcoal").box((0, 0.058, 0.700), (0.099, 0.098, 0.011), 0.004, 2)
    for side in (-1, 1):
        side_walls(part, side)
        x = -0.232 if side < 0 else 0.268
        part("Charcoal").box((x, 0.532, -0.473), (0.272, 0.010, 0.392), 0.026, 3, (X, Z, -Y), 0.004)
        for y_pad in np.linspace(0.376, 0.682, 13):
            part("Shroud").box((x, y_pad, -0.467), (0.236, 0.006, 0.003), 0.001)
        part("Selector").bar(
            (side * 0.025, 0.078, 0.700), (side * 0.025, 0.078, 0.692), 0.017, 20
        )
        # Stowed translucent tinted sun visors on chrome rods, clear of the pilot sightline.
        visors = assembly.group("Cabin/Visors", "cabin_interior")
        visors("VisorTint").box((side * 0.269, 0.181, 0.716), (0.331, 0.176, 0.010), 0.010, 3)
        part("Chrome").bar(
            (side * 0.091, 0.253, 0.702), (side * 0.438, 0.253, 0.702), 0.006, 14
        )


def build(assembly, base):
    glazing(assembly, base)
    interior(assembly)
    seat_pair(assembly, True)
    seat_pair(assembly, False)
