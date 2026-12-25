"""Crew stations and gun mounts of the G4M1, at the level seen through the glass.

Evidence: G4M_cabin_view.JPG (looking forward past two pilots and a third man) and the 1945
photograph AWM P00001.370 of a later aircraft, used only for what a G4M1 shares with it: a panel
with an arched top and a wide central bay, a lever pedestal between the seats, a roof beam and
hoops. Betty_tail_gunner.JPG shows the drum-fed cannon. Sizes and seat positions are estimated.
"""
import numpy as np

import shape as g
from surface import Part

X, Y, Z = np.eye(3)
at = lambda x, s, z: np.array([x, g.S0 - s, z], float)
FLOOR = -0.12
# Holes of the panel as (x, z). Arrangement ESTIMATED: dials either side of a middle bay.
_SIDE = ((0.225, 0.755), (0.315, 0.715), (0.405, 0.69), (0.225, 0.655), (0.315, 0.62), (0.405, 0.595), (0.495, 0.60), (0.225, 0.555), (0.315, 0.525), (0.405, 0.50), (0.495, 0.505))
LARGE = [(h * x, z) for h in (-1, 1) for x, z in _SIDE]
SMALL = [(-0.07, 0.645), (0.02, 0.645), (0.11, 0.645), (0.02, 0.795), (-0.08, 0.50), (0.06, 0.50)]
# The dials the simulator drives: slot to instrument of instruments/ijn-1941-bomber and hole.
# Which hole held which gauge is ASSUMED; every other hole is blank because nothing identifies it.
LIVE = {slot: (key, *hole) for slot, key, hole in (
    ("airspeed", "airspeed", LARGE[2]), ("altimeter", "altimeter", LARGE[1]), ("rate_of_climb", "rate_of_climb", LARGE[6]),
    ("gyro_horizon", "gyro_horizon", LARGE[5]), ("turn_and_bank", "turn_and_bank", LARGE[4]), ("compass", "magnetic_compass", LARGE[9]),
    ("boost_left", "manifold_pressure_0", LARGE[0]), ("boost_right", "manifold_pressure_1", LARGE[11]),
    ("tachometer_left", "tachometer_0", LARGE[3]), ("tachometer_right", "tachometer_1", LARGE[14]), ("clock", "clock", SMALL[3]))}


def hoop(part, centre, u, v, r, thick, a0=0.0, a1=2 * np.pi, n=33):
    """A round bar along an arc in the plane of u and v."""
    t = np.linspace(a0, a1, n)
    w = np.cross(u, v)
    b = np.linspace(0, 2 * np.pi, 11)
    rows = [[centre + (r + thick * np.cos(q)) * (np.cos(a) * u + np.sin(a) * v) + thick * np.sin(q) * w for q in b] for a in t]
    part.grid(rows, outward=[centre + r * (np.cos(a) * u + np.sin(a) * v) for a in t])


def plate(part, outline, normal, thick):
    """A flat plate from its outline; convex outlines only."""
    p, n = np.asarray(outline, float), np.asarray(normal, float)
    part.face(p + n * thick / 2, n), part.face(p - n * thick / 2, -n)
    ring = np.vstack([p, p[:1]])
    for a, b in zip(ring, ring[1:]):
        m = np.cross(b - a, n)
        m = m * np.sign(m @ ((a + b) / 2 - p.mean(0)))
        part.face([a + n * thick / 2, b + n * thick / 2, b - n * thick / 2, a - n * thick / 2], m / np.linalg.norm(m))


def seat(part, x, s, floor, back=0.72, turn=1):
    """A bucket seat with a round-topped back on a tube frame; turn -1 faces aft."""
    pan = floor + 0.36
    f = Y * turn
    c = at(x, s, pan)
    part.box(c, (0.44, 0.44, 0.035)), part.box(c + Z * 0.05, (0.38, 0.38, 0.07))
    for h in (1, -1):
        part.box(c + X * h * 0.215 + Z * 0.07, (0.018, 0.42, 0.14))
        for q in (0.17, -0.17):
            part.tube(c + X * h * 0.17 + f * q, at(x + h * 0.17, s, floor) + f * q * 1.2, 0.014, 10)
    t = np.linspace(0, np.pi, 15)
    lean = -f * 0.13
    top = back - 0.22
    line = [np.array([0.22, 0.0]), *[np.array([0.22 * np.cos(a), top + 0.22 * np.sin(a)]) for a in t], np.array([-0.22, 0.0])]
    outline = [c - f * 0.21 + X * p[0] + (Z + lean) * p[1] for p in line]
    n = np.cross(X, Z + lean)
    n *= np.sign(n @ f) / np.linalg.norm(n)
    plate(part, outline, n, 0.022)
    plate(part, [q + n * 0.035 for q in (np.array(outline) - np.mean(outline, 0)) * 0.82 + np.mean(outline, 0)], n, 0.045)


def shell(part, s, d, cut=None):
    """A bulkhead across the fuselage, with an arched doorway if `cut` = (half width, sill, head)."""
    a = np.linspace(0, 360, 73)
    rim = g.body(np.full(73, s), a, -0.05)
    if cut is None:
        part.face(rim, d * Y), part.face(rim + 0.01 * Y, -d * Y)
        return
    w, lo, hi = cut
    mid = (lo + hi) / 2
    c = np.array([0, rim[0, 1], mid])
    v = rim - c
    k = 1 / np.maximum(np.maximum(np.abs(v[:, 0]) / w, np.abs(v[:, 2]) / ((hi - lo) / 2)), 1e-9)
    door = c + v * k[:, None]
    for h in (1, -1):
        part.grid([rim + 0.006 * h * Y, door + 0.006 * h * Y], outward=c - h * Y)


def structure():
    """Bulkheads and floors."""
    walls, floor = Part("Cabin/Bulkheads", "cabin_interior", "Interior"), Part("Cabin/Floor", "cabin_interior", "Interior")
    shell(walls, 2.45, -1, (0.30, FLOOR - 0.30, 0.55))
    shell(walls, 6.35, 1, (0.33, FLOOR, 1.10))
    shell(walls, 17.6, 1, (0.26, -0.42, 0.52))
    for s0, s1, z in ((2.45, 6.35, FLOOR), (0.75, 2.45, -0.42), (6.35, 11.9, -0.55), (17.6, 18.9, -0.42)):
        ss = np.linspace(s0, s1, 7)
        w = np.array([float(g.side_x(np.array(s), np.array(z))) - 0.05 for s in ss])
        for d, n in ((0.0, 1), (-0.03, -1)):
            floor.grid([[at(-q, s, z + d) for s, q in zip(ss, w)], [at(q, s, z + d) for s, q in zip(ss, w)]], outward=at(0, (s0 + s1) / 2, z - n * 5))
    return [walls, floor]


def dials(ps):
    """Bezels, blank faces for the holes nothing identifies, and a face to print on for each live dial."""
    rims, blank, out = Part("Cabin/DialRims", "cabin_interior", "Metal"), Part("Cabin/BlankDials", "cabin_interior", "DialFace"), []
    names = {(x, z): f"{slot}/{key}" for slot, (key, x, z) in LIVE.items()}
    for hole, r in [(q, 0.0344) for q in LARGE] + [(q, 0.030) for q in SMALL]:
        base = at(hole[0], ps + 0.012, hole[1])
        rims.turned(base, -Y, [(0, r), (0, r + 0.0056), (0.009, r + 0.0046), (0.009, r - 0.001), (0.003, r - 0.001)], 32)
        centre, a = base - Y * 0.004, np.linspace(0, 2 * np.pi, 49)
        rim = centre + r * (np.cos(a)[:, None] * X + np.sin(a)[:, None] * Z)
        if hole not in names:
            blank.face(rim, -Y)
            continue
        face = Part(f"Cabin/Instruments/{names[hole]}", "display_surface", "DialFace", origin=centre)
        face.face(rim, -Y)
        face.uv = lambda p, r=r: np.stack([0.5 + p[:, 0] / (2 * r), 0.5 - p[:, 2] / (2 * r)], -1)
        out.append(face)
    return [rims, blank, *out]


def cockpit():
    """Seats, panel, pedestal, control columns and pedals of the two pilots, and the stations behind."""
    seats = Part("Cabin/Seats", "cabin_interior", "Seat")
    for x, s, floor in ((-0.40, 3.95, FLOOR), (0.40, 3.95, FLOOR), (0.45, 4.95, FLOOR), (0.0, 1.75, -0.42)):
        seat(seats, x, s, floor)
    seat(seats, -0.42, 5.55, FLOOR, turn=-1)
    panel, face = Part("Cabin/InstrumentPanel", "cabin_interior", "PanelBlack"), Part("Cabin/PanelBay", "cabin_interior", "Dark")
    ps, zs, half = 3.16, 0.33, 0.62
    arch = [(half, zs), (half, 0.60), (0.52, 0.72), (0.34, 0.80), (0.14, 0.835), (-0.14, 0.835), (-0.34, 0.80), (-0.52, 0.72), (-half, 0.60), (-half, zs)]
    plate(panel, [at(x, ps, z) for x, z in arch], -Y, 0.02)
    hood = np.array([[at(x * 1.02, ps - 0.10 + q, z + 0.012) for x, z in arch[1:-1]] for q in (0.0, 0.17)])
    panel.grid(hood, outward=at(0, ps, 0.2))
    face.box(at(0.02, ps + 0.011, 0.655), (0.27, 0.004, 0.19))
    instruments = dials(ps)
    pedestal, levers = Part("Cabin/Pedestal", "cabin_interior", "PanelBlack"), Part("Cabin/Levers", "cabin_interior", "Metal")
    pedestal.box(at(0, ps + 0.22, 0.14), (0.26, 0.40, 0.52)), pedestal.box(at(0, ps + 0.17, 0.425), (0.24, 0.26, 0.05))
    for i, x in enumerate((-0.09, -0.055, -0.02, 0.02, 0.055, 0.09)):
        a, b = at(x, ps + 0.17, 0.44), at(x, ps + 0.12 + 0.02 * (i % 3), 0.58)
        levers.tube(a, b, 0.006, 8), levers.turned(b - Z * 0.012, Z, [(0, 0), (0, 0.010), (0.012, 0.016), (0.026, 0.010), (0.028, 0)], 12)
    beam = Part("Cabin/RoofBeam", "cabin_interior", "Interior")
    beam.box(at(0, 4.75, float(g.TOP(4.75)) - 0.055), (0.13, 1.95, 0.05)), beam.box(at(0, 4.05, float(g.TOP(4.05)) - 0.115), (0.26, 0.30, 0.09))
    out = [*structure(), seats, panel, face, *instruments, pedestal, levers, beam]
    pedals = Part("Cabin/Pedals", "cabin_interior", "Metal")
    for x, side in ((-0.40, "Left"), (0.40, "Right")):
        foot = at(x, 3.52, FLOOR)
        yoke = Part(f"Cabin/{side}Yoke", "cockpit_control", "PanelBlack", origin=foot, joints=[("pitch", (0, 0, 0), (1.0, 0, 0), 0.20, 0.0)])
        head = at(x, 3.50, 0.50)
        yoke.tube(foot, head, 0.026, 16), yoke.tube(head + Y * 0.02, head - Y * 0.055, 0.032, 16)
        c = head - Y * 0.05
        v = Z * 0.97 + Y * 0.24
        hoop(yoke, c, X, v / np.linalg.norm(v), 0.165, 0.012, np.radians(-215), np.radians(35), 41)
        yoke.tube(c, c + 0.165 * X, 0.011, 10), yoke.tube(c, c - 0.165 * X, 0.011, 10), yoke.tube(c, c - 0.160 * v / np.linalg.norm(v), 0.011, 10)
        yoke.turned(c + Y * 0.012, -Y, [(0, 0), (0, 0.036), (0.022, 0.032), (0.026, 0)], 20)
        out.append(yoke)
        for h in (1, -1):
            p = at(x + h * 0.11, 3.23, FLOOR + 0.17)
            pedals.box(p, (0.10, 0.02, 0.17)), pedals.tube(p, at(x + h * 0.11, 3.23, FLOOR), 0.012, 8)
    table = Part("Cabin/Tables", "cabin_interior", "Interior")
    table.box(at(0.60, 4.48, 0.46), (0.36, 0.52, 0.02)), table.box(at(-0.62, 5.98, 0.40), (0.34, 0.40, 0.02))
    for z in (0.10, 0.52):
        table.box(at(-0.60, 6.12, z + 0.05), (0.30, 0.30, 0.26))
    return out + [pedals, table]


def machine_gun(part, breech, muzzle, up, drum=True):
    """A drum-fed 7.7 mm flexible gun: receiver, barrel, drum, grips and ring sight."""
    d = (muzzle - breech) / np.linalg.norm(muzzle - breech)
    side = np.cross(d, up)
    side /= np.linalg.norm(side)
    up = np.cross(side, d)
    size = np.linalg.norm(muzzle - breech)
    part.box(breech + d * 0.17, (0.055, 0.36, 0.085), [side, d, up])
    part.turned(breech + d * 0.34, d, [(0, 0), (0, 0.022), (size * 0.40, 0.020), (size * 0.40, 0.012), (size - 0.35, 0.011), (size - 0.35, 0.016), (size - 0.31, 0.016), (size - 0.31, 0)], 16)
    if drum:
        part.turned(breech + d * 0.20 + up * 0.043, up, [(0, 0), (0, 0.105), (0.075, 0.105), (0.08, 0.09), (0.08, 0)], 28)
    for h in (1, -1):
        part.tube(breech + side * h * 0.030 - up * 0.01, breech + side * h * 0.030 - d * 0.10 - up * 0.02, 0.012, 10)
    post = breech + d * (size * 0.55) + up * 0.022
    part.tube(post, post + up * 0.045, 0.004, 6)
    hoop(part, post + up * 0.075, side, up, 0.030, 0.003, n=21)


def guns():
    """Nose, dorsal, waist and tail weapons with their mounts."""
    out = Part("Fittings/Guns", None, "Gunmetal")
    s = g.NOSE + 0.10
    nose = at(0, s, float(g.MIDDLE(s)))
    out.turned(nose - Y * 0.10, Y, [(0, 0), (0, 0.085), (0.03, 0.110), (0.07, 0.118), (0.11, 0.100), (0.14, 0.060), (0.15, 0.024), (0.15, 0)], 28)
    machine_gun(out, nose - Y * 0.62, nose + Y * 0.42, Z)
    c = at(0, 7.72, float(g.TOP(7.72)) + 0.02)
    hoop(out, c, X, Y, 0.33, 0.016, n=49)
    head = c + Z * 0.20 - Y * 0.20
    out.tube(c - Y * 0.33, head, 0.016, 12), machine_gun(out, head + Y * 0.42 - Z * 0.05, head - Y * 0.62 + Z * 0.10, Z)
    for h in (1, -1):
        w = at(h * 0.80, 10.95 + g.W_SHIFT, g.W_MID)
        out.tube(w - X * h * 0.02 - Z * 0.32, w - X * h * 0.02 - Z * 0.03, 0.018, 12)
        machine_gun(out, w + Y * 0.30 - X * h * 0.22, w - Y * 0.42 + X * h * 0.26, Z)
    s = g.TAIL - 0.12
    tail = at(0, s, float(g.MIDDLE(s)))
    out.turned(tail + Y * 0.05, -Y, [(0, 0), (0, 0.10), (0.05, 0.115), (0.10, 0.10), (0.15, 0.045), (0.16, 0.03), (0.16, 0)], 28)
    out.turned(tail + Y * 0.95, -Y, [(0, 0), (0, 0.045), (0.05, 0.060), (0.42, 0.060), (0.42, 0.045), (0.62, 0.040), (0.62, 0.026), (1.22, 0.021), (1.22, 0.013), (1.18, 0.013), (1.18, 0)], 24)
    out.turned(tail + Y * 0.72 - X * 0.05 + Z * 0.06, X, [(0, 0), (0, 0.135), (0.10, 0.135), (0.10, 0)], 32)
    out.tube(tail + Y * 0.60 - Z * 0.05, tail + Y * 0.60 - Z * 0.55, 0.028, 16)
    for h in (1, -1):
        out.tube(tail + Y * 0.60 - Z * 0.12, tail + Y * 0.45 + X * h * 0.38 - Z * 0.10, 0.018, 12)
        out.tube(tail + Y * 0.95 + X * h * 0.035, tail + Y * 1.05 + X * h * 0.035 - Z * 0.02, 0.014, 10)
    hoop(out, tail + Y * 0.45 + Z * 0.12, X, Z, 0.032, 0.003, n=21), out.tube(tail + Y * 0.45 + Z * 0.05, tail + Y * 0.45 + Z * 0.09, 0.004, 6)
    return out
