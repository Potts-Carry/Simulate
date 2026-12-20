"""Bare 6.00-6 main & 5.00-5 nose gear, oleo, torque links, shimmy damper, and Cleveland brakes."""

import numpy as np
from stations import MAIN_RADIUS, NOSE_AXLE, NOSE_RADIUS, main_axle
from surfaces import X, Y, Z, rounded, unit


def tire(mesh, radius, width, bead):
    """Round tire shoulders, sidewall, and twin circumferential tread channels."""
    profile = [
        (-0.66, bead),
        (-0.82, bead + 0.006),
        (-0.954, 0.627 * radius),
        (-1.0, 0.745 * radius),
        (-0.963, 0.845 * radius),
        (-0.847, 0.919 * radius),
        (-0.700, 0.967 * radius),
        (-0.526, 0.989 * radius),
        (-0.318, 0.997 * radius),
        (-0.288, 0.997 * radius),
        (-0.263, 0.982 * radius),
        (-0.211, 0.982 * radius),
        (-0.187, 0.999 * radius),
    ]
    closed = profile + [(0.0, radius)] + [(-x, r) for x, r in reversed(profile)]
    mesh.revolve(np.zeros(3), X, [(x * width / 2.0, r) for x, r in closed], 48, True)


def wheel(assembly, name, role, side):
    nose = not side
    group = assembly.group("LandingGear/" + name, role)
    radius, width, bead = (NOSE_RADIUS, 0.127, 0.066) if nose else (MAIN_RADIUS, 0.160, 0.079)
    tire(group("Tread", "Tire"), radius, width, bead)
    half = 0.052 if nose else 0.065
    group("Forging", "Hubcap").revolve(
        np.zeros(3),
        X,
        [
            (-half, 0.014),
            (-half, 0.032),
            (-half + 0.004, 0.042),
            (-half + 0.003, bead - 0.006),
            (-half - 0.003, bead - 0.001),
            (-half - 0.003, bead + 0.004),
            (-half, bead + 0.006),
            (half, bead + 0.006),
            (half + 0.003, bead + 0.004),
            (half + 0.003, bead - 0.001),
            (half - 0.003, bead - 0.006),
            (half - 0.004, 0.042),
            (half, 0.032),
            (half, 0.014),
        ],
        36,
        True,
    )
    for facing in (-1, 1) if nose else (side,):
        axis = facing * X
        outer = bead - 0.007
        inner = 0.041 if nose else 0.046
        group("Oxide").revolve(
            np.zeros(3),
            axis,
            [
                (half - 0.004, outer),
                (half, outer),
                (half, inner + 0.001),
                (half - 0.003, inner),
                (half - 0.004, inner),
            ],
            36,
            True,
        )
        for a in np.arange(32) * (2 * np.pi / 32):
            radial = Y * np.cos(a) + Z * np.sin(a)
            pt = axis * (half + 0.0006) + radial * inner
            group("Forging").bar(pt, pt + radial * (outer - inner), 0.002, 5, tip=0.0027)
        group("Brushed").revolve(
            np.zeros(3),
            axis,
            [
                (half - 0.005, 0.016),
                (half - 0.005, inner + 0.001),
                (half + 0.001, inner + 0.001),
                (half + 0.004, inner - 0.003),
                (half + 0.004, 0.017),
            ],
            32,
            True,
        )


def nose_gear(assembly):
    """5.00-5 nose fork, chrome oleo piston, scissor torque links, and hydraulic shimmy damper."""
    fork = assembly.group("LandingGear/NoseWheel/Carrier", "nose_fork")
    fork("WhitePaint").box((0.0, -0.017, 0.207), (0.178, 0.072, 0.028), 0.012, 3, bevel=0.005)
    for side in (-1, 1):
        x = side * 0.081
        loops = []
        for z, y, w, d in (
            (-0.017, 0.0, 0.013, 0.028),
            (-0.009, 0.0, 0.015, 0.043),
            (0.038, -0.007, 0.015, 0.042),
            (0.169, -0.031, 0.018, 0.063),
            (0.193, -0.029, 0.023, 0.068),
            (0.213, -0.017, 0.024, 0.066),
        ):
            shape = rounded(w, d, 0.005, 2)
            loops.append((x, y, z) + np.outer(shape[:, 0], X) + np.outer(shape[:, 1], Y))
        fork("WhitePaint").loft(loops)
        fork("Brushed").bar((side * 0.083, 0.0, 0.0), (side * 0.094, 0.0, 0.0), 0.018, 16)
        fork("Oxide").bar((side * 0.094, 0.0, 0.0), (side * 0.098, 0.0, 0.0), 0.011, 6)
        # Machined steel Cessna tow-bar attachment lugs + flanged collar + hollow pin bore.
        lug = np.array([side * 0.085, 0.018, 0.026])
        fork("WhitePaint").bar(lug - side * 0.008 * X, lug + side * 0.008 * X, 0.013, 14)
        fork("Brushed").bar(lug + side * 0.006 * X, lug + side * 0.014 * X, 0.0125, 16)
        fork("Chrome").bar(lug + side * 0.013 * X, lug + side * 0.030 * X, 0.0078, 16)
        fork("InletDark").bar(lug + side * 0.028 * X, lug + side * 0.031 * X, 0.0048, 12)
        fork("Forging").bar(
            (side * 0.070, -0.022, 0.203), (side * 0.101, -0.022, 0.203), 0.008, 6
        )
    fork("Brushed").bar((-0.090, 0.0, 0.0), (0.090, 0.0, 0.0), 0.0135, 20)
    # Polished chrome telescoping oleo piston and lower steering collar.
    fork("Chrome").revolve(
        np.zeros(3), Z, [(0.213, 0.035), (0.233, 0.035), (0.236, 0.024), (0.371, 0.024)], 28
    )

    # Scissor torque links linking the fork steering collar to the upper strut barrel.
    lower_lug = np.array([0.0, -0.038, 0.226])
    apex = np.array([0.0, -0.102, 0.278])
    upper_lug = np.array([0.0, -0.040, 0.326])
    fork("WhitePaint").box((0.0, -0.024, 0.226), (0.044, 0.034, 0.020), 0.005, 2, bevel=0.002)
    for a, b in ((lower_lug, apex), (apex, upper_lug)):
        axis = unit(b - a)
        side_n = unit(np.cross(X, axis))
        mid = 0.5 * (a + b)
        length = float(np.linalg.norm(b - a))
        for sx in (-0.016, 0.016):
            fork("Forging").box(
                mid + sx * X, (0.009, length, 0.016), 0.004, 2, (X, axis, side_n), 0.002
            )
    for joint in (lower_lug, apex, upper_lug):
        fork("Brushed").bar(joint - 0.024 * X, joint + 0.024 * X, 0.0075, 14)
        fork("Fasteners").bar(joint - 0.027 * X, joint + 0.027 * X, 0.0045, 8)

    # Fixed upper white oleo barrel, oil wiper seal, upper torque lug, and hydraulic shimmy damper.
    fixed = assembly.group("Airframe/NoseStrut", "gear_struts")
    center = np.array(NOSE_AXLE)
    fixed("WhitePaint").revolve(
        center,
        Z,
        [
            (0.303, 0.0248),
            (0.303, 0.037),
            (0.316, 0.038),
            (0.320, 0.033),
            (0.463, 0.033),
            (0.463, 0.0248),
        ],
        28,
        True,
    )
    fixed("Oxide").revolve(
        center, Z, [(0.297, 0.0248), (0.297, 0.033), (0.303, 0.033), (0.303, 0.0248)], 28, True
    )
    fixed("WhitePaint").box(center + (0.0, -0.030, 0.326), (0.034, 0.028, 0.020), 0.005, 2)

    # Pleated black rubber nose-gear firewall boot + aluminum retaining flange ring sealing cowl belly.
    # Lower cowl belly at (0, NOSE_Y=1.280) curves around z = -0.715 -> z_rel = 0.350..0.362.
    fixed("HardRubber", "FirewallBoot").revolve(
        center,
        Z,
        [
            (0.326, 0.033),
            (0.333, 0.044),
            (0.341, 0.038),
            (0.350, 0.052),
            (0.358, 0.046),
            (0.368, 0.064),
            (0.382, 0.068),
        ],
        28,
    )
    fixed("Brushed", "FirewallBootFlange").revolve(
        center, Z, [(0.350, 0.050), (0.350, 0.070), (0.357, 0.070), (0.357, 0.050)], 28, True
    )
    for ang in np.linspace(0.0, 2.0 * np.pi, 6, endpoint=False):
        fp = center + np.array([0.061 * np.cos(ang), 0.061 * np.sin(ang), 0.351])
        fixed("Fasteners").bar(fp + 0.004 * Z, fp - 0.003 * Z, 0.0024, 8)

    # Horizontal hydraulic shimmy damper mounted on starboard side of the nose strut barrel.
    damper = center + np.array([0.044, -0.026, 0.342])
    fixed("WhitePaint").bar(damper - 0.055 * Y, damper + 0.058 * Y, 0.0165, 20)
    fixed("Oxide").bar(damper - 0.062 * Y, damper - 0.055 * Y, 0.014, 16)
    fixed("Oxide").bar(damper + 0.058 * Y, damper + 0.065 * Y, 0.014, 16)
    fixed("Chrome").bar(damper - 0.088 * Y, damper + 0.084 * Y, 0.0055, 12)
    fixed("Forging").box(
        center + np.array([0.022, -0.026, 0.342]), (0.048, 0.024, 0.018), 0.004, 2
    )
    fixed("Forging").bar(damper - 0.084 * Y, center + np.array([0.018, -0.095, 0.328]), 0.006, 10)


def spring_leg(assembly, side):
    """Tapered tubular steel main gear spring leg from fuselage sill socket to axle boss."""
    hand = "Left" if side < 0 else "Right"
    root = np.array([side * 0.486, -0.418, -0.654])
    end = np.array(main_axle(side)) - side * 0.132 * X
    path = "Airframe/MainGearLeg" + hand
    role = "spring_" + hand.lower()
    leg = assembly.group("Airframe", role)("WhitePaint", "MainGearLeg" + hand)
    assembly.origins[path] = end
    rings = []
    for t, width, height, radius in (
        (-0.054, 0.204, 0.112, 0.039),
        (0.001, 0.213, 0.105, 0.038),
        (0.054, 0.174, 0.080, 0.035),
        (0.121, 0.157, 0.062, 0.029),
        (0.212, 0.151, 0.060, 0.029),
        (0.452, 0.136, 0.057, 0.028),
        (0.780, 0.121, 0.056, 0.027),
        (0.904, 0.116, 0.066, 0.031),
        (0.978, 0.100, 0.085, 0.041),
        (1.000, 0.091, 0.084, 0.041),
    ):
        shape = rounded(width, height, radius, 4)
        rings.append(
            (end - root) * (t - 1.0) + np.outer(shape[:, 0], Y) + np.outer(shape[:, 1], side * Z)
        )
    leg.loft(rings)

    wheel_name = "Wheel" + hand
    carrier = assembly.group("LandingGear/" + wheel_name + "/Carrier", "brake_" + hand.lower())
    carrier("Forging").bar(-side * 0.146 * X, -side * 0.119 * X, 0.032, 18)
    carrier("Brushed").bar(-side * 0.152 * X, -side * 0.146 * X, 0.021, 8)
    carrier("Oxide").bar(-side * 0.155 * X, -side * 0.152 * X, 0.008, 8)


def brakes(assembly, side):
    """6.00-6 main wheel, rotating steel brake disc, and sculpted Cleveland hydraulic caliper."""
    name = "WheelLeft" if side < 0 else "WheelRight"
    role = "wheel_left" if side < 0 else "wheel_right"
    carrier = "brake_left" if side < 0 else "brake_right"
    wheel(assembly, name, role, side)
    root = "LandingGear/" + name
    fixed = assembly.group(root + "/Carrier", carrier)
    rotating = assembly.group(root, role)
    rotating("BrakeSteel", "BrakeDisc").revolve(
        np.zeros(3),
        -side * X,
        [(0.084, 0.039), (0.084, 0.096), (0.092, 0.096), (0.092, 0.039)],
        36,
        True,
    )
    fixed("Forging").bar(side * 0.070 * X, -side * 0.142 * X, 0.013, 20)
    fixed("Brushed").bar(side * 0.067 * X, side * 0.075 * X, 0.025, 24)
    fixed("Oxide").bar(side * 0.075 * X, side * 0.082 * X, 0.013, 6)
    # Cleveland brake lining pads, caliper body, twin hydraulic pistons, and bleeder valve.
    for x in (0.077, 0.100):
        fixed("Oxide").box((-side * x, -0.074, 0.0), (0.012, 0.036, 0.058), 0.005, 2)
    fixed("Forging").box((-side * 0.089, -0.104, 0.0), (0.044, 0.018, 0.078), 0.008, 3, bevel=0.003)
    fixed("Forging").bar(-side * 0.106 * X, (-side * 0.106, -0.086, 0.0), 0.014, 14)
    for z in (-0.019, 0.019):
        pt = np.array([-side * 0.105, -0.077, z])
        fixed("Brushed").bar(pt, pt - side * 0.011 * X, 0.006, 8)
    # Hydraulic brake line elbow and bleed nipple on the inboard caliper body.
    fixed("Brass").bar((-side * 0.110, -0.104, 0.026), (-side * 0.118, -0.104, 0.032), 0.004, 8)
    fixed("Chrome").bar((-side * 0.110, -0.104, -0.028), (-side * 0.119, -0.104, -0.034), 0.0035, 8)


def build(assembly):
    wheel(assembly, "NoseWheel", "nose_wheel", 0)
    nose_gear(assembly)
    for side in (-1, 1):
        spring_leg(assembly, side)
        brakes(assembly, side)
