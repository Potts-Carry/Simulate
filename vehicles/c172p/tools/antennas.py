"""1980s Cessna 172P / Reims F172P sculpted VHF roof whips, dorsal ELT, VOR dipole, and belly aerials."""

import numpy as np
from exterior import Skin
from stations import FIREWALL_Y, INCH
from surfaces import X, Y, Z, circle, rounded, unit

# POH D1220-13PH / Cessna 172P nominal equipment stations in model metres.
COMM_Y = FIREWALL_Y - 61.2 * INCH
NAV_Y = FIREWALL_Y - 253.4 * INCH
ELT_Y = -1.92
XPDR_Y = 0.55
MARKER_Y = -1.60


def communication(parts, hardware, roof, side, name):
    """Swept-back roof VHF COM whip with skin-fitted flared base, rubber gasket, and 4 screws."""
    x = side * 0.440
    base = roof.point((x, COMM_Y), 1)
    u, v = circle(16)

    def sleeve(width, chord, aft, height):
        return np.array(
            [roof.point((x + width * a, COMM_Y + chord * b - aft), 1, height) for a, b in zip(u, v)]
        )

    hardware("DoorSeal").loft([sleeve(0.028, 0.050, 0.0, h) for h in (-0.003, 0.0024)])
    fairing = parts("AntennaWhite", name + "Base")
    fairing.loft(
        [
            sleeve(0.027, 0.049, 0.0, 0.001),
            sleeve(0.027, 0.049, 0.0, 0.005),
            sleeve(0.022, 0.042, 0.001, 0.007),
            sleeve(0.016, 0.026, 0.006, 0.013),
            sleeve(0.012, 0.020, 0.014, 0.024),
            sleeve(0.009, 0.014, 0.037, 0.045),
            sleeve(0.007, 0.012, 0.059, 0.062),
        ]
    )
    screw = [(0.0, 0.004), (0.002, 0.004), (0.003, 0.0035), (0.004, 0.0025)]
    for across in (-0.015, 0.015):
        for along in (-0.028, 0.028):
            foot = roof.point((x + across, COMM_Y + along), 1, 0.005)
            hardware("Fasteners").revolve(foot, Z, screw, 8)
    start = base - 0.052 * Y + 0.051 * Z
    tip = base + side * 0.055 * X - 0.435 * Y + 0.360 * Z
    axis = unit(tip - start)
    rod = parts("AntennaWhite", name)
    rod.bar(start, tip, 0.0056, 12, 0.0036)
    hardware("DoorSeal").bar(start + 0.009 * axis, start + 0.012 * axis, 0.0062, 10)
    rod.revolve(tip, axis, [(-0.006, 0.0042), (-0.001, 0.0042), (0.001, 0.0020)], 10)


def dorsal_elt(parts, hardware, fuselage):
    """Dorsal 121.5 MHz ELT stainless whip on a contoured teardrop base aft of the cabin."""
    root = fuselage.point((0.0, ELT_Y), 1)
    u, v = circle(16)

    def sleeve(width, chord, aft, height):
        return np.array(
            [fuselage.point((width * a, ELT_Y + chord * b - aft), 1, height) for a, b in zip(u, v)]
        )

    hardware("DoorSeal").loft([sleeve(0.020, 0.044, 0.0, h) for h in (-0.006, 0.0030)])
    boot = parts("AntennaWhite", "EltWhipBase")
    boot.loft(
        [
            sleeve(0.018, 0.041, 0.0, 0.001),
            sleeve(0.017, 0.037, 0.001, 0.006),
            sleeve(0.012, 0.025, 0.006, 0.014),
            sleeve(0.007, 0.014, 0.014, 0.026),
            sleeve(0.005, 0.009, 0.022, 0.038),
        ]
    )
    start = root - 0.018 * Y + 0.032 * Z
    tip = root - 0.215 * Y + 0.390 * Z
    axis = unit(tip - start)
    hardware("Chrome").bar(start - 0.003 * axis, start + 0.014 * axis, 0.0052, 10)
    whip = parts("Chrome", "EltWhip")
    whip.bar(start + 0.010 * axis, tip, 0.0028, 10, 0.0016)
    whip.revolve(tip, axis, [(-0.004, 0.0032), (0.0, 0.0032), (0.002, 0.0015)], 10)


def navigation(parts, hardware, fin, side, label):
    """VOR fin dipole boots and swept horizontal rods seated flush on each side of the fin."""
    z = 1.315
    root = fin.point((NAV_Y, z), side)
    normal = side * X
    axis = unit(0.85 * normal - 0.527 * Y)

    def plate(width, height, depth):
        return np.array(
            [
                fin.point((NAV_Y + u, z + side * v), side, depth)
                for u, v in rounded(width, height, 0.009, 2)
            ]
        )

    hardware("DoorSeal").loft([plate(0.084, 0.035, d) for d in (-0.002, 0.002)])
    mount = parts("AntennaWhite", "VorMount" + label)
    mount.loft([plate(0.081, 0.033, 0.001), plate(0.081, 0.033, 0.007), plate(0.076, 0.029, 0.010)])
    origin = root + 0.008 * normal
    mount.revolve(origin, axis, [(0.0, 0.013), (0.012, 0.013), (0.029, 0.008)], 14)
    hardware("Fasteners").bar(origin + 0.026 * axis, origin + 0.042 * axis, 0.0075, 10)
    rod = parts("AntennaWhite", "VorElement" + label)
    rod.bar(origin + 0.037 * axis, origin + 0.560 * axis, 0.0043, 10, 0.0032)
    rod.bar(origin + 0.556 * axis, origin + 0.562 * axis, 0.0039, 10, 0.0030)


def belly_antennas(parts, hardware, belly):
    """Sculpted forward belly transponder blade and aft marker-beacon streamlined canoe."""
    # Transponder L-band blade antenna with oval flange, gasket, and airfoil blade.
    xpdr_root = belly.point((0.0, XPDR_Y), -1)
    u, v = circle(16)
    gasket = [
        np.array([belly.point((0.016 * a, XPDR_Y + 0.038 * b), -1, d) for a, b in zip(u, v)])
        for d in (-0.0025, 0.0022)
    ]
    hardware("DoorSeal").loft(gasket[::-1])
    flange = [
        np.array([belly.point((0.014 * a, XPDR_Y + 0.035 * b), -1, d) for a, b in zip(u, v)])
        for d in (0.0015, 0.0055)
    ]
    blade = parts("AntennaBeige", "TransponderAntenna")
    blade.loft(flange[::-1])
    # Tapered airfoil-section blade sweeping slightly aft.
    c, s = circle(18)
    airfoil = np.column_stack((0.0045 * s * (1.0 + 0.35 * c), 0.028 * c))
    loops = []
    for dz, aft, sx, sy in (
        (0.003, 0.0, 1.0, 1.0),
        (0.022, -0.004, 0.90, 0.92),
        (0.054, -0.012, 0.72, 0.78),
        (0.076, -0.018, 0.55, 0.62),
        (0.081, -0.020, 0.28, 0.35),
    ):
        loops.append(
            xpdr_root
            - dz * Z
            + aft * Y
            + np.outer(airfoil[:, 0] * sx, X)
            + np.outer(airfoil[:, 1] * sy, Y)
        )
    blade.loft(loops)
    for dy in (-0.024, 0.024):
        foot = belly.point((0.0, XPDR_Y + dy), -1, 0.0055)
        hardware("Fasteners").bar(foot + 0.003 * Z, foot - 0.002 * Z, 0.003, 8)

    # Marker-beacon streamlined belly canoe fairing with rubber gasket.
    mb_gasket = [
        np.array([belly.point((0.042 * a, MARKER_Y + 0.148 * b), -1, d) for a, b in zip(u, v)])
        for d in (-0.0060, 0.0030)
    ]
    hardware("DoorSeal").loft(mb_gasket[::-1])
    canoe = parts("AntennaBeige", "MarkerBeaconAntenna")
    canoe_loops = []
    for w, l, d in (
        (0.040, 0.144, 0.001),
        (0.039, 0.140, 0.006),
        (0.034, 0.128, 0.014),
        (0.024, 0.106, 0.021),
        (0.012, 0.076, 0.026),
        (0.004, 0.040, 0.028),
    ):
        canoe_loops.append(
            np.array([belly.point((w * a, MARKER_Y + l * b), -1, d) for a, b in zip(u, v)])
        )
    canoe.loft(canoe_loops[::-1])


def build(assembly, base):
    parts = assembly.group("Airframe", "cabin_exterior")
    hardware = assembly.group("Airframe/AntennaHardware", "cabin_exterior")
    roof = Skin(base, ["CabinTrim", "HighWingTrim"], 2)
    fin = Skin(base, ["CabinWhite", "CabinTrim"], 0)
    fuselage = Skin(base, ["CabinWhite", "CabinStripe", "CabinTrim", "GearStruts"], 2)
    for side, name, label in ((1, "Com1Whip", "Right"), (-1, "Com2Whip", "Left")):
        communication(parts, hardware, roof, side, name)
        navigation(parts, hardware, fin, side, label)
    dorsal_elt(parts, hardware, fuselage)
    belly_antennas(parts, hardware, fuselage)
