"""Cowlings, cowl flaps, Kasei engines, exhausts and propellers of the G4M1."""
import numpy as np

import shape as g
from surface import Part, smooth

Y = np.array([0, 1.0, 0])
R, NX, NZ, DIM = g.R_N, g.NX, g.NZ, g.DIM
FLAP_END = g.N_FLAP0 - 0.02            # trailing edge of the flaps, at the open slot
FLAP_START = FLAP_END - DIM["cowl_flap_chord"]
ROWS = (g.N_FRONT + 0.40, g.N_FRONT + 0.72)  # stations of the front and rear cylinder rows


def ring(c, hand, station, radius, degrees):
    """Points around the nacelle axis at a station; degrees from the top, positive outboard."""
    a = np.radians(np.asarray(degrees, float))
    return c - Y * station + np.stack([hand * radius * np.sin(a), 0 * a, radius * np.cos(a)], -1)


def cowling(name, hand, c):
    """Cowl ring with a round lip, and the flaps at its rear edge all the way round."""
    cowl = Part(f"Nacelle/{name}Cowl", "nose_cowling", "Cowl")
    r_in = g.OUT["nacelle"]["px"]["opening_diameter"] * g.KF / 2
    lip = R - r_in
    t = np.linspace(0, np.pi / 2, 13)
    outer = [(g.N_FRONT + 0.34 * (1 - np.sin(x)), min(R, r_in + lip * (0.16 + 0.84 * np.cos(x) ** 0.9))) for x in t[::-1]]
    inner = [(FLAP_START, R - 0.03), (g.N_FRONT + 0.75, R - 0.035), (g.N_FRONT + 0.42, R - 0.05), (g.N_FRONT + 0.22, r_in + 0.03), (g.N_FRONT + 0.10, r_in + 0.005), (g.N_FRONT + 0.03, r_in + 0.025)]
    profile = np.array(inner + outer + [(FLAP_START, R)])
    d = np.gradient(profile, axis=0)
    normal = np.stack([-d[:, 1], d[:, 0]], -1)  # (aft, radial), pointing out of the wall
    normal /= np.linalg.norm(normal, axis=1, keepdims=True)
    if normal[-2, 1] < 0:
        normal = -normal
    a = np.linspace(0, 360, 73)
    rows = [ring(c, hand, s, r, a) for s, r in profile]
    radial = ring(np.zeros(3), hand, 0, 1.0, a)
    n = [-Y * p + radial * q for p, q in normal]
    k = len(a)
    i = np.arange(len(rows) * k).reshape(-1, k)
    q = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
    cowl.add(np.concatenate(rows), np.concatenate(n), np.concatenate([q[:, :3], q[:, [0, 2, 3]]]))
    flaps = Part(f"Nacelle/{name}CowlFlaps", None, "Cowl")
    count = int(DIM["cowl_flap_count"])
    rise = DIM["cowl_flap_open"]
    for i in range(count):
        a = np.linspace(360 * i / count + 0.7, 360 * (i + 1) / count - 0.7, 7)
        for drop in (0.0, 0.006):  # outer and inner faces
            rows = [ring(c, hand, s, r - drop, a) for s, r in ((FLAP_START + 0.006, R), (FLAP_START + 0.10, R + rise * 0.22), (FLAP_END, R + rise))]
            flaps.grid(rows, outward=c - Y * g.N_FLAP0 if not drop else ring(c, hand, FLAP_START, R * 2.5, a.mean()))
        flaps.tube(ring(c, hand, FLAP_START + 0.14, R - 0.10, a[3:4])[0], ring(c, hand, FLAP_END - 0.05, R + rise * 0.7, a[3:4])[0], 0.009, 8)
    throat = Part(f"Nacelle/{name}Firewall", None, "Dark")
    throat.turned(c, -Y, [(ROWS[1] + 0.16, R - 0.17), (g.N_FLAP0 + 0.05, R - 0.13), (g.N_FLAP0 + 0.09, R - 0.004)], 48)
    throat.turned(c, -Y, [(ROWS[1] + 0.16, 0), (ROWS[1] + 0.16, R - 0.17)], 48)
    return [cowl, flaps, throat]


def exhaust(name, hand, c):
    """One outlet a side, on the upper outboard nacelle just behind the slot."""
    pipe, bore = Part(f"Nacelle/{name}Exhaust", None, "Exhaust"), Part(f"Nacelle/{name}ExhaustBore", None, "Dark")
    for deg in DIM["exhaust_angles_deg"]:
        out = ring(np.zeros(3), hand, 0, 1.0, np.array([deg]))[0]
        start = c - Y * (g.N_FLAP0 - 0.05) + out * (R - 0.05)
        path = np.array([start, start - Y * 0.16 + out * 0.035, start - Y * 0.32 + out * 0.060, start - Y * 0.50 + out * 0.068])
        side = np.cross(out, Y)
        th = np.linspace(0, 2 * np.pi, 25)
        rows = [p + 0.095 * np.cos(th)[:, None] * side + 0.068 * np.sin(th)[:, None] * out for p in path]
        pipe.grid(rows, outward=path)
        inner = [p + 0.088 * np.cos(th)[:, None] * side + 0.061 * np.sin(th)[:, None] * out for p in (path[-1], path[-1] + Y * 0.12)]
        bore.grid(inner, outward=[path[-1] + 5 * out, path[-1] + 5 * out])
        bore.face(inner[1], -Y)
        lip = Part("lip", None, "x")
        lip.grid([rows[-1], inner[0]])
        pipe.points += lip.points
        pipe.normals += [np.tile(-Y, (len(lip.points[0]), 1))]
        pipe.triangles.append(lip.triangles[0] + sum(len(p) for p in pipe.points[:-1]))
    return [pipe, bore]


def engine(name, hand, c):
    """Fourteen-cylinder two-row radial: nose case, crankcase, finned cylinders, rocker boxes,
    push rods and baffles. The count and layout are the Kasei's; the detail sizes are estimated."""
    case = Part(f"Nacelle/{name}Crankcase", None, "EngineCase")
    barrels = Part(f"Nacelle/{name}Cylinders", None, "Engine")
    baffles = Part(f"Nacelle/{name}Baffles", None, "Dark")
    front, rear = ROWS
    nose = front - 0.17
    bell = [(nose - 0.24, 0.0), (nose - 0.24, 0.095), (nose - 0.20, 0.115), (nose - 0.14, 0.15), (nose - 0.07, 0.205), (nose, 0.235), (nose + 0.03, 0.25),
            (nose + 0.03, 0.275), (nose + 0.055, 0.275), (nose + 0.055, 0.29), (rear + 0.16, 0.29)]
    case.turned(c, -Y, bell, 42)
    for k in range(14):  # flange bolts
        case.tube(c - Y * (nose + 0.03) + ring(np.zeros(3), hand, 0, 0.262, [k * 360 / 14])[0], c - Y * (nose + 0.012) + ring(np.zeros(3), hand, 0, 0.262, [k * 360 / 14])[0], 0.008, 6)
    top = DIM["engine_radius"]
    for row, s in enumerate(ROWS):
        for k in range(7):
            deg = 360 * (k + 0.5 * row) / 7
            d = ring(np.zeros(3), hand, 0, 1.0, np.array([deg]))[0]
            across = np.cross(d, Y)
            at = c - Y * s
            profile = [(0.28, 0.0), (0.28, 0.098), (0.30, 0.098), (0.30, 0.084)]
            for i in range(13):  # barrel fins
                r = 0.31 + 0.0145 * i
                profile += [(r, 0.084), (r, 0.104), (r + 0.004, 0.104), (r + 0.004, 0.084)]
            for i in range(9):   # head fins
                r = 0.505 + 0.0145 * i
                w = 0.112 - 0.0035 * i
                profile += [(r, 0.092), (r, w), (r + 0.004, w), (r + 0.004, 0.092)]
            profile += [(top - 0.030, 0.080), (top - 0.024, 0.0)]
            barrels.turned(at, d, profile, 20)
            for h in (1, -1):    # rocker boxes and push rod tubes ahead of each cylinder
                box = at + d * (top - 0.030) + across * h * 0.055 + Y * 0.035
                case.box(box, (0.12, 0.055, 0.050), [Y, across, d])
                case.tube(c - Y * (nose + 0.045 if row == 0 else s - 0.17) + d * 0.27 + across * h * 0.035, box + Y * 0.045 - d * 0.02, 0.010, 8)
            step = np.radians(360 / 14)
            for h in (1, -1):    # sheet baffles closing the gap beside each cylinder
                e = d * np.cos(step) + h * across * np.sin(step)
                y = Y * 0.03
                loop = [at - y + d * 0.33 + across * h * 0.106, at - y + d * (top - 0.05) + across * h * 0.092, at - y + e * (top - 0.02) * 1.0, at - y + e * 0.31]
                for q in (1, -1):
                    baffles.face(np.array(loop) + Y * q * 0.002, Y * q)
    return [case, barrels, baffles]


TIP = 0.90  # the half-round tip starts here, as a share of the radius


def tip_close(r):
    """Share of the blade's width left at a radius by its half-round tip."""
    return np.sqrt(1 - np.clip((np.asarray(r, float) - TIP) / (1 - TIP), 0, 1) ** 2)


# Width over diameter before the tip closes it. The two points at the root are the estimated shank.
_R, _C = np.array([[0.10, 0.0317], [0.17, 0.0400], *DIM["blade_outline"]]).T
_WIDTH = smooth([*_R, 1.0], [*_C / tip_close(_R), _C[-1] / tip_close(_R[-1])])
_THICK = smooth([0.10, 0.17, 0.25, 0.36, 0.60, 1.0], [0.98, 0.80, 0.42, 0.22, 0.115, 0.075])


def blade_rows(r_tip):
    """Sections of one blade in its own frame: across the disc, along the shaft, along the radius.

    The width follows the outline measured on photographs and closes in a half-round tip. Every
    section is a closed smooth loop, so the normals have no crease.
    """
    th = np.linspace(0, 2 * np.pi, 49)
    u = (1 - np.cos(th)) / 2
    half = np.sin(th) * (1.0 - 0.32 * (u - 0.35)) * (0.30 * np.exp(-6 * u) + 0.95)
    half = np.where(half > 0, 1.22 * half, 0.78 * half) / 2
    tip = np.linspace(0, np.pi / 2, 26)
    rr = np.r_[np.linspace(0.10, TIP, 52), TIP + (1 - TIP) * np.sin(tip[1:])]
    rows = []
    for r, k in zip(rr, tip_close(rr)):
        full = 2 * r_tip * float(_WIDTH(r))
        w = full * max(k, 0.03)
        thick = float(_THICK(r)) * full * max(k, 0.08) ** 0.6
        pitch = np.arctan2(DIM["blade_pitch_075_m"], 2 * np.pi * r * r_tip)
        along, over = (0.42 - u) * w, half * thick
        rows.append(np.stack([along * np.cos(pitch) - over * np.sin(pitch), along * np.sin(pitch) + over * np.cos(pitch), np.full(49, r * r_tip)], -1))
    return np.array(rows)


def propeller(name, hand, c):
    """Three-blade propeller without a spinner, in a frame on the shaft, and the disc its blur is drawn on.

    Above 330 rpm the runtime hides the blades and draws the blur, whose texture coordinates span
    the unit disc about the hub with a blade along +u at rest. It picks the number of blades by
    the prim's path: two, or three for a path with `3Blade`. Hence the disc's name; the shape of the
    blur is the P-38's Curtiss blade, not this one.
    """
    at = c - Y * DIM["propeller_station"]
    blades = Part(f"Prop{name}/Blades", "propeller_blades", "PropBlade", origin=at)
    hub = Part(f"Prop{name}/Hub", "propeller_spinner", "PropHub", origin=at)
    hub.turned(at - Y * 0.20, Y, [(0, 0.0), (0, 0.085), (0.10, 0.095), (0.12, 0.125), (0.28, 0.125), (0.31, 0.092), (0.33, 0.086), (0.46, 0.082), (0.485, 0.072), (0.505, 0.045), (0.512, 0)], 36)
    rows = blade_rows(DIM["propeller_diameter"] / 2)
    for k in range(3):
        a = np.radians(DIM["propeller_phase_deg"] + 120 * k)
        out, tan = np.array([np.sin(a), 0, np.cos(a)]), np.array([np.cos(a), 0, -np.sin(a)])
        hub.turned(at, out, [(0.05, 0.088), (0.16, 0.088), (0.165, 0.098), (0.20, 0.098), (0.205, 0.080), (0.235, 0.074), (0.24, 0.0)], 24)
        r = rows[..., :1] * tan + rows[..., 1:2] * Y + rows[..., 2:] * out + at
        blades.grid(r, outward=r.mean(1))
        blades.face(r[-1][:-1], out)
    disc, a = Part(f"Prop{name}/Disc3Blade", "propeller_disc", "PropBlade", origin=at), np.linspace(0, 2 * np.pi, 97)
    radius, turn = DIM["propeller_diameter"] / 2, np.radians(90 - DIM["propeller_phase_deg"])
    disc.face(at + radius * np.stack([np.cos(a), 0 * a, np.sin(a)], -1), Y)
    disc.uv = lambda p: np.stack([p[:, 0] * np.cos(turn) + p[:, 2] * np.sin(turn), p[:, 2] * np.cos(turn) - p[:, 0] * np.sin(turn)], -1) / radius
    return [blades, hub, disc]
