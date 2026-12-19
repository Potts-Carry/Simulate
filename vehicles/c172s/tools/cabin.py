"""Cabin furniture, aperture reveals, upholstery and the interior side of each door."""

from collections import Counter

import canopy
import numpy as np
from pxr import UsdGeom
from surfaces import Mesh, X, Y, Z, catmull_rom, knurl_grip, retaining_screw, rounded, unit


def glazing(assembly, base):
    """Trace seals from actual aperture edges rather than an unrelated window outline."""
    glass_path = "/C172/Airframe/CabinGlass"
    glass = UsdGeom.Mesh(base.GetPrimAtPath(glass_path))
    vertices, ids = np.unique(np.array(glass.GetPointsAttr().Get()), axis=0, return_inverse=True)
    original = ids[np.array(glass.GetFaceVertexIndicesAttr().Get()).reshape(-1, 3)]
    # The generic cabin contains coincident inward and outward triangles.
    # Use a single double-sided sheet so rain and transmission apply once.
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
        # The front wraparound pane meets the curved windshield header.
        if path[:, 1].max() > 0.8:
            canopy.windscreen(assembly, surface, path)
            continue
        inset_window(surface, outer, cabin, path)
    mesh = UsdGeom.Mesh.Define(assembly.stage, glass_path)
    surface.write(mesh)
    mesh.CreateDoubleSidedAttr(True)


def inset_window(glass, outer, cabin, rim):
    """Rounded inset opening with a continuous molded internal return."""
    normal = unit(np.cross(rim, np.roll(rim, -1, axis=0)).sum(0))
    if normal @ (rim.mean(0) - [0, -0.25, 0.22]) < 0:
        rim = rim[::-1]
        normal = -normal
    path = []
    for a, b, c in zip(np.roll(rim, 1, axis=0), rim, np.roll(rim, -1, axis=0)):
        d1, d2 = a - b, c - b
        start = b + d1 * min(0.43, 0.044 / np.linalg.norm(d1))
        end = b + d2 * min(0.43, 0.044 / np.linalg.norm(d2))
        # Straight or nearly straight sections need no extra samples.
        bend = np.dot(unit(d1), unit(d2))
        if bend < -0.97:
            path.append(b)
            continue
        samples = 8 if bend > -0.60 else 4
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
    """Fit the upper and lower door mouldings between the two pillars."""
    # The top roll blends into the liner above the slanted window.
    upper = catmull_rom(
        [
            (-0.654, 0.442, 0.526),
            (-0.577, 0.45, 0.565),
            (-0.510, 0.472, 0.580),
            (0.045, 0.524, 0.667),
            (0.115, 0.528, 0.677),
            (0.207, 0.488, 0.665),
            (0.271, 0.482, 0.648),
        ],
        samples_per_seg=4,
    )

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
    lower = catmull_rom(
        [
            (-0.641, 0.085),
            (-0.558, 0.085),
            (-0.480, 0.065),
            (-0.162, 0.09),
            (0.25, 0.142),
            (0.316, 0.148),
            (0.416, 0.153),
            (0.557, 0.148),
            (0.66, 0.120),
        ],
        samples_per_seg=4,
    )

    def ledge(y, z):
        return [
            (side * x, y, h)
            for x, h in [
                (0.520, z - 0.096),
                (0.471, z - 0.096),
                (0.471, z - 0.03),
                (0.469, z - 0.015),
                (0.474, z - 0.005),
                (0.486, z),
                (0.506, z + 0.001),
                (0.522, z),
            ]
        ]

    canopy.section(part("DoorTrim"), [ledge(*sample) for sample in lower])
    # Close the slanted front of the door and leave a slim dark kerf to
    # separate the moving door trim from the upholstered fixed post.
    jamb = []
    section = rounded(0.040, 0.047, 0.009, 4)
    jamb_pts = catmull_rom(
        [(0.306, 0.134), (0.310, 0.181), (0.276, 0.255), (0.193, 0.477), (0.177, 0.516)],
        samples_per_seg=3,
    )
    for y, z in jamb_pts:
        jamb.append([(side * (0.509 + x), y + v, z) for x, v in section])
    canopy.section(part("DoorTrim"), jamb)


def cushion(part, center, width, depth, height, axes=(X, Y, Z), bolstered=False):
    """Continuous convex bolstered cushion. The edge welt follows the outer roll."""
    x, y, z = axes
    loops = []
    stations = (
        (-0.50, 0.80),
        (-0.46, 0.90),
        (-0.39, 0.965),
        (-0.26, 0.995),
        (-0.08, 1.00),
        (0.12, 1.00),
        (0.28, 0.985),
        (0.38, 0.955),
        (0.45, 0.905),
        (0.485, 0.845),
        (0.50, 0.775),
    )
    for v, factor in stations:
        shape = rounded(width * factor, depth * factor, min(width, depth) * 0.19, 6)
        # Subtle lateral bolster crown on the occupant-facing surface.
        crown = np.zeros(len(shape))
        if bolstered and v > 0.0:
            edge_u = np.clip(np.abs(shape[:, 0]) / (width * 0.5 * factor + 1e-6), 0.0, 1.0)
            bolster = np.sin(np.clip((v + 0.1) / 0.6, 0.0, 1.0) * np.pi) * (edge_u**2.4) * 0.011
            crown = bolster
        loops.append(
            center
            + np.outer(height * v + crown, z)
            + np.outer(shape[:, 0], x)
            + np.outer(shape[:, 1], y)
        )
    part("Leather").loft(loops)
    part("Piping").sweep(loops[7], 0.0018, z, 8, True)


def rear_belts(part, side, y):
    # Short lap straps and outboard buckles rest on the cushion, as seen on 172S8060.
    strap = [
        (side * x, y + dy, z)
        for x, dy, z in (
            (0.014, -0.19, -0.31),
            (0.021, -0.154, -0.239),
            (0.074, -0.148, -0.229),
            (0.127, -0.145, -0.228),
            (0.175, -0.141, -0.232),
        )
    ]
    part("Webbing").sweep(strap, 1.0, Z, section=rounded(0.042, 0.006, 0.002, 2))
    buckle = np.array(strap[-1])
    part("Yoke").box(buckle, (0.044, 0.020, 0.050), 0.005, bevel=0.004)
    part("Brushed").box(buckle + 0.009 * Y, (0.028, 0.006, 0.036), 0.003)
    part("Charcoal").box(buckle + 0.012 * Y, (0.021, 0.003, 0.026), 0.002)


def seat_pair(assembly, front):
    part = assembly.group("Cabin/" + ("FrontSeats" if front else "RearBench"))
    y = 0.004 if front else -0.87
    centre = 0.225 if front else 0.201
    for side in (-1, 1):
        x = side * centre
        # Recline the back, the head restraint and its support rods together.
        upright = np.array([0, -0.135, 0.99085])
        ahead = np.cross(upright, X)
        back = np.array([x, y - 0.238, 0.029 if front else -0.034])
        height = 0.648 if front else 0.532
        cushion(part, back, 0.405 if front else 0.391, height, 0.126, (-X, upright, ahead), bolstered=front)
        for dx in (-0.068, 0.068):
            p = back + dx * X + (height * 0.5 - 0.027) * upright
            # Molded plastic headrest guide escutcheon + chrome rod.
            part("Charcoal").revolve(
                p + 0.024 * upright,
                upright,
                [(-0.004, 0.0145), (0.002, 0.0145), (0.006, 0.0115), (0.006, 0.0072), (-0.004, 0.0072)],
                18,
                True,
            )
            part("Chrome").bar(p, p + 0.106 * upright, 0.0065, 16)
        head = back + (height * 0.5 + 0.088) * upright
        cushion(part, head, 0.253, 0.133, 0.125, (-X, upright, ahead))
        # Double vertical and lumbar upholstery seams on the back and seat.
        for dx in (-0.104, 0.104):
            p = back + dx * X + 0.063 * ahead
            part("Piping").bar(p - 0.236 * upright, p + 0.046 * upright, 0.0016, 8)
        for dz in (-0.105, 0.045):
            p = back + 0.063 * ahead + dz * upright
            part("Piping").bar(p - 0.15 * X, p + 0.15 * X, 0.0016, 8)
        if front:
            cushion(part, np.array([x, y, -0.324]), 0.410, 0.488, 0.141, bolstered=True)
        for dx in (-0.104, 0.104):
            p = np.array([x + dx, y, -0.2535])
            part("Piping").bar(p - 0.165 * Y, p + 0.143 * Y, 0.0015, 8)
        # Slotted aluminum seat rails, sculpted base frames and adjustment levers.
        for dx in (-0.129, 0.129):
            part("Brushed").box((x + dx, y, -0.468), (0.025, 0.558, 0.017), 0.003, bevel=0.0015)
            part("Charcoal").box((x + dx, y, -0.459), (0.009, 0.530, 0.003), 0.001)
            for ry in np.linspace(y - 0.23, y + 0.23, 14):
                part("HardRubber").bar((x + dx, ry, -0.460), (x + dx, ry, -0.457), 0.0028, 8)
            part("Charcoal").box((x + dx, y, -0.42), (0.023, 0.332, 0.090), 0.008, bevel=0.003)
        part("Webbing").box((x, y, -0.392), (0.344, 0.399, 0.034), 0.015)
        if front:
            # Front seat-track release bar and outboard recline lever.
            bar_y = y + 0.238
            part("Chrome").sweep(
                [
                    (x - 0.115, bar_y - 0.045, -0.405),
                    (x - 0.105, bar_y + 0.015, -0.405),
                    (x + 0.105, bar_y + 0.015, -0.405),
                    (x + 0.115, bar_y - 0.045, -0.405),
                ],
                0.0045,
                Z,
                10,
            )
            lever_p = np.array([x + side * 0.212, y - 0.095, -0.365])
            part("Chrome").bar(lever_p - side * 0.024 * X, lever_p, 0.0045, 10)
            part("Yoke").box(lever_p + 0.016 * Y, (0.012, 0.056, 0.018), 0.005, 3, bevel=0.002)
            buckle = np.array([x - side * 0.174, y - 0.130, -0.209])
            part("Webbing").box(buckle - 0.042 * Z, (0.028, 0.050, 0.128), 0.011)
            part("Yoke").box(buckle, (0.033, 0.057, 0.057), 0.008, bevel=0.004)
            part("Red").box(buckle + 0.028 * Z, (0.022, 0.037, 0.006), 0.002, bevel=0.001)
        else:
            rear_belts(part, side, y)
        # Stowed three-point harness follows the outboard bolster.
        belt = [
            (side * (centre + 0.175), y - 0.220, back[2] + height / 2 + 0.015),
            (side * (centre + 0.166), y - 0.152, -0.026),
            (side * (centre + 0.19), y - 0.154, -0.186),
            (side * (centre + 0.198), y - 0.101, -0.362),
        ]
        part("Webbing").sweep(belt, 1.0, X, section=rounded(0.038, 0.004, 0.001, 1))
        part("Webbing").bar(np.array(belt[0]) - 0.065 * Y - 0.046 * Z, belt[0], 0.009)
        part("Fasteners").box(np.array(belt[0]), (0.043, 0.019, 0.027), 0.004)
        part("Fasteners").box(np.array(belt[1]) + 0.007 * Y, (0.041, 0.009, 0.032), 0.004)
        part("Charcoal").box(np.array(belt[1]) + 0.012 * Y, (0.034, 0.006, 0.023), 0.004)
        if front:
            # Elastic map pockets stitched onto the back of the front seats.
            p = back - 0.066 * ahead - 0.125 * upright
            part("Leather").box(p, (0.296, 0.017, 0.222), 0.027, 3, (X, ahead, upright), 0.007)
            p = p + 0.104 * upright - 0.007 * ahead
            part("Piping").bar(p - 0.134 * X, p + 0.134 * X, 0.003)
    if not front:
        cushion(part, np.array([0, y, -0.324]), 0.830, 0.479, 0.141)


def side_walls(part, side):
    # +Y points forward, +Z up. This section is inset in the left or right wall.
    axes = (Y, -X, Z)
    part("DoorTrim").box(
        (side * 0.495, -0.101, -0.193), (0.918, 0.019, 0.497), 0.059, 4, axes, 0.009
    )
    part("Textile").box(
        (side * 0.482, -0.151, -0.096), (0.723, 0.012, 0.150), 0.041, 3, axes, 0.003
    )
    # Contoured padded armrest with recessed door-pull well and piping welt.
    arm_y = np.linspace(-0.465, 0.085, 13)
    arm_loops = []
    for y_pos in arm_y:
        t = (y_pos + 0.465) / 0.550
        taper = 0.72 + 0.28 * np.sin(np.clip(t, 0.0, 1.0) * np.pi) ** 0.45
        w_x = 0.068 * taper
        h_z = 0.058 * (0.84 + 0.16 * taper)
        sec = rounded(w_x, h_z, min(w_x, h_z) * 0.36, 4)
        arm_loops.append(
            np.array([side * (0.495 - w_x * 0.5), y_pos, -0.180])
            + np.outer(sec[:, 0], side * X)
            + np.outer(sec[:, 1], Z)
        )
    canopy.section(part("Leather"), arm_loops)
    # Recessed dark finger-pull pocket under forward armrest + chrome trim screws.
    part("Charcoal").box((side * 0.464, -0.055, -0.194), (0.118, 0.014, 0.022), 0.008, 3, axes)
    part("Carpet").box((side * 0.477, -0.10, -0.429), (0.9, 0.036, 0.105), 0.036, 3, axes)
    # Kick panel from the door sill to the firewall. Cover the exposed hinge
    # and meet the floor even where the generic skin leans outboard.
    part("Carpet").box((side * 0.477, 0.591, -0.289), (0.496, 0.032, 0.396), 0.014, 3, axes, 0.004)
    part("Shroud").box((side * 0.475, -0.092, -0.309), (0.48, 0.021, 0.152), 0.017, 4, axes, 0.004)
    part("Piping").box((side * 0.465, -0.092, -0.237), (0.478, 0.018, 0.013), 0.006, 3, axes)
    # Recessed interior door-latch bezel, sculpted chrome handle and lock tab.
    part("Yoke").box((side * 0.474, 0.126, -0.085), (0.112, 0.024, 0.046), 0.014, 4, axes, 0.003)
    part("HardRubber").box((side * 0.468, 0.126, -0.085), (0.092, 0.014, 0.032), 0.009, 3, axes)
    part("Chrome").box((side * 0.459, 0.118, -0.082), (0.076, 0.010, 0.014), 0.006, 3, axes, 0.002)
    part("Chrome").bar((side * 0.472, 0.155, -0.082), (side * 0.456, 0.155, -0.082), 0.0065, 12)
    part("Red").box((side * 0.462, 0.166, -0.085), (0.016, 0.007, 0.010), 0.002, 2, axes)
    for sy in (-0.34, 0.04):
        retaining_screw(part, np.array([side * 0.484, sy, -0.018]), -side * X, 0.0026)
    # Rear wall tapers into the baggage shelf. Cover the base of the aft window.
    part("DoorTrim").box((side * 0.445, -0.898, -0.213), (0.646, 0.032, 0.475), 0.031, 4, axes)
    part("Textile").box((side * 0.429, -0.872, -0.111), (0.458, 0.014, 0.116), 0.037, 4, axes)
    # Centre pillars and upper door trim. The front posts belong to the screen.
    part("DoorTrim").box(
        (side * 0.505, -0.612, 0.071), (0.069, 0.027, 0.972), 0.028, 4, axes, 0.007
    )
    door_rails(part, side)
    # Hinged-window latch base, rotary chrome handle and safety catch.
    part("AnodizedBlack").revolve(
        (side * 0.508, -0.379, 0.085),
        -side * X,
        [(0, 0.0185), (0.014, 0.0175), (0.024, 0.0135), (0.026, 0.010)],
        20,
    )
    part("Chrome").bar((side * 0.484, -0.379, 0.085), (side * 0.482, -0.318, 0.090), 0.005, 12)
    part("Yoke").box((side * 0.481, -0.314, 0.091), (0.024, 0.011, 0.012), 0.004, 3, axes, 0.002)


def interior(assembly):
    part = assembly.group("Cabin/Lining")
    # Keep the footwells and the floor drawn independently of the exterior skin.
    part("Carpet").box((0, -0.194, -0.490), (0.961, 2.161, 0.026), 0.010)
    part("Carpet").box((0, 0.834, -0.245), (0.981, 0.041, 0.484), 0.048)
    part("Carpet").box((0, -1.371, -0.166), (0.796, 0.046, 0.641), 0.024)
    part("DoorTrim").box((0, -1.530, 0.129), (0.727, 0.397, 0.021), 0.009)
    # Smoothly curved interior roof headliner following the high-wing underside.
    roof = catmull_rom(
        [
            (-0.911, 0.610, 0.475),
            (-0.756, 0.642, 0.494),
            (-0.23, 0.709, 0.506),
            (0.102, 0.747, 0.506),
            (0.292, 0.761, 0.501),
            (0.390, 0.745, 0.472),
        ],
        samples_per_seg=4,
    )
    upper_arc = catmull_rom(
        [(-1.0, -0.101), (-0.87, -0.012), (-0.48, 0.008), (0.0, 0.015), (0.48, 0.008), (0.87, -0.012), (1.0, -0.101)],
        samples_per_seg=4,
    )
    lower_arc = catmull_rom(
        [(1.0, -0.125), (0.86, -0.032), (0.48, -0.012), (0.0, -0.005), (-0.48, -0.012), (-0.86, -0.032), (-1.0, -0.125)],
        samples_per_seg=4,
    )
    loops = [
        [(w * u, y, z + dz) for u, dz in upper_arc] + [(w * u, y, z + dz) for u, dz in lower_arc]
        for y, z, w in roof
    ]
    part("DoorTrim").brow(loops)
    # Overhead cabin console: speaker grille, dome light, swivelling map lights and dimmer.
    part("DoorTrim").box((0, 0.087, 0.724), (0.148, 0.355, 0.044), 0.024, 4, bevel=0.008)
    part("Charcoal").box((0, 0.058, 0.701), (0.104, 0.104, 0.011), 0.012, 4, bevel=0.003)
    # Overhead cabin speaker circular grille + concentric acoustic slots.
    part("AnodizedBlack").revolve(
        (0, -0.020, 0.703),
        -Z,
        [(0, 0.046), (0.004, 0.046), (0.005, 0.042), (0.002, 0.040), (0, 0.040)],
        32,
        True,
    )
    part("HardRubber").bar((0, -0.020, 0.703), (0, -0.020, 0.700), 0.040, 28)
    for dy in np.linspace(-0.028, 0.028, 7):
        span = 2.0 * np.sqrt(max(0.035**2 - dy**2, 1e-6))
        part("Charcoal").box((0, -0.020 + dy, 0.699), (span, 0.0024, 0.002), 0.0008)
    # Frosted central dome light + rotary overhead cabin light dimmer.
    part("AnodizedBlack").revolve(
        (0, 0.148, 0.703),
        -Z,
        [(0, 0.026), (0.005, 0.026), (0.006, 0.022), (0.003, 0.020), (0, 0.020)],
        28,
        True,
    )
    part("WhiteJewel").revolve(
        (0, 0.148, 0.702),
        -Z,
        [(0, 0.020), (0.005, 0.019), (0.009, 0.014), (0.011, 0.005)],
        24,
    )
    knurl_grip(part("HardRubber"), (0, 0.198, 0.702), -Z, 0.0085, 0.011, teeth=18, rows=3)
    part("Chrome").bar((0, 0.198, 0.691), (0, 0.198, 0.6895), 0.0060, 16)
    visor_glass = assembly.group("Cabin/Lining", "cabin_glass")
    for side in (-1, 1):
        side_walls(part, side)
        x = -0.232 if side < 0 else 0.268
        # Recessed heel pads over the carpet. Leave the pedal motion clear.
        part("Charcoal").box((x, 0.532, -0.473), (0.272, 0.010, 0.392), 0.026, 4, (X, Z, -Y), 0.004)
        for y in np.linspace(0.376, 0.682, 13):
            part("Shroud").box((x, y, -0.467), (0.236, 0.006, 0.003), 0.001)
        # Overhead swivelling map-light eyeballs.
        part("AnodizedBlack").revolve(
            (side * 0.027, 0.078, 0.701),
            -Z,
            [(0, 0.0185), (0.007, 0.018), (0.010, 0.015), (0.008, 0.012), (0, 0.012)],
            24,
            True,
        )
        part("WhiteJewel").bar((side * 0.027, 0.078, 0.698), (side * 0.027, 0.078, 0.693), 0.0118, 20)
        # Tinted acrylic sun visors stowed against the roof on chrome pivot rods.
        visor_glass("VisorTint", "SunVisors").box(
            (side * 0.269, 0.181, 0.716), (0.326, 0.172, 0.006), 0.014, 4, bevel=0.0015
        )
        part("AnodizedBlack").box((side * 0.269, 0.258, 0.712), (0.332, 0.014, 0.012), 0.004, 3)
        part("Chrome").bar((side * 0.091, 0.258, 0.704), (side * 0.438, 0.258, 0.704), 0.005, 16)
        part("AnodizedBlack").box((side * 0.088, 0.258, 0.712), (0.022, 0.020, 0.022), 0.005, 3)
        part("AnodizedBlack").box((side * 0.440, 0.258, 0.712), (0.020, 0.020, 0.022), 0.005, 3)


def build(assembly, base):
    glazing(assembly, base)
    interior(assembly)
    seat_pair(assembly, True)
    seat_pair(assembly, False)
