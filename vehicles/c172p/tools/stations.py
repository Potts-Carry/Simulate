"""172P structural landmarks in the generic USD frame (+Y forward, +Z up), metres."""

import numpy as np
from pxr import Gf, Sdf

# Inherited unswept wing at LEMAC, matching ../geometry/landmarks.json (172P POH D1220-13PH).
INCH = 0.0254
WING_Y = 0.44942
FIREWALL_Y = WING_Y + 25.90 * INCH
DISC_Y = FIREWALL_Y + 38.4 * INCH
NOSE_Y = FIREWALL_Y + 6.8 * INCH
MAIN_Y = FIREWALL_Y - 58.2 * INCH
THRUST_Z = 0.055

# 172P FDM BOGEY contacts and bare-wheel radii (5.00-5 nose, 6.00-6 main).
GROUND_Z = THRUST_Z - 51.1811 * INCH
TRACK_HALF = 50.25 * INCH
NOSE_RADIUS = 0.1803
MAIN_RADIUS = 0.2223
NOSE_AXLE = (0.0, NOSE_Y, GROUND_Z + NOSE_RADIUS)


def main_axle(side):
    return (side * TRACK_HALF, MAIN_Y, GROUND_Z + MAIN_RADIUS)


def apron(points):
    """Round the two angular corners shared by the cowl, cabin and windshield."""
    adjusted = np.array(points, dtype=float, copy=True)
    x, y, z = adjusted.T
    corner = (
        (np.abs(np.abs(x) - 0.474) < 0.005)
        & (np.abs(y - 0.928) < 0.002)
        & (np.abs(z - 0.29722) < 0.0001)
    )
    adjusted[corner, 0] *= 0.981
    adjusted[corner, 1] -= 0.014
    adjusted[corner, 2] -= 0.024
    return adjusted


def place(stage):
    """Translate the powerplant and gear mounts to exact POH D1220-13PH stations."""
    for path, xyz in (
        ("Powerplant/PropellerHub", (0.0, DISC_Y - 0.050, THRUST_Z)),
        ("Powerplant/PropellerDiscMount", (0.0, DISC_Y, THRUST_Z)),
        ("LandingGear/NoseWheel", NOSE_AXLE),
        ("LandingGear/WheelLeft", main_axle(-1)),
        ("LandingGear/WheelRight", main_axle(1)),
    ):
        mount = stage.OverridePrim("/C172/" + path)
        mount.CreateAttribute("xformOp:translate", Sdf.ValueTypeNames.Double3).Set(Gf.Vec3d(*xyz))
