"""The 172S wing-root COMM pair and fixed-fin NAV dipole. See design/canopy.md."""

import numpy as np
from exterior import Skin
from stations import FIREWALL_Y, INCH
from surfaces import X, Y, Z, circle, rounded, unit

# POH Fig. 6-9 equipment arms serve as the nominal installation stations.
# Span, rake and fairing shapes are fitted to photographs, in model metres.
COMM_Y = FIREWALL_Y - 61.2 * INCH
NAV_Y = FIREWALL_Y - 253.4 * INCH


def communication(parts, hardware, roof, side, name):
    """Follow the local roof camber under the foot. Both whips sweep aft."""
    x = side * 0.515
    base = roof.point((x, COMM_Y), 1)
    u, v = circle(12)

    def sleeve(width, chord, aft, height):
        return np.array(
            [roof.point((x + width * a, COMM_Y + chord * b - aft), 1, height) for a, b in zip(u, v)]
        )

    # The flange intersects the wing-root skin. The swept boot blends from
    # this broad footprint down to an oval at the start of the straight whip.
    hardware("DoorSeal").loft([sleeve(0.028, 0.050, 0, h) for h in (-0.003, 0.0024)])
    fairing = parts("AntennaWhite", name + "Base")
    fairing.loft(
        [
            sleeve(0.027, 0.049, 0, 0.001),
            sleeve(0.027, 0.049, 0, 0.005),
            sleeve(0.022, 0.042, 0.001, 0.007),
            sleeve(0.016, 0.026, 0.006, 0.013),
            sleeve(0.012, 0.020, 0.014, 0.024),
            sleeve(0.009, 0.014, 0.037, 0.045),
            sleeve(0.007, 0.012, 0.059, 0.062),
        ]
    )
    # Four screw / washer sets on each CI-128A flange (IPC 23-10-00).
    screw = [(0, 0.004), (0.002, 0.004), (0.003, 0.0035), (0.004, 0.0025)]
    for across in (-0.015, 0.015):
        for along in (-0.028, 0.028):
            foot = roof.point((x + across, COMM_Y + along), 1, 0.005)
            hardware("Fasteners").revolve(foot, Z, screw, 8)
    start = base - 0.052 * Y + 0.051 * Z
    # Fit the visible lengths above the wing as well as the two tip pixels.
    tip = base - 0.460 * Y + 0.340 * Z
    axis = unit(tip - start)
    rod = parts("AntennaWhite", name)
    rod.bar(start, tip, 0.0058, 10, 0.0039)
    hardware("DoorSeal").bar(start + 0.009 * axis, start + 0.012 * axis, 0.0062)
    rod.revolve(tip, axis, [(-0.006, 0.0044), (-0.001, 0.0044), (0.001, 0.002)], 10)


def navigation(parts, hardware, fin, side, label):
    """Seat each insulator on the measured fin side, offset from the YZ plane."""
    z = 1.315
    root = fin.point((NAV_Y, z), side)
    normal = side * X
    # Keep both elements in the horizontal plane, extending outboard and aft.
    # The rudder lies behind the fixed fin and sweeps between the two rods.
    axis = unit(0.85 * normal - 0.527 * Y)

    def plate(width, height, depth):
        return np.array(
            [
                fin.point((NAV_Y + u, z + side * v), side, depth)
                for u, v in rounded(width, height, 0.009, 2)
            ]
        )

    # The single dipole sits within the fin. Only its two side boots and
    # the elements emerge through the skin (IPC 34-50-00, items 75–77).
    hardware("DoorSeal").loft([plate(0.084, 0.035, d) for d in (-0.002, 0.002)])
    mount = parts("AntennaWhite", "VorMount" + label)
    mount.loft([plate(0.081, 0.033, 0.001), plate(0.081, 0.033, 0.007), plate(0.076, 0.029, 0.010)])
    origin = root + 0.008 * normal
    mount.revolve(origin, axis, [(0, 0.013), (0.012, 0.013), (0.029, 0.008)], 12)
    hardware("Fasteners").bar(origin + 0.026 * axis, origin + 0.042 * axis, 0.0075, 8)
    rod = parts("AntennaWhite", "VorElement" + label)
    rod.bar(origin + 0.037 * axis, origin + 0.560 * axis, 0.0043, 8, 0.0032)
    rod.bar(origin + 0.556 * axis, origin + 0.562 * axis, 0.0039, 8, 0.003)


def build(assembly, base):
    parts = assembly.group("Airframe", "cabin_exterior")
    hardware = assembly.group("Airframe/AntennaHardware", "cabin_exterior")
    roof = Skin(base, ["CabinTrim", "HighWingTrim"], 2)
    fin = Skin(base, ["CabinWhite", "CabinTrim"], 0)
    for side, name, label in ((1, "Com1Whip", "Right"), (-1, "Com2Whip", "Left")):
        communication(parts, hardware, roof, side, name)
        navigation(parts, hardware, fin, side, label)
