"""Skin-fitted 1980s C172P exterior seams, doors, lights, pitot, static wicks, and trim tab."""

import numpy as np
from cowling import round_shoulders
from pxr import UsdGeom
from surfaces import X, Y, Z, circle, rounded, unit


class Skin:
    """Project onto actual mesh triangles along a coordinate axis, taking the outermost hit."""

    def __init__(self, base, names, axis):
        self.axis = axis
        self.pair = [(axis + 1) % 3, (axis + 2) % 3]
        parts = []
        for name in names:
            path = name if name.startswith("/") else "/C172/Airframe/" + name
            g = UsdGeom.Mesh(base.GetPrimAtPath(path))
            points = np.array(g.GetPointsAttr().Get(), dtype=float)
            faces = np.array(g.GetFaceVertexIndicesAttr().Get()).reshape(-1, 3)
            parts.append(points[faces])
        raw = np.vstack(parts)
        basis = (raw[:, 1:] - raw[:, 0:1])[:, :, self.pair]
        keep = np.abs(np.linalg.det(basis)) > 1e-9
        self.inverse = np.linalg.inv(basis[keep])
        self.tri = raw[keep]
        self.origin = self.tri[:, 0, self.pair]

    def point(self, coords, side, offset=0.0):
        bary = np.einsum("ni,nij->nj", coords - self.origin, self.inverse)
        hits = ((bary >= -1e-6).all(axis=1)) & (bary.sum(axis=1) <= 1.000001)
        if not hits.any():
            raise ValueError(f"no skin under {coords} on side {side}")
        verts = self.tri[hits, :, self.axis]
        heights = verts[:, 0] + ((verts[:, 1:] - verts[:, 0:1]) * bary[hits]).sum(axis=1)
        p = np.empty(3)
        p[self.pair] = coords
        p[self.axis] = side * ((side * heights).max() + offset)
        return p

    def trace(self, mesh, path, side, width, offset, closed=False):
        """A sheet-width seam with both margins fitted to the skin."""
        points = np.asarray(path, dtype=float)
        a, b = (points, np.roll(points, -1, axis=0)) if closed else (points[:-1], points[1:])
        line = []
        for first, last in zip(a, b):
            n = int(np.ceil(np.linalg.norm(last - first) / 0.025))
            line.extend(np.linspace(first, last, n, endpoint=False))
        if not closed:
            line.append(points[-1])
        line = np.array(line)
        tangent = np.roll(line, -1, axis=0) - np.roll(line, 1, axis=0)
        if not closed:
            tangent[0], tangent[-1] = line[1] - line[0], line[-1] - line[-2]
        across = unit(tangent)[:, ::-1] * [1, -1] * (side * width / 2.0)
        vertices = [
            self.point(pt, side, offset)
            for pair in zip(line - across, line + across)
            for pt in pair
        ]
        count = len(vertices)
        faces = []
        for i in range(0, count if closed else count - 2, 2):
            j = (i + 2) % count
            faces.extend([(i, i + 1, j), (i + 1, j + 1, j)])
        mesh.add(round_shoulders(np.array(vertices)), faces)


def doors_and_cowl(assembly, base):
    """Cabin/baggage door seams, handles, hinges, boarding steps, cowl seams, and oil door."""
    shell = Skin(base, ["CabinWhite", "CabinStripe", "NoseCowlingWhite", "NoseCowlingStripe"], 0)
    outer = assembly.group("Airframe/Doors", "cabin_exterior")
    cowl = assembly.group("Airframe/CowlHardware", "nose_cowling")

    for side in (-1, 1):
        normal = side * X
        door = [
            (0.192, 0.499),
            (0.327, 0.166),
            (0.370, 0.065),
            (0.403, -0.427),
            (0.398, -0.463),
            (0.374, -0.487),
            (0.321, -0.501),
            (-0.510, -0.501),
            (-0.570, -0.477),
            (-0.599, -0.438),
            (-0.612, -0.392),
            (-0.612, 0.434),
        ]
        shell.trace(outer("DoorSeal"), door, side, 0.0046, 0.005)
        p = shell.point((-0.386, 0.034), side, 0.007)
        outer("DoorSeal").box(p, (0.011, 0.125, 0.028), 0.004, 2, bevel=0.002)
        outer("Chrome").box(p + 0.007 * normal, (0.009, 0.107, 0.016), 0.004, 3, bevel=0.002)
        outer("Chrome").bar(p + 0.039 * Y, p + 0.039 * Y + 0.015 * normal, 0.014, 14)
        lock = shell.point((-0.293, 0.034), side, 0.001)
        outer("Fasteners").bar(lock, lock + 0.006 * normal, 0.009, 12)
        outer("Oxide").bar(lock + 0.006 * normal, lock + 0.007 * normal, 0.004, 8)
        for z in (0.045, -0.416):
            hinge = shell.point((0.378 if z > 0 else 0.400, z), side, 0.003)
            outer("WhitePaint").bar(hinge - 0.031 * Z, hinge + 0.031 * Z, 0.011, 10)
            outer("Fasteners").bar(hinge - 0.003 * Z, hinge + 0.003 * Z, 0.0114, 10)

        # Upper/lower cowl split seam, firewall seam, and Camloc cowl fasteners.
        split = [(0.971, 0.069), (1.42, 0.074), (1.72, 0.081), (1.75, 0.082)]
        shell.trace(cowl("Seam"), split, side, 0.004, 0.0025)
        shell.trace(
            cowl("Seam"),
            [(0.962, 0.212), (0.972, 0.057), (1.065, -0.106), (1.082, -0.487)],
            side,
            0.005,
            0.005,
        )
        for y_f, z_f in (
            (1.010, 0.069),
            (1.221, 0.071),
            (1.437, 0.075),
            (1.640, 0.078),
            (0.977, 0.140),
            (1.087, -0.198),
            (1.091, -0.414),
        ):
            pt = round_shoulders(shell.point((y_f, z_f), side, 0.003)[None, :])[0]
            cowl("Fasteners").bar(pt - 0.004 * normal, pt + 0.004 * normal, 0.007, 10)
            cowl("DoorSeal").bar(pt + 0.004 * normal, pt + 0.005 * normal, 0.003, 8)

    # Port-side rear baggage door seam and dual key locks.
    baggage = rounded(0.443, 0.477, 0.049, 4) + [-1.503, -0.270]
    shell.trace(outer("DoorSeal"), baggage, -1, 0.004, 0.005, True)
    for y_b in (-1.636, -1.681):
        p = shell.point((y_b, -0.335), -1, 0.004)
        outer("Brushed").bar(p + 0.009 * X, p - 0.003 * X, 0.011, 10)
        outer("Oxide").bar(p - 0.003 * X, p - 0.005 * X, 0.005, 8)

    # Port forward fuselage static pressure port button (matching syspack static_body_m).
    ext_hw = assembly.group("Airframe/ExteriorHardware", "cabin_exterior")
    sp = shell.point((0.82, -0.12), -1, 0.0015)
    ext_hw("Brushed").bar(sp + 0.002 * X, sp - 0.0025 * X, 0.011, 20)
    ext_hw("InletDark").bar(sp - 0.0022 * X, sp - 0.0030 * X, 0.0026, 12)

    # Aft tailcone belly tie-down ring (x = 0.0, y = -4.48).
    belly = Skin(base, ["CabinWhite", "CabinStripe", "CabinTrim"], 2)
    td = belly.point((0.0, -4.48), -1)
    ext_hw("Forging").bar(td + 0.008 * Z, td - 0.013 * Z, 0.016, 16)
    a_t, b_t = circle(20)
    ring = td - 0.036 * Z + 0.025 * (np.outer(a_t, Y) + np.outer(b_t, Z))
    ext_hw("Brushed").sweep(ring, 0.0055, X, 10, True)


def wing_lights_and_probes(assembly, base):
    """Sculpted wingtip nav/strobe housings, recessed landing/taxi bay, stall vane, heated pitot."""
    wing = Skin(base, ["HighWingTrim"], 2)
    hw = assembly.group("Airframe/WingLights", "wing_hardware")
    beacons = assembly.group("Airframe/WingStrobes", "beacon_light")
    lamps = assembly.group("Airframe/WingLandingLamps", "landing_light")

    # Sculpted wingtip aerodynamic nav & strobe light housings with colored lenses & clear strobes.
    for side, tip_x, nav_mat, label in (
        (-1, -5.455, "NavRed", "Left"),
        (1, 5.425, "NavGreen", "Right"),
    ):
        center = np.array([tip_x, 0.235, 0.798])
        # Streamlined white fairing housing blending into wingtip cap.
        hw("WhitePaint").box(center - side * 0.012 * X, (0.044, 0.145, 0.048), 0.018, 4, bevel=0.008)
        hw("Brushed").box(center + side * 0.010 * X, (0.010, 0.118, 0.036), 0.012, 3, bevel=0.003)
        # Forward contoured navigation lens (red port, green starboard).
        nav_c = center + side * 0.014 * X + 0.036 * Y
        hw(nav_mat, "NavLight" + label).revolve(
            nav_c,
            side * X,
            [(-0.006, 0.016), (0.002, 0.018), (0.012, 0.015), (0.019, 0.009), (0.021, 0.002)],
            20,
        )
        # Aft clear anti-collision strobe dome.
        strobe_c = center + side * 0.014 * X - 0.032 * Y
        beacons("LensClear", "Strobe" + label).revolve(
            strobe_c,
            side * X,
            [(-0.005, 0.014), (0.002, 0.015), (0.011, 0.012), (0.016, 0.007), (0.018, 0.002)],
            20,
        )

    # Recessed left-wing leading-edge dual landing & taxi light bay aligned to wing sweep & dihedral.
    p_in = np.array([-2.890, 0.4508, 0.7570])
    p_out = np.array([-3.230, 0.4316, 0.7686])
    bay = 0.5 * (p_in + p_out)
    u_span = unit(p_in - p_out)
    fwd = unit(np.cross(Z, u_span))
    up_le = unit(np.cross(u_span, fwd))
    bay_axes = (u_span, fwd, up_le)

    # Contoured white aerodynamic fairing blending into the leading-edge airfoil (height 68 mm).
    hw("WhitePaint").box(
        bay - 0.012 * fwd, (0.340, 0.040, 0.068), 0.016, 4, axes=bay_axes, bevel=0.008
    )
    # Dark interior reflector pocket and brushed aluminum perimeter bezel flush on the leading edge.
    hw("Charcoal").box(
        bay + 0.006 * fwd, (0.314, 0.006, 0.056), 0.014, 4, axes=bay_axes, bevel=0.002
    )
    hw("Brushed").box(
        bay + 0.008 * fwd, (0.326, 0.006, 0.062), 0.015, 4, axes=bay_axes, bevel=0.002
    )
    # Twin PAR-36 parabolic chrome reflectors and glass lenses cleanly clear of the wing skin.
    for offset, name in ((0.076, "LandingLight"), (-0.076, "TaxiLight")):
        lc = bay + offset * u_span + 0.008 * fwd
        hw("Chrome").revolve(
            lc,
            fwd,
            [(-0.002, 0.014), (0.002, 0.023), (0.008, 0.025), (0.010, 0.025), (0.010, 0.022)],
            28,
            True,
        )
        lamps("LandingLens", name).revolve(
            lc, fwd, [(0.001, 0.021), (0.007, 0.023), (0.012, 0.018), (0.014, 0.008)], 28
        )
    # Contoured clear acrylic leading-edge lens cover with 6 flush perimeter screws.
    u_c, v_c = circle(24)
    cover_loops = []
    for t_s in np.linspace(-0.158, 0.158, 7):
        edge_taper = 1.0 - 0.12 * (t_s / 0.158) ** 4
        ring = []
        for a, b in zip(u_c, v_c):
            # Curved nose arc following the leading edge profile.
            z_off = 0.030 * b * edge_taper
            y_arc = 0.019 * (1.0 - 0.65 * b * b) + 0.0022 * a
            ring.append(bay + t_s * u_span + y_arc * fwd + z_off * up_le)
        cover_loops.append(ring)
    hw("CoverGlass").loft(cover_loops)
    for sx in (-0.148, 0.0, 0.148):
        for sz in (-0.028, 0.028):
            sp = bay + sx * u_span + sz * up_le
            hw("Fasteners").bar(sp + 0.008 * fwd, sp + 0.013 * fwd, 0.0026, 8)

    # Stall-warning recessed leading-edge inlet bezel and lift vane (left wing).
    stall = np.array([-1.900, 0.466, 0.733])
    hw("Brushed").box(stall - 0.004 * Y, (0.058, 0.012, 0.026), 0.004, 2, bevel=0.002)
    hw("InletDark").box(stall + 0.001 * Y, (0.044, 0.008, 0.014), 0.002, 2)
    hw("Chrome").box(stall + 0.007 * Y - 0.002 * Z, (0.026, 0.010, 0.003), 0.001)

    # Heated L-shaped pitot mast and stepped chrome probe cleanly outboard of left lift-strut cuff.
    # Left strut cuff spans x = [-2.521, -2.253]; wing tie-down eye sits at x = -2.575, y = 0.137;
    # D-ECJB underwing registration sits aft of y = 0.150. Place pitot at x = -2.685, y = 0.305.
    px0, py0 = -2.685, 0.305
    pitot_root = wing.point((px0, py0), -1)
    u, v = circle(20)

    def plate_ring(rx, ry, off):
        return np.array(
            [wing.point((px0 + rx * a, py0 + ry * b), -1, off) for a, b in zip(u, v)]
        )[::-1]

    hw("DoorSeal").loft([plate_ring(0.022, 0.044, d) for d in (-0.002, 0.0028)])
    hw("WhitePaint").loft(
        [
            plate_ring(0.020, 0.041, 0.001),
            plate_ring(0.019, 0.039, 0.005),
            plate_ring(0.014, 0.032, 0.009),
        ]
    )
    for sx in (-0.011, 0.011):
        for sy in (-0.026, 0.026):
            fp = wing.point((px0 + sx, py0 + sy), -1, 0.005)
            hw("Fasteners").bar(fp + 0.002 * Z, fp - 0.0025 * Z, 0.0024, 8)
    # Airfoil-section swept white mast blade descending 96 mm beneath the wing to chrome elbow.
    c, s = circle(18)
    sec = np.column_stack((0.0075 * s * (1.0 + 0.32 * c), 0.026 * c))
    mast_loops = []
    for dz, dy, sc in (
        (0.003, 0.0, 1.04),
        (0.025, 0.002, 0.98),
        (0.052, 0.006, 0.91),
        (0.076, 0.010, 0.84),
        (0.095, 0.012, 0.78),
    ):
        mast_loops.append(
            pitot_root
            - dz * Z
            + dy * Y
            + np.outer(sec[:, 0] * sc, X)
            + np.outer(sec[:, 1] * sc, Y)
        )
    hw("WhitePaint", "PitotMast").loft(mast_loops[:4])
    hw("Chrome").loft(mast_loops[3:])
    # Stepped heated chrome pitot probe with chamfered ram-air orifice, dark bore & drain hole.
    probe = pitot_root + np.array([0.0, 0.012, -0.095])
    hw("Chrome", "PitotTube").revolve(
        probe,
        Y,
        [
            (-0.038, 0.0055),
            (-0.032, 0.0084),
            (0.034, 0.0084),
            (0.044, 0.0070),
            (0.168, 0.0070),
            (0.180, 0.0058),
            (0.186, 0.0046),
            (0.186, 0.0032),
            (0.172, 0.0032),
            (0.172, 0.0005),
        ],
        24,
    )
    hw("InletDark").bar(probe + 0.174 * Y, probe + 0.185 * Y, 0.0031, 16)
    hw("InletDark").bar(probe + 0.072 * Y - 0.0055 * Z, probe + 0.072 * Y - 0.0078 * Z, 0.0014, 8)

    # Curved left-wing fuel tank vent tube tucked cleanly behind the left lift-strut upper cuff.
    # Strut cuff aft edge is y = 0.048; vent exits at x = -2.375, y = -0.015 (63 mm cleanly aft).
    vx, vy = -2.375, -0.015
    vroot = wing.point((vx, vy), -1)
    hw("DoorSeal").bar(vroot + 0.003 * Z, vroot - 0.003 * Z, 0.012, 16)
    hw("Brushed").bar(vroot - 0.0015 * Z, vroot - 0.0055 * Z, 0.009, 16)
    for sx in (-0.008, 0.008):
        hw("Fasteners").bar(vroot + sx * X + 0.001 * Z, vroot + sx * X - 0.005 * Z, 0.0016, 8)
    vent_path = [
        vroot + 0.002 * Z,
        vroot - 0.018 * Z,
        vroot - 0.034 * Z + 0.004 * Y,
        vroot - 0.046 * Z + 0.016 * Y,
        vroot - 0.052 * Z + 0.032 * Y,
        vroot - 0.055 * Z + 0.046 * Y,
    ]
    hw("Brushed", "FuelVentTube").sweep(vent_path, 0.0038, X, 12)
    v_tip = vent_path[-1]
    v_dir = unit(vent_path[-1] - vent_path[-2])
    hw("InletDark").bar(v_tip - 0.003 * v_dir, v_tip + 0.0012 * v_dir, 0.0026, 10)


def static_wick(group, base_pt):
    """Contoured static discharger mounting shoe, tapered flexible rod, and tip tuft."""
    group("Charcoal").box(base_pt + 0.005 * Y, (0.012, 0.026, 0.007), 0.0025, 2, bevel=0.001)
    group("Brushed").bar(base_pt - 0.006 * Y, base_pt - 0.014 * Y, 0.0038, 10)
    group("HardRubber").bar(base_pt - 0.012 * Y, base_pt - 0.106 * Y, 0.0026, 10, 0.0015)
    group("Chrome").bar(base_pt - 0.104 * Y, base_pt - 0.114 * Y, 0.0021, 8, 0.0008)


def control_surface_hardware(assembly):
    """Sculpted static wicks, rudder tail-light fairing, and articulated right-elevator trim tab."""
    # Static wicks seated flush on the probed trailing edges of both ailerons.
    ail_l = assembly.group("ControlSurfaces/AileronLeft/StaticWicks", "aileron_left")
    for pt in (np.array([-0.75, -0.305, -0.059]), np.array([0.55, -0.476, -0.128])):
        static_wick(ail_l, pt)

    ail_r = assembly.group("ControlSurfaces/AileronRight/StaticWicks", "aileron_right")
    for pt in (np.array([0.75, -0.308, -0.060]), np.array([-0.56, -0.468, -0.130])):
        static_wick(ail_r, pt)

    # Elevator outboard static wicks seated flush on elevator trailing edge.
    elev = assembly.group("ControlSurfaces/Elevator/StaticWicks", "elevator")
    for sx in (-1.0, 1.0):
        static_wick(elev, np.array([sx * 1.28, -0.412, 0.0125]))

    # Rudder sculpted tail-light fairing + clear dome + upper trailing-edge static wick.
    rud = assembly.group("ControlSurfaces/Rudder/Hardware", "rudder")
    tl = np.array([-0.015, -0.602, 0.126])
    rud("WhitePaint").revolve(
        tl, -Y, [(-0.020, 0.024), (0.004, 0.022), (0.018, 0.017)], 20
    )
    rud("Brushed").revolve(
        tl, -Y, [(0.016, 0.018), (0.022, 0.017), (0.022, 0.013), (0.016, 0.013)], 20, True
    )
    rud("LensClear", "TailLight").revolve(
        tl, -Y, [(0.018, 0.014), (0.028, 0.013), (0.036, 0.009), (0.040, 0.002)], 20
    )
    static_wick(rud, np.array([-0.014, -1.060, 1.615]))


def post_cowling_hardware(assembly):
    """Grab handles, starboard oil-dipstick door, gascolator drain, and O-320 oil breather."""
    cowl_z = Skin(assembly.stage, ["NoseCowlingWhite", "NoseCowlingStripe"], 2)
    belly = Skin(assembly.stage, ["GearStruts", "NoseCowlingWhite"], 2)
    part = assembly.group("Airframe/CowlHardware", "nose_cowling")

    # Two cowl grab handles set cleanly into the reshaped upper cowl ahead of the windscreen.
    for side in (-1, 1):
        normal = unit(side * 0.55 * X + Z)
        a = cowl_z.point((side * 0.429, 0.950), 1)
        b = cowl_z.point((side * 0.429, 1.062), 1)
        delta = b - a
        for foot in (a, b):
            part("WhitePaint").bar(foot - 0.004 * normal, foot + 0.002 * normal, 0.008, 12)
        curve = [
            a + t * delta + h * normal
            for t, h in (
                (0.0, -0.003),
                (0.0, 0.011),
                (0.025, 0.017),
                (0.078, 0.021),
                (0.150, 0.022),
                (0.850, 0.022),
                (0.922, 0.021),
                (0.975, 0.017),
                (1.0, 0.011),
                (1.0, -0.003),
            )
        ]
        part("WhitePaint").sweep(curve, 0.0046, X, 12)

    # Starboard upper-cowl oil-dipstick access door (1982-1987 C172P / F172P station):
    # Seated flush on the smoothly curved upper-starboard cowl deck ABOVE the side livery stripe,
    # with continuous 3D recessed perimeter groove, bevelled flush bezel, inboard piano hinge
    # barrel, and outboard recessed Camloc latch pocket.
    ox, oy = 0.282, 1.320
    ow, ol = 0.132, 0.136
    door_path = rounded(ow, ol, 0.016, 5) + [ox, oy]
    bevel_path = rounded(ow - 0.006, ol - 0.006, 0.013, 5) + [ox, oy]

    def sample_loop(loop, z_off):
        pts_out = []
        for a_pt, b_pt in zip(loop, np.roll(loop, -1, axis=0)):
            steps = max(1, int(np.ceil(np.linalg.norm(b_pt - a_pt) / 0.010)))
            for t_s in np.linspace(0.0, 1.0, steps, endpoint=False):
                xy = a_pt + t_s * (b_pt - a_pt)
                pts_out.append(cowl_z.point(xy, 1, z_off))
        return np.array(pts_out)

    # Project directly onto already-rounded cowl_z (never double-applying round_shoulders!).
    part("DoorSeal", "OilDoorGroove").sweep(sample_loop(door_path, 0.0006), 0.0020, Z, 8, True)
    part("WhitePaint", "OilDoorBevel").sweep(sample_loop(bevel_path, 0.0014), 0.0018, Z, 8, True)

    # Multi-knuckle piano hinge barrel along the inboard edge of the oil door (x = ox - ow/2).
    hx = ox - 0.5 * ow
    h_pts = [cowl_z.point((hx, y_h), 1, 0.0028) for y_h in np.linspace(oy - 0.048, oy + 0.048, 7)]
    part("Chrome").sweep(h_pts, 0.0019, X, 10)
    for k in range(len(h_pts) - 1):
        a_h = h_pts[k] + 0.12 * (h_pts[k + 1] - h_pts[k])
        b_h = h_pts[k] + 0.88 * (h_pts[k + 1] - h_pts[k])
        part("Brushed").bar(a_h, b_h, 0.0033, 12)

    # Recessed Camloc / Hartwell latch pocket near the outboard center edge of the oil door.
    lx = ox + 0.5 * ow - 0.020
    lp = cowl_z.point((lx, oy), 1)
    lp_x = cowl_z.point((lx + 0.02, oy), 1) - lp
    lp_y = cowl_z.point((lx, oy + 0.02), 1) - lp
    ln = unit(np.cross(lp_x, lp_y))
    if ln[2] < 0:
        ln = -ln
    l_fwd = unit(lp_y - np.dot(lp_y, ln) * ln)
    l_right = unit(np.cross(l_fwd, ln))
    part("DoorSeal").revolve(
        lp, ln, [(-0.0015, 0.0125), (0.0024, 0.0125), (0.0032, 0.0105)], 20
    )
    part("InletDark").bar(lp + 0.0012 * ln, lp + 0.0030 * ln, 0.0095, 18)
    part("Brushed").bar(lp + 0.0018 * ln, lp + 0.0038 * ln, 0.0074, 16)
    part("HardRubber").box(
        lp + 0.0040 * ln, (0.0092, 0.0018, 0.0014), 0.0003, axes=(l_right, l_fwd, ln)
    )

    # 3rd fuel drain: nose-belly fuel-strainer (gascolator) quick-drain forward of firewall (port).
    gp = belly.point((-0.115, 1.135), -1)
    part("Brushed").bar(gp + 0.004 * Z, gp - 0.003 * Z, 0.013, 18)
    part("Brass").bar(gp - 0.002 * Z, gp - 0.011 * Z, 0.0075, 6)
    part("Chrome").bar(gp - 0.010 * Z, gp - 0.028 * Z, 0.0038, 12)
    part("InletDark").bar(gp - 0.0265 * Z, gp - 0.0290 * Z, 0.0024, 10)

    # O-320 lower-cowl crankcase breather stub (slanted cut) + compact brass oil quick-drain boss.
    bp = belly.point((0.115, 1.155), -1)
    b_dir = unit(-0.38 * Y - Z)
    part("Brushed").bar(bp + 0.004 * Z, bp - 0.003 * Z, 0.013, 16)
    part("Oxide").bar(bp - 0.001 * Z, bp + 0.052 * b_dir, 0.0068, 14)
    part("InletDark").bar(bp + 0.048 * b_dir, bp + 0.0535 * b_dir, 0.0050, 12)
    od = belly.point((0.065, 1.215), -1)
    part("Brushed").bar(od + 0.003 * Z, od - 0.0025 * Z, 0.011, 14)
    part("Brass").bar(od - 0.002 * Z, od - 0.014 * Z, 0.0055, 6)
    part("InletDark").bar(od - 0.013 * Z, od - 0.0148 * Z, 0.0024, 8)


def build(assembly, base):
    doors_and_cowl(assembly, base)
    wing_lights_and_probes(assembly, base)
    control_surface_hardware(assembly)
