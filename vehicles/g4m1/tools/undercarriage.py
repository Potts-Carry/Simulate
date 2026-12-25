"""Main gear with its bays and doors, and the tail wheel, of the G4M1.

Seen in photographs: a leg on each side of the wheel sloping forward to the hub, a beam across
their tops, a door on each side hanging from the edge of the bay. The parts that the doors hide
(pivot beam, drag struts, retraction link) are an estimated arrangement.
"""
import numpy as np

import shape as g
from surface import Part, sheet

X, Y, Z = np.eye(3)
G = {k[5:]: v for k, v in g.DIM.items() if k.startswith("gear_")}
HALF, S_FRONT, S_REAR = G["bay_half_width"], G["bay_front"], G["bay_rear"]
S_END = S_REAR + 0.17  # the bay runs on above the skin to clear the pivots
STATIONS = np.linspace(S_FRONT, S_REAR, 13)


def angle(s, x):
    """Nacelle angle at the underside for an offset from the nacelle's centre plane."""
    return 180 - float(np.degrees(np.arcsin(np.clip(x / g.N_WID(s), -1, 1))))


def bay_openings():
    """The two halves of each bay as strips of convex cells, for cutting the nacelle skin."""
    cells = []
    for a, b in zip(STATIONS, STATIONS[1:]):
        cells.append([(a, angle(a, HALF)), (b, angle(b, HALF)), (b, angle(b, -HALF)), (a, angle(a, -HALF))])
    return cells


def door(name, hand, f, edge):
    """One door: the piece of nacelle skin it closes, with thickness, ribs and hinges, turned open."""
    p = Part(f"Gear/{name}Door{'Outer' if edge > 0 else 'Inner'}", None, "Lower")
    gap = 0.005
    across = np.sign(edge) * np.linspace(HALF - gap, gap, 9)
    skin = np.array([[f(np.array(s), np.array(angle(s, x))) for x in across] for s in np.linspace(S_FRONT + gap, S_REAR - gap, 15)])
    centre = np.array([[hand * g.NX, r[0][1], g.NZ] for r in skin])
    inward = centre[:, None, :] - skin
    inward /= np.linalg.norm(inward, axis=2, keepdims=True)
    inner = skin + inward * 0.018
    p.grid(skin, outward=centre)
    p.grid(inner, outward=2 * inner.mean(1) - centre)
    for a, b in ((skin[0], inner[0]), (skin[-1], inner[-1]), (skin[:, 0], inner[:, 0]), (skin[:, -1], inner[:, -1])):
        p.grid([a, b], outward=skin.mean((0, 1)))
    for i in (2, 5, 9, 12):  # stiffeners across the inner face
        ends = inner[i]
        p.grid([ends + Y * 0.012, ends + inward[i] * 0.028 + Y * 0.004, ends + inward[i] * 0.028 - Y * 0.004, ends - Y * 0.012], outward=ends.mean(0) - inward[i].mean(0))
    a, b = skin[0, 0], skin[-1, 0]
    axis = (a - b) / np.linalg.norm(a - b)
    pivot = (a + b) / 2
    for i in (1, 7, 13):  # hinge knuckles along the edge
        p.tube(inner[i, 0] - axis * 0.05, inner[i, 0] + axis * 0.05, 0.013, 10)
    turn = -np.sign(edge) * hand * np.radians(G["door_open_deg"])
    g.rotate(p, pivot, axis, turn)
    leg, hold = ("gear_position_right", "door_1") if hand > 0 else ("gear_position_left", "door_0")
    # The door follows its leg, which alone suits a parked or a flying view. In transit the wheel
    # would pass through it, so the flight model adds how far it is still held open past that.
    p.origin, p.joints = pivot, [(leg, (0, 0, 0), tuple(axis), turn, 1.0), (hold, (0, 0, 0), tuple(axis), turn, 0.0)]
    return p


def bay(name, hand, f):
    """Walls, frames and roof of the wheel bay."""
    p = Part(f"Gear/{name}Bay", None, "Primer")
    x, top = hand * g.NX, g.NZ + 0.36
    at = lambda dx, s, z: np.array([x + dx, g.S0 - s, z])
    p.face([at(-HALF, S_FRONT, top), at(HALF, S_FRONT, top), at(HALF, S_END, top), at(-HALF, S_END, top)], -Z)
    low = lambda s, dx: float(f(np.array(s), np.array(angle(s, dx * hand)))[2]) + 0.012
    for sx in (1, -1):
        rows = [[at(sx * HALF, s, top), at(sx * HALF, s, low(s, sx * HALF))] for s in (*STATIONS, S_END)]
        p.grid(rows, outward=at(sx * 5, 5.7, -0.4))
        for s in STATIONS[1:-1:2]:  # frames
            z = low(s, sx * HALF)
            p.box(at(sx * (HALF - 0.02), s, (top + z) / 2), (0.04, 0.025, top - z))
        p.box(at(sx * (HALF - 0.015), (S_FRONT + S_REAR) / 2, -0.35), (0.03, S_REAR - S_FRONT, 0.035))
    for s, d in ((S_FRONT, -1), (S_END, 1)):
        xs = np.linspace(-HALF, HALF, 9)
        p.grid([[at(q, s, top) for q in xs], [at(q, s, low(s, q)) for q in xs]], outward=at(0, s + 5 * d, -0.4))
    return p


def wheel(name, hub, joint, top):
    """Tyre and wheel with a stepped disc and brake drum."""
    r, w = G["wheel_radius"], G["wheel_width"]
    tyre = Part(f"Gear/{name}Tyre", None, "Rubber", origin=top, joints=joint)
    rim = r - 0.80 * w
    t = np.linspace(-0.12 * np.pi, 1.12 * np.pi, 27)
    mid = (r + rim) / 2
    profile = [(0.5 * w * np.sign(np.cos(a)) * abs(np.cos(a)) ** 0.8, mid + (r - mid) * np.sin(a) if np.sin(a) > 0 else mid + (mid - rim) * np.sin(a) * 2.6) for a in t]
    turn = np.linspace(0, 2 * np.pi, 61)
    rows = np.array([[hub + X * l + q * np.array([0, np.cos(a), np.sin(a)]) for a in turn] for l, q in profile])
    core = np.array([hub + mid * np.array([0, np.cos(a), np.sin(a)]) for a in turn])
    tyre.grid(rows.transpose(1, 0, 2), outward=core)
    disc = Part(f"Gear/{name}Wheel", None, "Metal", origin=top, joints=joint)
    h = w * 0.40
    side = [(0.0, rim * 0.30), (h * 0.18, rim * 0.34), (h * 0.24, rim * 0.80), (h * 0.02, rim * 0.90), (-h * 0.04, rim * 1.0), (0.0, rim * 1.06), (h * 0.12, rim * 1.06), (h * 0.12, rim * 0.98)]
    for k in (1, -1):
        disc.turned(hub + X * k * h, -X * k, [(0, 0), *side, (h, rim * 0.98)], 48)
        for i in range(8):  # bolts round the hub
            a = 2 * np.pi * i / 8
            q = hub + rim * 0.55 * np.array([0, np.cos(a), np.sin(a)])
            disc.tube(q + X * k * h * 0.70, q + X * k * h * 0.82, 0.012, 8)
    return tyre, disc


def main_gear():
    """Both main legs with their struts, wheels, bays and doors."""
    out = []
    w = G["wheel_width"]
    for hand, name in ((1, "Right"), (-1, "Left")):
        f = g.nacelle_skin(hand)
        x = hand * G["track_half"]
        hub, top = np.array([x, g.S0 - G["hub_station"], G["hub_z"]]), np.array([x, g.S0 - G["pivot_station"], G["pivot_z"]])
        joint = [("gear_position_" + name.lower(), (0, 0, 0), (1.0, 0, 0), -np.radians(G["swing_deg"]), 1.0)]
        leg = Part(f"Gear/{name}Leg", None, "Metal", origin=top, joints=joint)
        oleo = Part(f"Gear/{name}Oleo", None, "Chrome", origin=top, joints=joint)
        size = np.linalg.norm(hub - top)
        d = (hub - top) / size
        aft = np.cross(X, d) * np.sign(np.cross(X, d) @ -Y)
        off = w * 0.5 + 0.062
        knee = size - G["wheel_radius"] - 0.10
        for k in (1, -1):
            a = top + X * k * off
            leg.turned(a, d, [(0, 0.0), (0, 0.060), (0.05, 0.066), (knee, 0.066), (knee, 0.074), (knee + 0.10, 0.074), (knee + 0.10, 0.060), (size * 0.72, 0.060), (size * 0.72, 0.0)], 24)
            oleo.tube(a + d * size * 0.70, a + d * (size - 0.10), 0.040, 20)
            leg.turned(a + d * (size - 0.20), d, [(0, 0.0), (0, 0.047), (0.10, 0.052), (0.15, 0.060), (0.24, 0.060), (0.26, 0.045), (0.26, 0)], 20)
            leg.tube(hub + X * k * (off - 0.055), hub + X * k * (off + 0.062), 0.050, 20)
            leg.tube(hub + X * k * (off + 0.062), hub + X * k * (off + 0.078), 0.030, 16)
            # Drag strut from the knee back to the rear wall of the bay, and the brake pipe.
            leg.tube(a + d * (knee + 0.05) + aft * 0.05, top + X * k * off * 0.92 + d * 0.10 + aft * 0.17, 0.026, 14)
            leg.tube(a + d * 0.10 + aft * 0.072, a + d * (size - 0.18) + aft * 0.058, 0.007, 8)
        leg.tube(top - X * (off + 0.10), top + X * (off + 0.10), 0.058, 24)
        leg.tube(top + d * (knee + 0.05) - X * off, top + d * (knee + 0.05) + X * off, 0.048, 20)
        leg.tube(hub - X * (off + 0.05), hub + X * (off + 0.05), 0.034, 20)
        for h in (1, -1):  # diagonal bracing between the legs above the wheel
            leg.tube(top + X * h * off + d * 0.03, top + d * (knee + 0.03) - X * h * off, 0.020, 12)
        link = Part(f"Gear/{name}RetractionLink", None, "Metal", origin=top, joints=joint)
        mid = top + d * knee * 0.62
        link.tube(mid - X * off, mid + X * off, 0.030, 14)
        link.tube(mid, mid - aft * 0.24 - d * 0.20, 0.036, 16), link.tube(mid - aft * 0.24 - d * 0.20, mid - aft * 0.40 - d * 0.33, 0.022, 14)
        out += [*wheel(name, hub, joint, top), leg, oleo, link, bay(name, hand, f), door(name, hand, f, HALF), door(name, hand, f, -HALF)]
    return out


def tail_wheel():
    """Castoring tail wheel in its fork."""
    px = g.OUT["fittings"]["px"]["tail_wheel"]
    s, z, r = g.side(px["side_centre"][0]) + g.DIM["tail_wheel_shift"], g.height(px["side_centre"][1]) + g.DIM["tail_wheel_rise"], px["radius"] * g.KS
    hub = np.array([0, g.S0 - s, z])
    tyre, fork = Part("Gear/TailTyre", None, "Rubber"), Part("Gear/TailFork", None, "Metal")
    t = np.linspace(-0.15 * np.pi, 1.15 * np.pi, 19)
    turn = np.linspace(0, 2 * np.pi, 41)
    rows = np.array([[hub + X * 0.078 * np.cos(a) + (r * 0.78 + r * 0.22 * np.sin(a)) * np.array([0, np.cos(b), np.sin(b)]) for a in t] for b in turn])
    tyre.grid(rows, outward=np.array([hub + r * 0.78 * np.array([0, np.cos(b), np.sin(b)]) for b in turn]))
    for k in (1, -1):
        fork.turned(hub + X * k * 0.055, -X * k, [(0, 0), (0, r * 0.25), (0.018, r * 0.30), (0.020, r * 0.60), (0.0, r * 0.72), (0.05, r * 0.72)], 28)
        fork.tube(hub + X * k * 0.100, hub + X * k * 0.085 + Y * 0.10 + Z * (r + 0.03), 0.022, 14)
    head = hub + Y * 0.10 + Z * (r + 0.04)
    fork.tube(head - X * 0.10, head + X * 0.10, 0.030, 16)
    top = np.array([0, g.S0 - g.side(px["leg_top"][0]) - g.DIM["tail_wheel_shift"], g.height(px["leg_top"][1]) + 0.10])
    fork.tube(head, top, 0.050, 20)
    return [tyre, fork]
