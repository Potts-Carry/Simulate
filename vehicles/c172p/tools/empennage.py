"""Cut articulated C172P right-elevator trim tab, tail hinges, balance horns, rudder tab & root fairings."""

import numpy as np
from exterior import Skin
from pxr import UsdGeom
from surfaces import X, Y, Z, circle, unit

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
    keep = [0]
    for i in range(1, len(pts)):
        if np.linalg.norm(pts[i] - pts[keep[-1]]) > 1e-6:
            keep.append(i)
    if len(keep) > 1 and np.linalg.norm(pts[keep[0]] - pts[keep[-1]]) <= 1e-6:
        keep.pop()
    if len(keep) < 3:
        return
    pts = pts[keep]
    valid = []
    for i in range(1, len(pts) - 1):
        if np.linalg.norm(np.cross(pts[i] - pts[0], pts[i + 1] - pts[0])) > 1e-9:
            valid.append((0, i, i + 1))
    if valid:
        mesh.add(pts, valid)


def elev_z_bounds(x, y):
    """Upper and lower surface Z of the starboard elevator airfoil wedge at (x, y)."""
    u = np.clip((x - 0.025) / (1.4845 - 0.025), 0.0, 1.0)
    z_top_le = 0.0302 + u * (0.0262 - 0.0302)
    z_bot_le = -0.0366 + u * (-0.0405 - (-0.0366))
    y_te = elev_te_y(x)
    s = np.clip((y - y_te) / (0.0018 - y_te), 0.0, 1.0)
    return 0.0125 + s * (z_top_le - 0.0125), 0.0125 + s * (z_bot_le - 0.0125)


def elevator_trim_tab(assembly, base):
    """Cut a real starboard trim-tab bay in Elevator/Surface and build articulated TrimTab."""
    el_path = "/C172/ControlSurfaces/Elevator/Surface"
    orig = UsdGeom.Mesh(base.GetPrimAtPath(el_path))
    pts = np.asarray(orig.GetPointsAttr().Get(), dtype=float)
    faces = np.asarray(orig.GetFaceVertexIndicesAttr().Get()).reshape(-1, 3)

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

    # Close all 3 internal bay walls of the cut elevator cleanly.
    def wall_quad(p0, p1, p2, p3, hint):
        n = np.cross(p1 - p0, p2 - p0)
        if np.dot(n, hint) < 0:
            p1, p3 = p3, p1
        fan_polygon([p0, p1, p2, p3], cut_mesh)

    zt0h, zb0h = elev_z_bounds(TAB_X0, elev_hinge_y(TAB_X0))
    zt1h, zb1h = elev_z_bounds(TAB_X1, elev_hinge_y(TAB_X1))
    wall_quad(
        np.array([TAB_X0, elev_hinge_y(TAB_X0), zb0h]),
        np.array([TAB_X1, elev_hinge_y(TAB_X1), zb1h]),
        np.array([TAB_X1, elev_hinge_y(TAB_X1), zt1h]),
        np.array([TAB_X0, elev_hinge_y(TAB_X0), zt0h]),
        -Y,
    )
    for x_w, hint in ((TAB_X0, X), (TAB_X1, -X)):
        zt, zb = elev_z_bounds(x_w, elev_hinge_y(x_w))
        p_te = np.array([x_w, elev_te_y(x_w), 0.0125])
        p_top = np.array([x_w, elev_hinge_y(x_w), zt])
        p_bot = np.array([x_w, elev_hinge_y(x_w), zb])
        n = np.cross(p_top - p_te, p_bot - p_te)
        if np.dot(n, hint) < 0:
            p_top, p_bot = p_bot, p_top
        fan_polygon([p_te, p_top, p_bot], cut_mesh)

    # Articulated sculpted TrimTab inside the cutout with 2.5 mm gap, pressed ribs, piano hinge,
    # and underside actuator horn & clevis, wired to ControlChannel::Trim(1) via sim:control0.
    xm = 0.5 * (TAB_X0 + TAB_X1)
    yh_m = elev_hinge_y(xm)
    zt_m, zb_m = elev_z_bounds(xm, yh_m)
    hinge_origin = np.array([xm, yh_m, 0.5 * (zt_m + zb_m)])
    hinge_axis = unit(np.array([1.0, ELEV_TE_SLOPE, 0.0]))
    tab_joints = [("trim_elevator", hinge_origin, hinge_axis, -1.0, False)]
    tab_group = assembly.group("ControlSurfaces/Elevator/TrimTab", "elevator", tab_joints)
    tab = tab_group("WhitePaint", "Surface")

    tx0, tx1 = TAB_X0 + TAB_GAP, TAB_X1 - TAB_GAP
    loops = []
    for x in np.linspace(tx0, tx1, 13):
        yh = elev_hinge_y(x) - TAB_GAP
        yt = elev_te_y(x)
        zt, zb = elev_z_bounds(x, yh)
        zm = 0.5 * (zt + zb)
        r_le = 0.5 * (zt - zb)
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

    # Cessna chordwise pressed stiffening ribs on upper and lower trim-tab skins.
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

    # Swept piano-hinge barrel knuckles along the hinge line.
    h0 = np.array([tx0 + 0.008, elev_hinge_y(tx0 + 0.008), hinge_origin[2]])
    h1 = np.array([tx1 - 0.008, elev_hinge_y(tx1 - 0.008), hinge_origin[2]])
    tab_group("Brushed", "Hinge").bar(h0, h1, 0.0032, 12)
    for frac in np.linspace(0.05, 0.95, 11):
        hp = h0 + frac * (h1 - h0)
        tab_group("Fasteners", "HingeKnuckles").bar(
            hp - 0.006 * hinge_axis, hp + 0.006 * hinge_axis, 0.0038, 10
        )

    # Underside trim-tab control horn, clevis pin, and elevator-side actuator pushrod.
    hx = 0.36
    hy = elev_hinge_y(hx) - 0.022
    _, hzb = elev_z_bounds(hx, hy)
    tab_group("WhitePaint", "Horn").box((hx, hy, hzb - 0.014), (0.005, 0.024, 0.028), 0.002, 2)
    tab_group("Chrome", "Clevis").bar(
        (hx - 0.006, hy, hzb - 0.024), (hx + 0.006, hy, hzb - 0.024), 0.0028, 8
    )
    el_hw = assembly.group("ControlSurfaces/Elevator", "elevator")
    el_hw("Chrome", "TrimPushrod").bar(
        (hx, hy + 0.004, hzb - 0.024), (hx, hy + 0.148, hzb - 0.006), 0.0026, 10
    )


def elevator_hinges_and_balance(assembly):
    """Stabilizer/elevator hinge brackets and outboard aerodynamic mass-balance horns."""
    # Fixed horizontal-stabilizer hinge brackets at y = -4.85, z = -0.22 (world).
    tail_hw = assembly.group("Airframe/TailHardware", "cabin_exterior")
    el_hw = assembly.group("ControlSurfaces/Elevator/Hardware", "elevator")
    for x in (-1.18, -0.32, 0.32, 1.18):
        # Stabilizer-side clevis bracket lugs (world frame).
        tail_hw("Brushed").box((x, -4.842, -0.220), (0.022, 0.026, 0.016), 0.003, 2)
        tail_hw("Chrome").bar((x - 0.016, -4.850, -0.220), (x + 0.016, -4.850, -0.220), 0.0036, 10)
        # Elevator-side mating hinge tongue (Elevator local frame: origin = (0, -4.85, -0.22)).
        el_hw("WhitePaint").box((x, -0.008, -0.004), (0.011, 0.028, 0.016), 0.003, 2)

    # Outboard elevator tip aerodynamic mass-balance horns (nested cleanly forward of hinge line).
    for side in (-1.0, 1.0):
        bx = side * 1.495 if side < 0 else side * 1.474
        loops = []
        for x_off, y_fwd, y_aft, hz in (
            (0.0, 0.015, -0.020, 0.030),
            (side * 0.025, 0.138, -0.035, 0.028),
            (side * 0.068, 0.148, -0.042, 0.024),
            (side * 0.102, 0.132, -0.045, 0.017),
            (side * 0.118, 0.088, -0.042, 0.008),
        ):
            c, s = circle(16)
            ym = 0.5 * (y_fwd + y_aft)
            ry = 0.5 * (y_fwd - y_aft)
            ring = np.column_stack(
                (np.full_like(c, bx + x_off), ym + ry * c, -0.007 + hz * s)
            )
            if side < 0:
                ring = ring[::-1]
            loops.append(ring)
        el_hw("WhitePaint", "BalanceHorn" + ("Left" if side < 0 else "Right")).loft(loops)
        # Lead counterweight balance rivets on upper and lower horn faces.
        for dy in (0.065, 0.105):
            for sz in (-0.021, 0.011):
                el_hw("Fasteners").bar(
                    (bx + side * 0.062, dy, sz - 0.002),
                    (bx + side * 0.062, dy, sz + 0.002),
                    0.0024,
                    8,
                )


def rudder_hardware(assembly):
    """Rudder hinge brackets, lower cable horns, upper mass-balance horn, and ground-adjustable tab."""
    tail_hw = assembly.group("Airframe/TailHardware", "cabin_exterior")
    rud = assembly.group("ControlSurfaces/Rudder/Hardware", "rudder")

    # Swept rudder hinge line in Rudder local frame (origin = (0, -4.86, -0.447)):
    # hinge axis ~(0, -0.2613, 0.9653), centered around x = -0.013.
    # 3 vertical-fin / rudder hinge brackets at lower, mid, and upper fin stations.
    for z_loc, y_loc in ((0.14, -0.038), (0.68, -0.295), (1.28, -0.575)):
        p_world = np.array([-0.013, -4.86 + y_loc, -0.447 + z_loc])
        tail_hw("Brushed").box(p_world + 0.014 * Y, (0.022, 0.026, 0.020), 0.003, 2)
        tail_hw("Chrome").bar(
            p_world - 0.016 * Z, p_world + 0.016 * Z, 0.0036, 10
        )
        rud("WhitePaint").box((-0.013, y_loc - 0.014, z_loc), (0.012, 0.026, 0.018), 0.003, 2)

    # Lower-rudder steering cable control horns & clevises (port and starboard at rudder base).
    for side in (-1.0, 1.0):
        horn_base = np.array([-0.013, -0.025, 0.075])
        horn_tip = np.array([-0.013 + side * 0.062, 0.018, 0.075])
        rud("Forging").bar(horn_base, horn_tip, 0.0052, 10, tip=0.0040)
        rud("Chrome").bar(horn_tip - 0.008 * Z, horn_tip + 0.008 * Z, 0.0038, 10)
        rud("Brushed").bar(horn_tip, horn_tip + 0.045 * Y - side * 0.018 * X, 0.0020, 8)

    # Upper-rudder aerodynamic mass-balance horn cap & counterweight rivets (top leading edge).
    bal_center = np.array([-0.013, -0.640, 1.725])
    rud("WhitePaint", "BalanceHorn").box(bal_center, (0.048, 0.140, 0.095), 0.018, 4, bevel=0.006)
    for dy in (-0.030, 0.025):
        rud("Fasteners").bar(
            bal_center + (-0.026, dy, 0.0), bal_center + (0.026, dy, 0.0), 0.0026, 8
        )

    # Lower-rudder ground-adjustable aluminum trim tab (just above tail-light curve, subtle 3-deg port bend).
    # Actual rudder trailing edge above z = 0.375 runs linearly from (-0.0131, -0.5845, 0.3750)
    # to (-0.0140, -1.1168, 1.7557) in Rudder local coordinates.
    z0, z1 = 0.405, 0.685
    te_start = np.array([-0.0131, -0.5845, 0.3750])
    te_end = np.array([-0.0140, -1.1168, 1.7557])
    te_dir = te_end - te_start
    span_z = te_end[2] - te_start[2]
    p0 = te_start + ((z0 - te_start[2]) / span_z) * te_dir
    p1 = te_start + ((z1 - te_start[2]) / span_z) * te_dir
    tab_loops = []
    # Subtle 3 deg bend to port (-X) as rigged on carbureted O-320 C172Ps for cruise trim.
    bend_x = -0.0022
    for frac in np.linspace(0.0, 1.0, 6):
        pe = p0 + frac * (p1 - p0)
        ring = np.array(
            [
                pe + np.array([0.0028, 0.022, 0.0]),
                pe + np.array([-0.0028, 0.022, 0.0]),
                pe + np.array([bend_x - 0.0014, -0.032, 0.0]),
                pe + np.array([bend_x + 0.0014, -0.032, 0.0]),
            ]
        )
        tab_loops.append(ring)
    rud("WhitePaint", "GroundTrimTab").loft(tab_loops)
    # Brushed riveted mounting strap + 5 flush rivets seated directly on the rudder trailing edge.
    rud("Brushed").bar(p0 + 0.012 * Y, p1 + 0.012 * Y, 0.0040, 10)
    for frac in np.linspace(0.10, 0.90, 5):
        rp = p0 + frac * (p1 - p0) + 0.012 * Y
        rud("Fasteners").bar(rp - 0.0045 * X, rp + 0.0045 * X, 0.0018, 8)


def tail_root_fairings(assembly, base):
    """Smooth horizontal-stabilizer root fairing fillets and rubber root seals on both sides."""
    side_skin = Skin(base, ["CabinWhite", "CabinStripe", "CabinTrim"], 0)
    top_skin = Skin(base, ["CabinWhite", "CabinTrim"], 2)
    tail_hw = assembly.group("Airframe/TailHardware", "cabin_exterior")

    # Port and starboard horizontal-stabilizer-to-tailcone aerodynamic root fairing fillets.
    # Sample actual tapered tailcone wall width at z = -0.10 (above the stabilizer slab) so the
    # fairing hugs the fuselage-to-stabilizer junction tightly along the entire chord.
    ys = np.linspace(-4.22, -4.81, 13)
    for side in (-1.0, 1.0):
        fair_loops = []
        seal_loops = []
        for y in ys:
            x_fuse = side_skin.point((y, -0.100), side)[0]
            x_stab_probe = x_fuse + side * 0.06
            zt = top_skin.point((x_stab_probe, y), 1)[2]
            zb = top_skin.point((x_stab_probe, y), -1)[2]
            taper = np.sin(np.pi * (y - ys[0]) / (ys[-1] - ys[0]))
            fillet_h = 0.004 + 0.014 * taper
            fillet_w = 0.010 + 0.024 * taper
            ring = np.array(
                [
                    (x_fuse - side * 0.010, y, zt + fillet_h),
                    (x_fuse + side * 0.002, y, zt + 0.45 * fillet_h),
                    (x_fuse + side * fillet_w, y, zt + 0.0012),
                    (x_fuse + side * (fillet_w + 0.014), y, zt + 0.0005),
                    (x_fuse + side * (fillet_w + 0.014), y, zb - 0.0005),
                    (x_fuse + side * fillet_w, y, zb - 0.0012),
                    (x_fuse + side * 0.002, y, zb - 0.45 * fillet_h),
                    (x_fuse - side * 0.010, y, zb - fillet_h),
                ]
            )
            if side > 0:
                ring = ring[::-1]
            fair_loops.append(ring)
            # Thin molded rubber trim seal right along the fuselage-to-fairing junction.
            sring = np.array(
                [
                    (x_fuse - side * 0.003, y, zt + fillet_h + 0.0018),
                    (x_fuse + side * 0.002, y, zt + fillet_h + 0.0008),
                    (x_fuse + side * 0.002, y, zb - fillet_h - 0.0008),
                    (x_fuse - side * 0.003, y, zb - fillet_h - 0.0018),
                ]
            )
            if side > 0:
                sring = sring[::-1]
            seal_loops.append(sring)
        tail_hw("WhitePaint", "StabRootFairing" + ("Left" if side < 0 else "Right")).loft(
            fair_loops
        )
        tail_hw("DoorSeal", "StabRootSeal" + ("Left" if side < 0 else "Right")).loft(seal_loops)


def build(assembly, base):
    elevator_trim_tab(assembly, base)
    elevator_hinges_and_balance(assembly)
    rudder_hardware(assembly)
    tail_root_fairings(assembly, base)
