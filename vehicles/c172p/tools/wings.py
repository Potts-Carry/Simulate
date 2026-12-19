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
    """Inspection covers, upper-wing fuel filler caps, and outboard tie-down eyes."""
    for span, y in ((0.87, -0.37), (1.96, -0.43), (2.93, -0.32), (3.62, -0.42), (4.51, -0.38)):
        inspection(skin, group, np.array((side * span, y)))
    p = skin.point((side * 1.510, -0.098), 1)
    group("DoorSeal").bar(p - 0.010 * Z, p + 0.009 * Z, 0.065, 28)
    group("Fasteners").revolve(p, Z, [(0.009, 0.060), (0.014, 0.061), (0.019, 0.058)], 28)
    group("Brushed").box(p + 0.024 * Z, (0.091, 0.028, 0.017), 0.006, 3, bevel=0.004)
    p = skin.point((side * 2.500, 0.137), -1)
    group("Fasteners").bar(p + 0.003 * Z, p - 0.011 * Z, 0.025, 16)
    a, b = circle(16)
    eye = p - 0.034 * Z + 0.027 * (np.outer(a, X) + np.outer(b, Z))
    group("Brushed").sweep(eye, 0.0055, Y, 8, True)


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
        pressings(assembly, base, side, hand, True)
        pressings(assembly, base, side, hand, False)
