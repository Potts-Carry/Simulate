"""Bare wheels, carriers and brake hardware. Local wheel frames are the POH axle centres."""

import numpy as np
from stations import MAIN_RADIUS, NOSE_AXLE, NOSE_RADIUS, main_axle
from surfaces import X, Y, Z, catmull_rom, rounded


def tire(mesh, radius, width, bead):
    """Round shoulders, sidewall and the two shallow circumferential channels."""
    profile = [
        (-0.66, bead),
        (-0.82, bead + 0.006),
        (-0.954, 0.627 * radius),
        (-1, 0.745 * radius),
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
    closed = profile + [(0, radius)] + [(-x, r) for x, r in reversed(profile)]
    mesh.revolve(np.zeros(3), X, [(x * width / 2, r) for x, r in closed], 48, True)


def wheel(assembly, name, role, side):
    nose = not side
    group = assembly.group("LandingGear/" + name, role)
    radius, width, bead = (NOSE_RADIUS, 0.127, 0.066) if nose else (MAIN_RADIUS, 0.160, 0.079)
    tire(group("Tread", "Tire"), radius, width, bead)
    # Slightly smoother satin-matte rubber cheek bands on both tire sidewalls (within outer radius).
    for facing in (-1, 1):
        sw_profile = [
            (facing * 0.72 * width / 2, bead + 0.004),
            (facing * 0.86 * width / 2, bead + 0.010),
            (facing * 0.968 * width / 2, 0.635 * radius),
            (facing * 1.006 * width / 2, 0.745 * radius),
            (facing * 0.968 * width / 2, 0.840 * radius),
            (facing * 0.895 * width / 2, 0.895 * radius),
            (facing * 0.845 * width / 2, 0.895 * radius),
            (facing * 0.935 * width / 2, 0.745 * radius),
        ]
        if facing > 0:
            sw_profile = list(reversed(sw_profile))
        group("Sidewall", "TireSidewall").revolve(np.zeros(3), X, sw_profile, 48, True)
    half = 0.052 if nose else 0.065
    # An annular hub with its axle bore and dished, turned lip.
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
        # Recessed annulus with radial webs between the hub ventilation slots.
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
            a = axis * (half + 0.0006) + radial * inner
            group("Forging").bar(a, a + radial * (outer - inner), 0.002, 5, tip=0.0027)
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
        # 6 Cleveland split-rim hex tie-bolts with stainless washers around the wheel hub.
        bolt_r = 0.047 if nose else 0.058
        for bang in np.arange(6) * (2.0 * np.pi / 6.0) + np.pi / 6.0:
            bp = axis * (half + 0.0005) + bolt_r * (Y * np.cos(bang) + Z * np.sin(bang))
            group("Chrome").bar(bp - 0.001 * axis, bp + 0.0020 * axis, 0.0052, 10)
            group("Fasteners").bar(bp + 0.0016 * axis, bp + 0.0046 * axis, 0.0038, 6)
        # Brass tire inflation valve stem with black rubber cap.
        vp = axis * (half + 0.001) + (bead - 0.014) * Z
        group("Brass").bar(vp - 0.004 * axis, vp + 0.009 * axis, 0.0032, 10)
        group("HardRubber").bar(vp + 0.008 * axis, vp + 0.0125 * axis, 0.0036, 10)


def fork(assembly):
    # The top of the extended tyre is 180.3 mm above the axle. Both arms are
    # outside its 127 mm width. The carrier follows steering, never wheel spin.
    fork = assembly.group("LandingGear/NoseWheel/Carrier", "nose_fork")
    fork("WhitePaint").box((0, -0.017, 0.207), (0.178, 0.072, 0.028), 0.012, 3, bevel=0.005)
    for side in (-1, 1):
        x = side * 0.081
        loops = []
        for z, y, w, d in (
            (-0.017, 0.0, 0.013, 0.028),
            (-0.009, 0, 0.015, 0.043),
            (0.038, -0.007, 0.015, 0.042),
            (0.169, -0.031, 0.018, 0.063),
            (0.193, -0.029, 0.023, 0.068),
            (0.213, -0.017, 0.024, 0.066),
        ):
            shape = rounded(w, d, 0.005, 2)
            loops.append((x, y, z) + np.outer(shape[:, 0], X) + np.outer(shape[:, 1], Y))
        fork("WhitePaint").loft(loops)
        fork("Brushed").bar((side * 0.083, 0, 0), (side * 0.094, 0, 0), 0.018, 16)
        fork("Oxide").bar((side * 0.094, 0, 0), (side * 0.098, 0, 0), 0.011, 6)
        fork("Forging").bar((side * 0.07, -0.022, 0.203), (side * 0.101, -0.022, 0.203), 0.008, 6)
        # Machined Cessna nose-fork tow-bar attach lugs (grooved steel pins on forward fork ears).
        fork("Forging").revolve(
            (side * 0.084, 0.022, 0.028),
            side * X,
            [
                (0.000, 0.013),
                (0.008, 0.011),
                (0.010, 0.0082),
                (0.023, 0.0082),
                (0.026, 0.0105),
                (0.032, 0.0105),
                (0.035, 0.0075),
                (0.036, 0.0020),
            ],
            16,
        )
        fork("Chrome").bar(
            (side * 0.094, 0.022, 0.028), (side * 0.107, 0.022, 0.028), 0.0084, 14
        )
    fork("Brushed").bar((-0.090, 0, 0), (0.090, 0, 0), 0.0135, 20)
    fork("Chrome").revolve(
        np.zeros(3), Z, [(0.213, 0.035), (0.233, 0.035), (0.236, 0.024), (0.371, 0.024)], 28
    )
    # Nose oleo scissor torque links (both halves travel with fork so apex bolt stays mated).
    fork("WhitePaint").box((0.0, -0.044, 0.224), (0.034, 0.028, 0.018), 0.005, 2)
    fork("WhitePaint").revolve(
        np.zeros(3), Z, [(0.286, 0.025), (0.286, 0.037), (0.304, 0.037), (0.304, 0.025)], 24, True
    )
    fork("WhitePaint").box((0.0, -0.044, 0.295), (0.034, 0.028, 0.018), 0.005, 2)
    for sx in (-0.013, 0.013):
        fork("WhitePaint").bar((sx, -0.048, 0.224), (sx * 0.72, -0.102, 0.260), 0.0070, 10)
        fork("WhitePaint").bar((sx, -0.048, 0.295), (sx * 0.72, -0.102, 0.260), 0.0070, 10)
    fork("Chrome").bar((-0.019, -0.102, 0.260), (0.019, -0.102, 0.260), 0.0060, 12)
    fork("Oxide").bar((-0.023, -0.102, 0.260), (-0.019, -0.102, 0.260), 0.0082, 6)
    fork("Oxide").bar((0.019, -0.102, 0.260), (0.023, -0.102, 0.260), 0.0082, 6)
    fixed = assembly.group("Airframe/NoseStrut", "gear_struts")
    # A hollow housing telescopes over the polished piston, with shimmy dampener clear of cowl.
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
        center, Z, [(0.297, 0.0248), (0.297, 0.033), (0.303, 0.033), (0.303, 0.0248)], 24, True
    )
    fixed("AnodizedBlack").bar(
        center + (-0.062, -0.036, 0.316), center + (0.042, -0.036, 0.316), 0.011, 18
    )
    fixed("Chrome").bar(
        center + (0.042, -0.036, 0.316), center + (0.074, -0.036, 0.316), 0.0048, 12
    )
    # Pleated black molded rubber nose-gear firewall seal boot + stainless worm-drive band clamp.
    fixed("HardRubber").revolve(
        center,
        Z,
        [
            (0.326, 0.034),
            (0.330, 0.039),
            (0.340, 0.038),
            (0.348, 0.047),
            (0.356, 0.043),
            (0.366, 0.055),
            (0.374, 0.051),
            (0.386, 0.066),
            (0.394, 0.068),
            (0.396, 0.034),
        ],
        28,
        True,
    )
    fixed("Chrome").revolve(
        center, Z, [(0.331, 0.0385), (0.331, 0.0412), (0.338, 0.0412), (0.338, 0.0385)], 24, True
    )
    fixed("Fasteners").box(center + (0.040, 0.012, 0.3345), (0.009, 0.014, 0.009), 0.0015, 2)


def spring_leg(assembly, side):
    """Fair the main spring between its sill socket and the travelling brake carrier."""
    hand = "Left" if side < 0 else "Right"
    root = np.array([side * 0.486, -0.418, -0.654])
    end = np.array(main_axle(side)) - side * 0.132 * X
    path = "Airframe/MainGearLeg" + hand
    role = "spring_" + hand.lower()
    leg = assembly.group("Airframe", role)("WhitePaint", "MainGearLeg" + hand)
    assembly.origins[path] = end
    # Local X is zero at the axle, and the full signed span at the sill.
    # Loft in parallel YZ sections so wheel travel can flex the leg there.
    rings = []
    for t, width, height, radius in (
        (-0.054, 0.204, 0.112, 0.039),
        (0.001, 0.213, 0.105, 0.038),
        (0.054, 0.174, 0.080, 0.035),
        (0.121, 0.157, 0.062, 0.029),
        (0.212, 0.151, 0.06, 0.029),
        (0.452, 0.136, 0.057, 0.028),
        (0.78, 0.121, 0.056, 0.027),
        (0.904, 0.116, 0.066, 0.031),
        (0.978, 0.100, 0.085, 0.041),
        (1.0, 0.091, 0.084, 0.041),
    ):
        shape = rounded(width, height, radius, 4)
        rings.append(
            (end - root) * (t - 1) + np.outer(shape[:, 0], Y) + np.outer(shape[:, 1], side * Z)
        )
    leg.loft(rings)
    # Flexible hydraulic brake line running cleanly along the aft trailing edge of each spring leg.
    # Start at t = -0.054 (matching leg span) so joints.rs::spring_leg flexes them in exact lockstep.
    leg_group = assembly.group("Airframe/" + "MainGearLeg" + hand + "Hardware", role)
    assembly.origins["Airframe/MainGearLeg" + hand + "Hardware/HardRubber"] = end
    assembly.origins["Airframe/MainGearLeg" + hand + "Hardware/Chrome"] = end
    hose_pts = catmull_rom(
        [
            (end - root) * (t - 1) + np.array([0.0, -0.068 + 0.014 * max(t, 0.0), 0.006])
            for t in (-0.054, 0.22, 0.55, 0.85, 0.99)
        ],
        samples_per_seg=4,
    )
    leg_group("HardRubber").sweep(hose_pts, 0.0048, X, 10)
    for idx in (0, 5, 10, 14):
        cp = hose_pts[idx]
        leg_group("Chrome").box(cp + 0.004 * Y, (0.012, 0.016, 0.012), 0.002, 2)
    # A short axle boss and the inboard nut on the moving bracket.
    wheel = "Wheel" + hand
    carrier = assembly.group("LandingGear/" + wheel + "/Carrier", "brake_" + hand.lower())
    carrier("Forging").bar(-side * 0.146 * X, -side * 0.119 * X, 0.032, 18)
    carrier("Brushed").bar(-side * 0.152 * X, -side * 0.146 * X, 0.021, 8)
    carrier("Oxide").bar(-side * 0.155 * X, -side * 0.152 * X, 0.008, 8)


def brakes(assembly, side):
    name = "WheelLeft" if side < 0 else "WheelRight"
    role = "wheel_left" if side < 0 else "wheel_right"
    carrier = "brake_left" if side < 0 else "brake_right"
    wheel(assembly, name, role, side)
    root = "LandingGear/" + name
    fixed = assembly.group(root + "/Carrier", carrier)
    # Rotor spins with the rim. The bracket, axle and caps follow only suspension travel.
    rotating = assembly.group(root, role)
    rotating("BrakeSteel", "BrakeDisc").revolve(
        np.zeros(3),
        -side * X,
        [(0.084, 0.039), (0.084, 0.096), (0.092, 0.096), (0.092, 0.039)],
        32,
        True,
    )
    # Concentric swept brake-pad wear track + heat-tinted inner hat + 6 rotor mounting bolts.
    rotating("Forging", "BrakeWearTrack").revolve(
        np.zeros(3),
        -side * X,
        [(0.0836, 0.058), (0.0836, 0.092), (0.0924, 0.092), (0.0924, 0.058)],
        36,
        True,
    )
    rotating("Oxide", "BrakeHat").revolve(
        np.zeros(3),
        -side * X,
        [(0.0834, 0.039), (0.0834, 0.054), (0.0926, 0.054), (0.0926, 0.039)],
        28,
        True,
    )
    for bang in np.arange(6) * (2.0 * np.pi / 6.0):
        rp = -side * 0.088 * X + 0.047 * (Y * np.cos(bang) + Z * np.sin(bang))
        rotating("Fasteners", "BrakeBolts").bar(rp - side * 0.006 * X, rp + side * 0.006 * X, 0.0034, 6)
    fixed("Forging").bar(side * 0.07 * X, -side * 0.142 * X, 0.013, 20)
    fixed("Brushed").bar(side * 0.067 * X, side * 0.075 * X, 0.025, 24)
    fixed("Oxide").bar(side * 0.075 * X, side * 0.082 * X, 0.013, 6)
    for x in (0.077, 0.100):
        fixed("Oxide").box((-side * x, -0.074, 0), (0.012, 0.036, 0.058), 0.005)
    fixed("Forging").box((-side * 0.089, -0.104, 0), (0.044, 0.018, 0.078), 0.008)
    fixed("Forging").bar(-side * 0.106 * X, (-side * 0.106, -0.086, 0), 0.014)
    for z in (-0.019, 0.019):
        pt = np.array([-side * 0.105, -0.077, z])
        fixed("Brushed").bar(pt, pt - side * 0.01 * X, 0.006, 6)
    # Hydraulic caliper banjo fitting, braided flex whip and brass bleeder screw.
    banjo = np.array([-side * 0.095, -0.106, 0.032])
    fixed("Brass").bar(banjo, banjo + 0.014 * Z, 0.0065, 10)
    fixed("Chrome").bar(banjo - 0.004 * Y, banjo - 0.018 * Y + 0.008 * Z, 0.0038, 8)
    fixed("HardRubber").sweep(
        [
            banjo + 0.010 * Z,
            banjo + np.array([-side * 0.020, 0.022, 0.036]),
            np.array([-side * 0.132, -0.056, 0.008]),
        ],
        0.0046,
        X,
        10,
    )


def build(assembly):
    wheel(assembly, "NoseWheel", "nose_wheel", 0)
    fork(assembly)
    for side in (-1, 1):
        spring_leg(assembly, side)
        brakes(assembly, side)
