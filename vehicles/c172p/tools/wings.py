"""Streamlined lift struts, wing sheet seams, inspection plates, fuel caps, and control pressings."""

import numpy as np
from exterior import Skin
from surfaces import X, Y, Z, circle, rounded, triangles, unit


def strut(assembly, side, hand):
    """Streamlined airfoil lift strut with flared fuselage and wing root cuffs."""
    root = np.array([-0.519 if side < 0 else 0.497, 0.468, -0.614])
    tip = np.array([-2.394 if side < 0 else 2.370, 0.180 if side < 0 else 0.166, 0.606])
    direction = unit(tip - root)
    guide = Y
    mesh = assembly.group("Airframe", "wing_strut")("WhitePaint", "LiftStrut" + hand)
    c, s = circle(24)
    section = np.column_stack((0.086 * c, 0.029 * s * (1.0 + 0.31 * c)))
    t = np.array([0.0, 0.038, 0.066, 0.117, 0.230, 0.420, 0.640, 0.820, 0.934, 0.967, 1.0])
    mesh.sweep(root + np.outer(t, tip - root), 0.94 + 0.10 * t, guide, section=section)
    collar = rounded(0.175, 0.086, 0.041, 3)
    mesh.sweep(
        [root - 0.041 * direction, root + 0.027 * direction, root + 0.078 * direction],
        [1.35, 1.22, 0.98],
        guide,
        section=collar,
    )
    mesh.sweep(
        [tip - 0.062 * direction, tip, tip + 0.055 * direction, tip + 0.106 * direction],
        [1.04, 1.22, 1.37, 1.37],
        guide,
        section=collar,
    )


def inspection(skin, group, xy):
    """Circular underwing inspection plate with recessed seam and four screws."""
    c, s = circle(24)
    path = xy + 0.069 * np.column_stack((c, s))
    skin.trace(group("Seam"), path, -1, 0.003, 0.0016, True)
    center = skin.point(xy, -1, 0.002)
    lid = np.array([skin.point(pt, -1, 0.002) for pt in path])
    ids = np.arange(len(path))
    group("WhitePaint").add(
        np.vstack([lid, center]),
        np.column_stack((ids, np.full(len(ids), len(ids)), np.roll(ids, -1))),
    )
    for i in range(0, 24, 6):
        p = skin.point(0.84 * path[i] + 0.16 * xy, -1, 0.003)
        group("Fasteners").bar(p + 0.003 * Z, p - 0.001 * Z, 0.0045, 6)


def fittings(skin, group, side):
    """Inspection covers, 1980s vented umbrella fuel caps, wing-root sumps, and strut tie-down eyes."""
    for span, y in ((0.87, -0.37), (1.96, -0.43), (2.93, -0.32), (3.62, -0.42), (4.51, -0.38)):
        inspection(skin, group, np.array((side * span, y)))

    # 1980s Cessna unpainted aluminum umbrella vented fuel cap (C156003-0101) + grounding jack hole.
    fx, fy = side * 1.510, -0.098
    p = skin.point((fx, fy), 1)
    px = skin.point((fx + 0.04, fy), 1) - p
    py = skin.point((fx, fy + 0.04), 1) - p
    n_cap = unit(np.cross(px, py))
    if n_cap[2] < 0:
        n_cap = -n_cap
    u_fwd = unit(py - np.dot(py, n_cap) * n_cap)
    u_right = unit(np.cross(u_fwd, n_cap))
    # Countersunk aluminum filler adapter ring + 6 flush perimeter rivets.
    group("Brushed").revolve(
        p, n_cap, [(-0.005, 0.072), (0.0015, 0.072), (0.0035, 0.068), (0.0035, 0.056)], 32
    )
    for ang in np.linspace(0.0, 2.0 * np.pi, 6, endpoint=False):
        rv = p + 0.063 * (np.cos(ang) * u_right + np.sin(ang) * u_fwd)
        group("Fasteners").bar(rv + 0.001 * n_cap, rv + 0.0046 * n_cap, 0.0024, 8)
    # Recessed black neoprene gasket collar + stepped domed silver aluminum umbrella cap lid.
    group("DoorSeal").revolve(
        p, n_cap, [(0.001, 0.058), (0.006, 0.058), (0.007, 0.054)], 32
    )
    group("Brushed").revolve(
        p,
        n_cap,
        [
            (0.005, 0.054),
            (0.011, 0.055),
            (0.015, 0.053),
            (0.0175, 0.046),
            (0.0190, 0.024),
            (0.0195, 0.003),
        ],
        32,
    )
    # Sculpted chordwise raised grip tab (oriented fore-aft along u_fwd) + center umbrella vent dimple.
    group("Chrome").box(
        p + 0.0225 * n_cap,
        (0.022, 0.088, 0.014),
        0.005,
        3,
        axes=(u_right, u_fwd, n_cap),
        bevel=0.003,
    )
    group("InletDark").bar(p + 0.0285 * n_cap, p + 0.0300 * n_cap, 0.0026, 12)
    # Adjacent static grounding jack receptacle inboard-forward of the fuel filler cap.
    gp = skin.point((side * 1.415, -0.028), 1)
    group("Brushed").bar(gp - 0.003 * n_cap, gp + 0.0028 * n_cap, 0.011, 16)
    group("InletDark").bar(gp + 0.0018 * n_cap, gp + 0.0034 * n_cap, 0.0042, 12)

    # 1980s carbureted C172P wing-root quick-drain sump valve (1 under EACH wing root).
    sp = skin.point((side * 0.960, -0.180), -1)
    group("Brushed").bar(sp + 0.003 * Z, sp - 0.0028 * Z, 0.016, 20)
    group("DoorSeal").bar(sp - 0.002 * Z, sp - 0.0045 * Z, 0.010, 16)
    group("Brass").bar(sp - 0.0035 * Z, sp - 0.0135 * Z, 0.0078, 6)
    group("Chrome").bar(sp - 0.013 * Z, sp - 0.0225 * Z, 0.0034, 12)
    group("InletDark").bar(sp - 0.0215 * Z, sp - 0.0232 * Z, 0.0018, 10)

    # Bolted wing-strut tie-down eye cleanly outboard of the upper strut cuff collar.
    p = skin.point((side * 2.575, 0.137), -1)
    group("Brushed").bar(p + 0.004 * Z, p - 0.006 * Z, 0.022, 16)
    group("Fasteners").bar(p - 0.005 * Z, p - 0.013 * Z, 0.014, 6)
    a, b = circle(16)
    eye = p - 0.036 * Z + 0.026 * (np.outer(a, X) + np.outer(b, Z))
    group("Forging").sweep(eye, 0.0056, Y, 8, True)


def flap_tracks(assembly, skin, side, hand):
    """Exposed Cessna 172P slotted-flap track rails, wing hanger shoes, and flap roller carriages."""
    wing_hw = assembly.group("Airframe/WingServices", "wing_hardware")
    flap_origin = np.array([side * 1.580, -0.885, 0.680])
    flap_hw = assembly.group("ControlSurfaces/Flap" + hand + "/Hardware", "flap_" + hand.lower())

    for span in (0.92, 2.18):
        x = side * span
        p_fwd = skin.point((x, -0.68), -1)
        p_mid = skin.point((x, -0.80), -1)
        p_aft = skin.point((x, -0.88), -1)
        # Streamlined painted wing-side rear-spar mounting shoe.
        wing_hw("WhitePaint").box(
            p_fwd - 0.045 * Y - 0.008 * Z, (0.024, 0.125, 0.022), 0.007, 3, bevel=0.003
        )
        # Exposed curved machined aluminum flap track rail sweeping down & aft below flap LE.
        track_path = [
            p_fwd + 0.006 * Z,
            p_mid - 0.018 * Z,
            p_aft - 0.040 * Z,
            p_aft - 0.068 * Y - 0.056 * Z,
            p_aft - 0.115 * Y - 0.062 * Z,
        ]
        rail_sec = rounded(0.012, 0.020, 0.003, 2)
        wing_hw("Brushed").sweep(track_path, 1.0, X, section=rail_sec)
        # Track end stop boss and fastener bolts.
        wing_hw("Fasteners").bar(
            track_path[-1] - 0.008 * X, track_path[-1] + 0.008 * X, 0.0032, 8
        )
        # Flap-side roller carriage arm & chrome roller pin (in Flap local coordinates).
        car_top = p_aft - flap_origin + np.array([0.0, -0.025, 0.006])
        car_bot = p_aft - flap_origin + np.array([0.0, -0.025, -0.042])
        flap_hw("Forging").bar(car_top, car_bot, 0.0068, 10)
        flap_hw("Chrome").bar(car_bot - 0.012 * X, car_bot + 0.012 * X, 0.0052, 12)


def aileron_hinges(assembly, skin, side, hand):
    """Aileron rear-spar hinge brackets, steel hinge pins, and inboard under-wing control horn."""
    wing_hw = assembly.group("Airframe/WingServices", "wing_hardware")
    ail_origin = np.array([side * 3.700, -0.705 if side < 0 else -0.715, 0.740])
    ail_hw = assembly.group(
        "ControlSurfaces/Aileron" + hand + "/Hardware", "aileron_" + hand.lower()
    )
    for span in (2.95, 4.45):
        x = side * span
        p = skin.point((x, -0.70), -1)
        wing_hw("Brushed").box(p + 0.012 * Y - 0.004 * Z, (0.018, 0.032, 0.016), 0.003, 2)
        wing_hw("Chrome").bar(p - 0.014 * X - 0.004 * Z, p + 0.014 * X - 0.004 * Z, 0.0034, 10)
        loc = p - ail_origin
        ail_hw("WhitePaint").box(loc - 0.012 * Y - 0.002 * Z, (0.010, 0.028, 0.014), 0.002, 2)
    # Inboard under-wing aileron pushrod horn + clevis just outboard of flap/aileron split.
    hx = side * 2.84
    hp = skin.point((hx, -0.74), -1) - ail_origin
    ail_hw("Forging").box(hp - 0.014 * Z, (0.006, 0.026, 0.028), 0.002, 2)
    ail_hw("Chrome").bar(hp - 0.008 * X - 0.022 * Z, hp + 0.008 * X - 0.022 * Z, 0.0028, 8)
    ail_hw("Chrome").bar(hp - 0.022 * Z, hp + 0.095 * Y - 0.006 * Z, 0.0028, 8)


def wing_root_scoops(assembly, base):
    """Left and right wing-root leading-edge cabin fresh-air intake scoops."""
    wing_z = Skin(base, ["HighWingTrim"], 2)
    wing_y = Skin(base, ["HighWingTrim"], 1)
    hw = assembly.group("Airframe/WingServices", "wing_hardware")
    for side in (-1, 1):
        x = side * 0.635
        zb = wing_z.point((x, 0.44), -1)[2]
        zt = wing_z.point((x, 0.44), 1)[2]
        z_mid = 0.5 * (zb + zt)
        p_le = wing_y.point((z_mid, x), 1)
        # Streamlined painted teardrop fairing blending back into the wing-root leading edge.
        c, s = circle(18)
        loops = []
        for dy, rx, rz in (
            (-0.075, 0.016, 0.012),
            (-0.045, 0.021, 0.016),
            (-0.015, 0.022, 0.017),
            (0.010, 0.020, 0.016),
            (0.024, 0.017, 0.013),
        ):
            ring = p_le + dy * Y + np.outer(rx * c, X) + np.outer(rz * s, Z)
            loops.append(ring[::-1])
        hw("WhitePaint").loft(loops)
        # Forward brushed aluminum intake lip bezel + dark ram-air duct opening.
        mouth = p_le + 0.024 * Y
        hw("Brushed").revolve(
            mouth, Y, [(-0.004, 0.0165), (0.002, 0.0165), (0.003, 0.0145), (-0.004, 0.0145)], 20, True
        )
        hw("InletDark").bar(mouth - 0.006 * Y, mouth + 0.0015 * Y, 0.0138, 18)
        for sx in (-0.018, 0.018):
            hw("Fasteners").bar(
                p_le + sx * X - 0.025 * Y + 0.013 * Z,
                p_le + sx * X - 0.025 * Y + 0.018 * Z,
                0.0018,
                8,
            )


def pressings(assembly, base, side, hand, flap):
    """Chordwise pressed stiffening ridges sharing the hinge frame of each flap and aileron."""
    name = "Flap" if flap else "Aileron"
    path = "ControlSurfaces/" + name + hand
    skin = Skin(base, ["/C172/" + path + "/Surface"], 2)
    mesh = assembly.group(path, name.lower() + "_" + hand.lower())("WhitePaint", "Pressings")
    limit, count = (0.949, 21) if flap else (1.059, 23)
    for x in np.linspace(-limit, limit, count):
        fore = -0.043 if flap else -0.162 + 0.115 * side * x
        aft = -0.344 if flap else fore - 0.215
        station = [fore, fore - 0.014, aft + 0.014, aft]
        for surface in (-1, 1):
            rows = []
            for y, scale in zip(station, (0.14, 1.0, 1.0, 0.14)):
                row = [
                    skin.point((x + dx * surface * scale, y), surface, h * scale)
                    for dx, h in (
                        (-0.013, 0.0006),
                        (-0.005, 0.0060),
                        (0.005, 0.0060),
                        (0.013, 0.0006),
                    )
                ]
                rows.extend(row)
            base_index = np.arange(16).reshape(4, 4)[:-1, :-1]
            mesh.add(rows, triangles(base_index, base_index + 4, base_index + 5, base_index + 1))


def build(assembly, base):
    skin = Skin(base, ["HighWingTrim"], 2)
    group = assembly.group("Airframe/WingServices", "wing_hardware")
    seam = group("Seam")
    for side, hand in ((-1, "Left"), (1, "Right")):
        strut(assembly, side, hand)
        for surface in (-1, 1):
            for x, fore, aft in (
                (0.680, 0.460, -0.880),
                (1.295, 0.456, -0.880),
                (2.335, 0.455, -0.877),
                (2.592, 0.450, -0.950),
                (3.659, 0.389, -0.831),
                (4.789, 0.336, -0.690),
                (5.091, 0.320, -0.917),
            ):
                skin.trace(seam, [(x * side, fore), (x * side, aft)], surface, 0.003, 0.0015)
            for y in (0.181, -0.570):
                skin.trace(seam, [(0.602 * side, y), (5.133 * side, y)], surface, 0.0033, 0.0018)
        fittings(skin, group, side)
        flap_tracks(assembly, skin, side, hand)
        aileron_hinges(assembly, skin, side, hand)
        pressings(assembly, base, side, hand, True)
        pressings(assembly, base, side, hand, False)
    wing_root_scoops(assembly, base)
