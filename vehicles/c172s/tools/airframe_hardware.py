"""Sculpted wing lights, stall inlet, heated pitot, static wicks, tail light and articulated trim tab."""

import numpy as np
from exterior import Skin
from pxr import UsdGeom
from surfaces import Mesh, X, Y, Z, circle, rounded, triangles, unit

# Starboard elevator trailing edge slope from c172.usdc:
# (0.2109, -0.5576, 0.0125) -> (1.4799, -0.3850, 0.0125).
ELEV_TE_SLOPE = (-0.3850 - (-0.5576)) / (1.4799 - 0.2109)
TAB_X0 = 0.225
TAB_X1 = 0.725
TAB_CHORD = 0.112
TAB_GAP = 0.0025


def elev_te_y(x):
    return -0.5576 + ELEV_TE_SLOPE * (x - 0.2109)


def elev_hinge_y(x):
    return elev_te_y(x) + TAB_CHORD


def wingtip_lights(assembly, base):
    """Sculpted Whelen aerodynamic wingtip nav/strobe housings, reflectors and lenses."""
    wing_x = Skin(base, ["HighWingTrim"], 0)
    housing = assembly.group("Airframe/WingLights", "wing_hardware")
    for side, hand, nav_mat, nav_x in (
        (-1, "Left", "NavRed", -5.44),
        (1, "Right", "NavGreen", 5.40),
    ):
        # Preserve /C172/Airframe/NavLightRight exact centroid (5.40, 0.27, 0.80) for reference.rs.
        nav_c = np.array([nav_x, 0.270, 0.800])
        strobe_c = np.array([nav_x, 0.200, 0.800])
        tip_in = wing_x.point((0.235, 0.800), side)[0] - side * 0.012
        # Aerodynamic teardrop wingtip light pod housing bridging nav + strobe bays.
        pod_loops = []
        for dy, w_out, h_z in (
            (0.068, 0.008, 0.014),
            (0.052, 0.022, 0.024),
            (0.028, 0.030, 0.029),
            (-0.010, 0.032, 0.030),
            (-0.058, 0.030, 0.028),
            (-0.095, 0.022, 0.023),
            (-0.125, 0.010, 0.014),
        ):
            sec = rounded(w_out, h_z * 2.0, min(w_out, h_z) * 0.45, 4)
            cx = tip_in + side * (w_out * 0.5)
            ring = np.array([cx, 0.235 + dy, 0.800]) + np.outer(sec[:, 0], side * X) + np.outer(sec[:, 1], Z)
            if side < 0:
                ring = ring[::-1]
            pod_loops.append(ring)
        housing("AnodizedBlack").loft(pod_loops)
        # Bezel retaining screws on top & bottom of the wingtip light pod.
        for sy in (0.285, 0.175):
            for sz in (-0.022, 0.022):
                p = np.array([nav_x - side * 0.006, sy, 0.800 + sz])
                housing("Fasteners").bar(p - 0.003 * Z * np.sign(sz), p + 0.002 * Z * np.sign(sz), 0.0022, 8)
        # Parabolic chrome reflector cup behind nav lens & strobe flash tube.
        nav_axis = unit(side * 0.72 * X + 0.69 * Y)
        housing("Chrome").revolve(
            nav_c - 0.008 * nav_axis,
            nav_axis,
            [(0.0, 0.004), (0.004, 0.012), (0.010, 0.016), (0.012, 0.017)],
            20,
        )
        # Sculpted red/green navigation lens keeping /C172/Airframe/NavLight{Left,Right} path.
        nav_lens = assembly.group("Airframe", "cabin_exterior")(nav_mat, "NavLight" + hand)
        nav_lens.revolve(
            nav_c - 0.014 * nav_axis,
            nav_axis,
            [
                (0.0, 0.0155),
                (0.009, 0.0185),
                (0.018, 0.0190),
                (0.025, 0.0155),
                (0.029, 0.0090),
                (0.031, 0.0025),
            ],
            24,
        )
        # Aft strobe quartz flash cup + domed clear acrylic lens (beacon_light).
        stb_axis = unit(side * 0.94 * X - 0.34 * Y)
        housing("Chrome").revolve(
            strobe_c - 0.006 * stb_axis,
            stb_axis,
            [(0.0, 0.004), (0.004, 0.011), (0.009, 0.015)],
            20,
        )
        strobe = assembly.group("Airframe", "beacon_light")("LensClear", "Strobe" + hand)
        strobe.revolve(
            strobe_c - 0.012 * stb_axis,
            stb_axis,
            [
                (0.0, 0.0145),
                (0.008, 0.0170),
                (0.016, 0.0168),
                (0.022, 0.0135),
                (0.026, 0.0075),
                (0.0275, 0.0022),
            ],
            24,
        )


def landing_lights(assembly, base):
    """Recessed left-wing leading-edge dual PAR-36 landing/taxi light housing and clear cover."""
    wing_y = Skin(base, ["HighWingTrim"], 1)
    housing = assembly.group("Airframe/WingLights", "wing_hardware")
    lights = assembly.group("Airframe", "landing_light")
    cover = assembly.group("Airframe/WingLights", "cabin_glass")

    p_land = wing_y.point((0.735, -2.95), 1)
    p_taxi = wing_y.point((0.735, -3.17), 1)
    center = 0.5 * (p_land + p_taxi)
    span_vec = unit(p_land - p_taxi)
    fwd = unit(np.cross(Z, span_vec))
    up = np.cross(span_vec, fwd)

    # Compact leading-edge surround bezel nestled cleanly inside the wing airfoil thickness.
    housing("AnodizedBlack").box(
        center - 0.017 * fwd, (0.336, 0.016, 0.066), 0.018, 5, (span_vec, fwd, up), bevel=0.003
    )
    housing("HardRubber").box(
        center - 0.021 * fwd, (0.312, 0.012, 0.052), 0.014, 4, (span_vec, fwd, up)
    )
    # 8 perimeter stainless bezel screws.
    for dx in (-0.152, -0.052, 0.052, 0.152):
        for dz in (-0.028, 0.028):
            sp = center + dx * span_vec + dz * up - 0.008 * fwd
            housing("Fasteners").bar(sp - 0.004 * fwd, sp + 0.0018 * fwd, 0.0022, 8)

    # Dual parabolic chrome reflector bowls + PAR-36 landing & taxi glass bulbs.
    for name, pt in (("LandingLight", p_land), ("TaxiLight", p_taxi)):
        bowl = pt - 0.016 * fwd
        housing("Chrome").revolve(
            bowl,
            fwd,
            [
                (0.0, 0.008),
                (0.004, 0.018),
                (0.009, 0.024),
                (0.014, 0.027),
                (0.016, 0.027),
                (0.016, 0.0245),
                (0.009, 0.022),
                (0.004, 0.015),
            ],
            32,
            True,
        )
        # Retaining clamp ring around each PAR-36 lamp.
        housing("Brushed").revolve(
            bowl + 0.014 * fwd,
            fwd,
            [(0.0025, 0.0245), (0.0, 0.0245), (0.0, 0.0285), (0.0025, 0.0285)],
            32,
            True,
        )
        lights("LandingLens", name).revolve(
            bowl + 0.007 * fwd,
            fwd,
            [
                (0.0, 0.022),
                (0.005, 0.024),
                (0.009, 0.022),
                (0.012, 0.016),
                (0.0135, 0.007),
                (0.014, 0.002),
            ],
            32,
        )

    # Curved clear acrylic leading-edge cover seated flush in front of the lamps.
    cover_x = np.linspace(-0.154, 0.154, 17)
    cover_z = np.linspace(-0.026, 0.026, 9)
    grid = np.empty((len(cover_z), len(cover_x), 3))
    for iz, dz in enumerate(cover_z):
        bulge = 0.006 * (1.0 - (dz / 0.026) ** 2)
        for ix, dx in enumerate(cover_x):
            grid[iz, ix] = center + dx * span_vec + dz * up + (0.001 + bulge) * fwd
    idx = np.arange(grid.size // 3).reshape(grid.shape[:2])
    faces = triangles(idx[:-1, :-1], idx[:-1, 1:], idx[1:, 1:], idx[1:, :-1])
    cover("CoverGlass", "LandingLightCover").add(grid, faces)


def stall_warning(assembly, base):
    """Sculpted Cessna pneumatic reed stall-warning inlet bezel and internal vane."""
    wing_y = Skin(base, ["HighWingTrim"], 1)
    p = wing_y.point((0.722, -1.90), 1)
    p_l = wing_y.point((0.722, -1.94), 1)
    p_r = wing_y.point((0.722, -1.86), 1)
    span = unit(p_r - p_l)
    fwd = unit(np.cross(Z, span))
    up = np.cross(span, fwd)
    hw = assembly.group("Airframe/WingHardware", "wing_hardware")
    hw("Brushed").box(p + 0.001 * fwd, (0.062, 0.005, 0.024), 0.006, 3, (span, fwd, up), bevel=0.0012)
    hw("InletDark", "StallWarningInlet").box(
        p + 0.0028 * fwd, (0.036, 0.003, 0.011), 0.0025, 2, (span, fwd, up)
    )
    hw("Brass").box(p + 0.0032 * fwd - 0.001 * up, (0.022, 0.004, 0.0022), 0.0005, 1, (span, fwd, up))
    for side in (-1, 1):
        rp = p + side * 0.024 * span + 0.0032 * fwd
        hw("Fasteners").bar(rp - 0.002 * fwd, rp + 0.0012 * fwd, 0.0018, 8)


def pitot_probe(assembly, base):
    """Sculpted heated Cessna L-shaped pitot mast, conformal base and chamfered tube."""
    wing_z = Skin(base, ["HighWingTrim"], 2)
    hw = assembly.group("Airframe/WingHardware", "wing_hardware")
    x0, y0 = -2.40, 0.285
    root = wing_z.point((x0, y0), -1)

    # Conformal oval mounting gasket + painted mounting plate + 4 screws.
    u, v = circle(20)
    def plate_ring(rx, ry, off):
        return np.array([wing_z.point((x0 + rx * a, y0 + ry * b), -1, off) for a, b in zip(u, v)])[::-1]

    hw("DoorSeal").loft([plate_ring(0.022, 0.044, h) for h in (-0.002, 0.0025)])
    hw("WhitePaint").loft(
        [plate_ring(0.020, 0.041, 0.001), plate_ring(0.019, 0.039, 0.005), plate_ring(0.014, 0.032, 0.009)]
    )
    for sx in (-0.011, 0.011):
        for sy in (-0.026, 0.026):
            fp = wing_z.point((x0 + sx, y0 + sy), -1, 0.005)
            hw("Fasteners").bar(fp + 0.002 * Z, fp - 0.0025 * Z, 0.0024, 8)

    # Streamlined airfoil swept mast blade curving smoothly down to the probe elbow.
    elbow = np.array([x0, y0 - 0.018, 0.585])
    foil_y = 0.5 * v
    foil_x = 0.5 * u * (0.72 + 0.36 * v)
    rings = []
    for t in np.linspace(0.0, 1.0, 8):
        z_t = root[2] - 0.004 + t * (elbow[2] - (root[2] - 0.004))
        y_t = y0 + t * (elbow[1] - y0) - 0.006 * np.sin(t * np.pi)
        chord = 0.056 - 0.018 * t
        thick = 0.015 - 0.004 * t
        ring = np.array([x0, y_t, z_t]) + np.outer(foil_x * thick, X) + np.outer(foil_y * chord, Y)
        rings.append(ring[::-1])
    hw("WhitePaint", "PitotMast").loft(rings[:6])
    hw("Chrome").loft(rings[5:])

    # Stepped stainless heated pitot tube with chamfered ram-air orifice and drain hole.
    tube_start = elbow - 0.020 * Y
    hw("Chrome", "PitotTube").revolve(
        tube_start,
        Y,
        [
            (0.000, 0.0068),
            (0.006, 0.0085),
            (0.055, 0.0085),
            (0.062, 0.0074),
            (0.165, 0.0074),
            (0.175, 0.0060),
            (0.240, 0.0056),
            (0.244, 0.0048),
            (0.244, 0.0032),
            (0.228, 0.0032),
            (0.228, 0.0005),
        ],
        24,
    )
    hw("HardRubber").bar(tube_start + 0.232 * Y, tube_start + 0.243 * Y, 0.0031, 16)
    hw("HardRubber").bar(elbow + 0.08 * Y - 0.006 * Z, elbow + 0.08 * Y - 0.0082 * Z, 0.0014, 8)


def clip_polygon(poly, fn):
    """Sutherland-Hodgman clip of a 3D polygon keeping vertices with fn(p) >= 0."""
    if len(poly) < 3:
        return []
    out = []
    n = len(poly)
    for i in range(n):
        a = poly[i]
        b = poly[(i + 1) % n]
        fa, fb = fn(a), fn(b)
        if fa >= 0.0:
            out.append(a)
            if fb < 0.0:
                t = fa / (fa - fb)
                out.append(a + t * (b - a))
        elif fb >= 0.0:
            t = fa / (fa - fb)
            out.append(a + t * (b - a))
    return out


def fan_polygon(poly, mesh):
    """Triangulate a convex 3D polygon with its true flat normal."""
    if len(poly) < 3:
        return
    pts = np.asarray(poly, dtype=float)
    # Remove near-duplicate adjacent vertices.
    keep = [0]
    for i in range(1, len(pts)):
        if np.linalg.norm(pts[i] - pts[keep[-1]]) > 1e-6:
            keep.append(i)
    if len(keep) > 1 and np.linalg.norm(pts[keep[0]] - pts[keep[-1]]) <= 1e-6:
        keep.pop()
    if len(keep) < 3:
        return
    pts = pts[keep]
    tri_idx = [(0, i, i + 1) for i in range(1, len(pts) - 1)]
    # Check non-degenerate area.
    valid = []
    for i, j, k in tri_idx:
        if np.linalg.norm(np.cross(pts[j] - pts[i], pts[k] - pts[i])) > 1e-9:
            valid.append((i, j, k))
    if valid:
        mesh.add(pts, valid)


def elev_z_bounds(x, y):
    """Upper and lower surface Z of the starboard elevator airfoil wedge at (x, y)."""
    # Leading edge at y = 0.0018: z_top tapers 0.0302 -> 0.0262, z_bot tapers -0.0366 -> -0.0405.
    # Trailing edge at y = elev_te_y(x): both surfaces meet at z = 0.0125.
    u = np.clip((x - 0.025) / (1.4845 - 0.025), 0.0, 1.0)
    z_top_le = 0.0302 + u * (0.0262 - 0.0302)
    z_bot_le = -0.0366 + u * (-0.0405 - (-0.0366))
    y_te = elev_te_y(x)
    s = np.clip((y - y_te) / (0.0018 - y_te), 0.0, 1.0)
    return 0.0125 + s * (z_top_le - 0.0125), 0.0125 + s * (z_bot_le - 0.0125)


def elevator_trim_tab(assembly, base):
    """Cut a real starboard trim-tab opening in Elevator/Surface and build an articulated TrimTab."""
    el_path = "/C172/ControlSurfaces/Elevator/Surface"
    orig = UsdGeom.Mesh(base.GetPrimAtPath(el_path))
    pts = np.asarray(orig.GetPointsAttr().Get(), dtype=float)
    faces = np.asarray(orig.GetFaceVertexIndicesAttr().Get()).reshape(-1, 3)

    # Exact complement clipping against starboard cutout R = [TAB_X0, TAB_X1] x (-inf, elev_hinge_y(x)].
    cut_mesh = assembly.group("ControlSurfaces/Elevator", "elevator")("WhitePaint", "Surface")
    for f in faces:
        tri = [pts[f[0]], pts[f[1]], pts[f[2]]]
        if max(p[0] for p in tri) <= TAB_X0 + 1e-6 or min(p[0] for p in tri) >= TAB_X1 - 1e-6:
            fan_polygon(tri, cut_mesh)
            continue
        left = clip_polygon(tri, lambda p: TAB_X0 - p[0])
        mid_right = clip_polygon(tri, lambda p: p[0] - TAB_X0)
        right = clip_polygon(mid_right, lambda p: p[0] - TAB_X1)
        mid = clip_polygon(mid_right, lambda p: TAB_X1 - p[0])
        fwd = clip_polygon(mid, lambda p: p[1] - elev_hinge_y(p[0]))
        for poly in (left, right, fwd):
            fan_polygon(poly, cut_mesh)

    # Close the 3 internal bay walls of the cut elevator cleanly.
    def wall_quad(p0, p1, p2, p3, hint):
        n = np.cross(p1 - p0, p2 - p0)
        if np.dot(n, hint) < 0:
            p1, p3 = p3, p1
        fan_polygon([p0, p1, p2, p3], cut_mesh)

    zt0h, zb0h = elev_z_bounds(TAB_X0, elev_hinge_y(TAB_X0))
    zt1h, zb1h = elev_z_bounds(TAB_X1, elev_hinge_y(TAB_X1))
    # Forward hinge spar web facing aft (-Y).
    wall_quad(
        np.array([TAB_X0, elev_hinge_y(TAB_X0), zb0h]),
        np.array([TAB_X1, elev_hinge_y(TAB_X1), zb1h]),
        np.array([TAB_X1, elev_hinge_y(TAB_X1), zt1h]),
        np.array([TAB_X0, elev_hinge_y(TAB_X0), zt0h]),
        -Y,
    )
    # Inboard cheek facing +X and outboard cheek facing -X (triangular to trailing edge).
    for x_w, hint in ((TAB_X0, X), (TAB_X1, -X)):
        zt, zb = elev_z_bounds(x_w, elev_hinge_y(x_w))
        p_te = np.array([x_w, elev_te_y(x_w), 0.0125])
        p_top = np.array([x_w, elev_hinge_y(x_w), zt])
        p_bot = np.array([x_w, elev_hinge_y(x_w), zb])
        n = np.cross(p_top - p_te, p_bot - p_te)
        if np.dot(n, hint) < 0:
            p_top, p_bot = p_bot, p_top
        fan_polygon([p_te, p_top, p_bot], cut_mesh)

    # Articulated sculpted TrimTab inside the cutout with 2.5 mm gap + piano hinge + control horn.
    xm = 0.5 * (TAB_X0 + TAB_X1)
    yh_m = elev_hinge_y(xm)
    zt_m, zb_m = elev_z_bounds(xm, yh_m)
    hinge_origin = np.array([xm, yh_m, 0.5 * (zt_m + zb_m)])
    hinge_axis = unit(np.array([1.0, ELEV_TE_SLOPE, 0.0]))
    tab_joints = [("trim_elevator", hinge_origin, hinge_axis, -1.0, False)]
    tab_group = assembly.group("ControlSurfaces/Elevator/TrimTab", "elevator", tab_joints)
    tab = tab_group("WhitePaint", "Surface")

    tx0, tx1 = TAB_X0 + TAB_GAP, TAB_X1 - TAB_GAP
    # Build airfoil cross-section rings from tx0 to tx1 (leading-edge nose roll to trailing edge).
    loops = []
    for x in np.linspace(tx0, tx1, 13):
        yh = elev_hinge_y(x) - TAB_GAP
        yt = elev_te_y(x)
        zt, zb = elev_z_bounds(x, yh)
        zm = 0.5 * (zt + zb)
        r_le = 0.5 * (zt - zb)
        # Counter-clockwise in YZ looking along +X (outward along +X): Y x Z = +X.
        prof = [
            (yt, 0.0125 - 0.0014),
            (yh - 0.004, zb),
            (yh + 0.0005, zm - 0.72 * r_le),
            (yh + 0.0022, zm),
            (yh + 0.0005, zm + 0.72 * r_le),
            (yh - 0.004, zt),
            (yt, 0.0125 + 0.0014),
        ]
        loops.append([(x, py, pz) for py, pz in prof])
    tab.loft(loops)

    # Subtle Cessna pressed chordwise stiffening ribs on upper and lower trim-tab skins.
    ribs = tab_group("WhitePaint", "Pressings")
    for rx in np.linspace(tx0 + 0.045, tx1 - 0.045, 7):
        yh = elev_hinge_y(rx) - 0.016
        yt = elev_te_y(rx) + 0.012
        for surf in (-1, 1):
            zt_f, zb_f = elev_z_bounds(rx, yh)
            zt_a, zb_a = elev_z_bounds(rx, yt)
            z_f = zt_f if surf > 0 else zb_f
            z_a = zt_a if surf > 0 else zb_a
            ribs.bar((rx, yh, z_f + surf * 0.001), (rx, yt, z_a + surf * 0.001), 0.0024, 6)

    # Piano-hinge barrel knuckles along the swept hinge line.
    h0 = np.array([tx0 + 0.01, elev_hinge_y(tx0 + 0.01), hinge_origin[2]])
    h1 = np.array([tx1 - 0.01, elev_hinge_y(tx1 - 0.01), hinge_origin[2]])
    tab_group("Brushed", "Hinge").bar(h0, h1, 0.0032, 12)

    # Under-elevator trim-tab control horn + clevis + threaded actuator pushrod.
    hx = 0.36
    hy = elev_hinge_y(hx) - 0.022
    _, hzb = elev_z_bounds(hx, hy)
    tab_group("WhitePaint", "Horn").box((hx, hy, hzb - 0.014), (0.005, 0.024, 0.028), 0.002, 2)
    tab_group("Chrome", "Clevis").bar((hx - 0.005, hy, hzb - 0.024), (hx + 0.005, hy, hzb - 0.024), 0.0026, 8)
    # Fixed elevator-side actuator pushrod extending forward from the horn.
    el_hw = assembly.group("ControlSurfaces/Elevator", "elevator")
    el_hw("Chrome", "TrimPushrod").bar(
        (hx, hy + 0.004, hzb - 0.024), (hx, hy + 0.145, hzb - 0.006), 0.0026, 10
    )


def rudder_tail_light(assembly, base):
    """Sculpted streamlined tail-light fairing, reflector and domed clear lens on Rudder."""
    rud = assembly.group("ControlSurfaces/Rudder", "rudder")
    # Rudder trailing edge at z = 0.125 sits at (-0.015, -0.604, 0.125) in Rudder local frame.
    c = np.array([-0.015, -0.604, 0.125])
    # Streamlined white fairing straddling the rudder trailing edge.
    rud("WhitePaint", "TailLightFairing").revolve(
        c + 0.030 * Y,
        -Y,
        [
            (0.000, 0.007),
            (0.012, 0.015),
            (0.028, 0.0175),
            (0.042, 0.0165),
            (0.048, 0.0145),
        ],
        24,
    )
    rud("DoorSeal", "TailLightSeal").bar(c - 0.015 * Y, c - 0.020 * Y, 0.0152, 20)
    rud("Chrome", "TailLightReflector").bar(c - 0.019 * Y, c - 0.022 * Y, 0.0128, 20)
    rud("LensClear", "TailLight").revolve(
        c - 0.019 * Y,
        -Y,
        [
            (0.000, 0.0135),
            (0.008, 0.0142),
            (0.016, 0.0122),
            (0.022, 0.0082),
            (0.025, 0.0025),
        ],
        24,
    )


def static_wick(group, base_pt, prefix, length=0.105):
    """Molded conductive mounting shoe + 2 rivets + tapered fiberglass rod + discharge tip."""
    p = np.asarray(base_pt, dtype=float)
    # Tapered black conductive base mounted flush onto trailing edge.
    group("HardRubber", prefix + "Base").box(p + 0.008 * Y, (0.009, 0.028, 0.0065), 0.0024, 2)
    for dy in (0.004, 0.015):
        group("Fasteners", prefix + "Rivets").bar(
            p + dy * Y - 0.0038 * Z, p + dy * Y + 0.0038 * Z, 0.0014, 6
        )
    group("BrakeSteel", prefix).bar(p - 0.004 * Y, p - (length + 0.004) * Y, 0.0024, 10, tip=0.0014)
    group("Chrome", prefix + "Tip").bar(
        p - (length + 0.002) * Y, p - (length + 0.014) * Y, 0.0016, 8, tip=0.0007
    )


def trailing_edge_point(pts, x_target):
    """Interpolate the aftmost trailing-edge (y, z) at span station x_target."""
    # Group vertices by x within 30 mm bins and pick aftmost y in each bin.
    xs = np.unique(np.round(pts[:, 0], 2))
    te = []
    for ux in xs:
        m = pts[np.abs(pts[:, 0] - ux) < 0.03]
        if len(m):
            te.append(m[np.argmin(m[:, 1])])
    te = np.array(te)
    te = te[np.argsort(te[:, 0])]
    return np.array(
        [x_target, float(np.interp(x_target, te[:, 0], te[:, 1])), float(np.interp(x_target, te[:, 0], te[:, 2]))]
    )


def static_wicks(assembly, base):
    """All 7 static dischargers seated flush on their actual moving control surface trailing edges."""
    for hand, xs in (("Left", (-0.95, -0.55)), ("Right", (0.95, 0.55))):
        path = "ControlSurfaces/Aileron" + hand
        pts = np.asarray(UsdGeom.Mesh(base.GetPrimAtPath("/C172/" + path + "/Surface")).GetPointsAttr().Get())
        grp = assembly.group(path, "aileron_" + hand.lower())
        for label, sx in zip(("Outer", "Inner"), xs):
            static_wick(grp, trailing_edge_point(pts, sx), "StaticWick" + label)

    el_grp = assembly.group("ControlSurfaces/Elevator", "elevator")
    for label, sx in (("Left", -1.30), ("Right", 1.30)):
        # Symmetric elevator trailing edge formula (exact on starboard, mirrored on port).
        y_te = elev_te_y(abs(sx))
        static_wick(el_grp, np.array([sx, y_te, 0.0125]), "StaticWick" + label)

    # Rudder upper static wick seated flush on actual rudder trailing edge at z = 1.62.
    rpts = np.asarray(
        UsdGeom.Mesh(base.GetPrimAtPath("/C172/ControlSurfaces/Rudder/Surface")).GetPointsAttr().Get()
    )
    # Rudder trailing edge runs linearly from (-0.0151, -0.6042, 0.1256) to (-0.014, -1.1168, 1.7556).
    t_z = (1.62 - 0.1256) / (1.7556 - 0.1256)
    r_te = np.array([-0.0151, -0.6042, 0.1256]) + t_z * np.array(
        [-0.014 - (-0.0151), -1.1168 - (-0.6042), 1.7556 - 0.1256]
    )
    rud_grp = assembly.group("ControlSurfaces/Rudder", "rudder")
    static_wick(rud_grp, r_te, "StaticWick")


def build(assembly, base):
    wingtip_lights(assembly, base)
    landing_lights(assembly, base)
    stall_warning(assembly, base)
    pitot_probe(assembly, base)
    elevator_trim_tab(assembly, base)
    rudder_tail_light(assembly, base)
    static_wicks(assembly, base)
