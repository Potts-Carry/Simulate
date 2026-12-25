"""Exterior of the G4M1 Model 11, built from design/outline.json and design/shape.json.

`s` is metres aft of the nose tip, y = S0 - s. outline.json holds pixel picks from the ONI 232
drawing; shape.json holds every other dimension with its basis (read, derived, fitted,
estimated or assumed). Change those files, not the numbers here.
"""
import json
from pathlib import Path

import numpy as np

from surface import Part, sheet, smooth

HERE = Path(__file__).resolve().parent.parent
OUT = json.loads((HERE / "design/outline.json").read_text(encoding="utf-8"))
DIM = {k: v["value"] for k, v in json.loads((HERE / "design/shape.json").read_text(encoding="utf-8"))["values"].items()}
S0 = DIM["origin_station"]
LENGTH, SPAN = DIM["length"], DIM["span"]
KS, KP, KY, KF = LENGTH / 908, LENGTH / 718, SPAN / 897, SPAN / 1146  # metres per pixel by view

side = lambda col: (1069.0 - col) * KS          # side view column -> s
height = lambda row: (604.0 - row) * KS         # side view row -> z
plan = lambda col: (740.0 - col) * KP           # plan view column -> s
xyz = lambda x, s, z: np.stack(np.broadcast_arrays(x, S0 - np.asarray(s, float), z), -1)


# ---------------------------------------------------------------- fuselage
def _ends(s):
    """Station to an angle that opens like a square root at the nose and the tail."""
    return np.arccos(np.clip(1 - 2 * np.asarray(s, float) / LENGTH, -1, 1))


def _track(picks, to_s, to_v):
    p = np.array(picks, float)
    f = smooth(_ends(to_s(p[:, 0])), to_v(p[:, 1]))
    return lambda s: f(_ends(drawn(s)))


def fitted(s):
    """Where the photographs put a drawn fuselage station: the ends move aft, the middle stays."""
    s = np.asarray(s, float)
    return s + DIM["nose_shift"] * np.clip(1 - s / 6.6, 0, 1) + DIM["tail_shift"] * np.clip((s - 15.8) / (LENGTH - 15.8), 0, 1)


def drawn(s):
    """The inverse of `fitted`."""
    s = np.asarray(s, float)
    n, t, c = DIM["nose_shift"], DIM["tail_shift"], LENGTH - 15.8
    return np.where(s < 6.6, (s - n) / (1 - n / 6.6), np.where(s > 15.8, (s * c + 15.8 * t) / (c + t), s))


NOSE, TAIL = DIM["nose_shift"], LENGTH + DIM["tail_shift"]


def _lowered(z, s):
    """Takes the photographed drop out of the drawn canopy, deck and dorsal blister."""
    return z - np.interp(s, [2.92, 3.55, 5.9, 6.9, 8.35], [0, DIM["canopy_drop"], DIM["canopy_drop"], DIM["deck_drop"], 0])


FP = OUT["fuselage"]["px"]
_TOP = _track(FP["top"], side, height)
TOP = lambda s: _lowered(_TOP(s), s)
BOTTOM = _track(FP["bottom"], side, height)
MIDDLE = _track(FP["widest_row"], side, height)
HALF = _track(FP["half_width_plan"], plan, lambda v: v * KY * DIM["fuselage_width_factor"])
NL = OUT["fuselage"]["section"]["lower_exponent"]


def body(s, a, grow=0.0):
    """Fuselage surface; `a` is degrees from the top, positive to the right."""
    s, a = np.broadcast_arrays(np.asarray(s, float), np.radians(np.asarray(a, float)))
    up = np.cos(a) >= 0
    e = np.where(up, 1.0, 2 / NL)
    w, m = HALF(s) + grow, MIDDLE(s)
    h = np.where(up, TOP(s) + grow - m, m - BOTTOM(s) + grow)
    f = lambda c: np.sign(c) * np.abs(c) ** e
    return xyz(w * f(np.sin(a)), s, m + h * f(np.cos(a)))


def at_z(s, z, hand=1):
    """The body angle at a height."""
    m = MIDDLE(s)
    c = (z - m) / (TOP(s) - m) if z >= m else -((m - z) / (m - BOTTOM(s))) ** (NL / 2)
    return hand * float(np.degrees(np.arccos(np.clip(c, -1, 1))))


def side_x(s, z):
    """Half-width of the body at a height, for arrays."""
    m = MIDDLE(s)
    up = z >= m
    q = np.abs(z - m) / np.where(up, TOP(s) - m, m - BOTTOM(s))
    n = np.where(up, 2.0, NL)
    return HALF(s) * np.clip(1 - np.clip(q, 0, 1) ** n, 0, 1) ** (1 / n)


def top_z(s, x):
    """Height of the upper body at a lateral offset, for arrays."""
    return MIDDLE(s) + (TOP(s) - MIDDLE(s)) * np.sqrt(np.clip(1 - (x / HALF(s)) ** 2, 0, 1))


def window(s0, s1, z0, z1, hand):
    """A side window between two stations and two heights."""
    return [(s0, at_z(s0, z0, hand)), (s1, at_z(s1, z0, hand)), (s1, at_z(s1, z1, hand)), (s0, at_z(s0, z1, hand))]


def cone_holes(rings, seams, gap):
    """Panes of a glazed cone between ring stations and longitudinal frames."""
    out = []
    for s0, s1 in rings:
        for a0, a1 in zip(seams, seams[1:]):
            d = [np.degrees(gap / max(0.12, float(HALF(s)))) for s in (s0, s1)]
            out.append(([(s0, a0 + d[0]), (s1, a0 + d[1]), (s1, a1 - d[1]), (s0, a1 - d[0])], True))
    return out


def blister_egg(s, ahead, widest, behind, blunt=2.0, point=1.7):
    """Relative size of an egg-shaped blister: round ahead of its widest station, drawn out behind."""
    s = np.asarray(s, float)
    q = np.where(s < widest, (widest - s) / (widest - ahead), (s - widest) / (behind - widest))
    return np.clip(1 - np.clip(q, 0, 1) ** np.where(s < widest, blunt, point), 0, 1) ** np.where(s < widest, 1 / blunt, 0.8)


WB = OUT["blisters"]["waist"]["px"]
W_SHIFT = DIM["waist_shift"]
W_ENDS = tuple(side(c) + W_SHIFT for c in (WB["side_ends"][1], WB["side_widest_col"], WB["side_ends"][0]))
W_MID, W_H = height(sum(WB["side_rows"]) / 2) - DIM["waist_drop"], (WB["side_rows"][1] - WB["side_rows"][0]) * KS / 2
W_OUT = WB["plan_protrusion"] * KY
DB = OUT["blisters"]["dorsal"]["px"]
D_ENDS = (side(767), side(752), side(690))
_D_TOP = _track(DB["side_top"], side, height)
D_TOP = lambda s: _D_TOP(s) - DIM["deck_drop"] * np.interp(s, [7.6, 8.35], [1, 0])


def waist(hand):
    """Waist blister surface of (s, degrees from its horizontal axis)."""
    def f(s, a):
        s, a = np.broadcast_arrays(np.asarray(s, float), np.radians(np.asarray(a, float)))
        k = blister_egg(s, *W_ENDS)
        z = W_MID + W_H * k * np.sin(a)
        return xyz(hand * (side_x(s, z) - 0.02 + (W_OUT + 0.02) * k * np.cos(a)), s, z)
    return f


def dorsal(s, a):
    """Dorsal blister surface of (s, degrees from its vertical axis)."""
    s, a = np.broadcast_arrays(np.asarray(s, float), np.radians(np.asarray(a, float)))
    k = blister_egg(s, D_ENDS[0], 7.25, D_ENDS[2], point=1.9)
    x = DB["plan_half_width"] * KY * k * np.sin(a)
    rise = np.maximum(D_TOP(s) - TOP(s), 0) + 0.02
    return xyz(x, s, top_z(s, x) - 0.02 + rise * np.cos(a))


def oval(s0, s1, a0, a1, n=12):
    """A convex opening inscribed in a rectangle of (s, angle)."""
    t = 2 * np.pi * (np.arange(n) + 0.5) / n
    return [((s0 + s1) / 2 + (s1 - s0) / 2 * np.cos(q), (a0 + a1) / 2 + (a1 - a0) / 2 * np.sin(q)) for q in t]


def fuselage():
    """Skin with every opening cut, glazing, blisters and their frames."""
    from canopy import footprint
    skin, dark = Part("Fuselage/Skin", None, "Upper"), Part("Fuselage/WindowReveals", None, "Upper")
    glazing = Part("Fuselage/WindowGlass", "cabin_glass", "Glass")
    g = OUT["glazing"]["px"]
    ring = [float(fitted(side(c))) for c in g["nose_ring_cols_side"]]
    nose = cone_holes([(ring[1] + 0.02, ring[0] - 0.02), (NOSE + 0.10, ring[1] - 0.02)], [-30, 30, 90, 150, 210, 270, 330], 0.02)
    tail = [side(c) + DIM["tail_glazing_shift"] for c in g["tail_ring_cols_side"]]
    cone = cone_holes([(tail[0] + 0.02, tail[1] - 0.02), (tail[1] + 0.02, TAIL - 0.14)], list(range(0, 361, 45)), 0.018)
    ports = [(window(float(fitted(side(b))), float(fitted(side(a))), height(r1), height(r0), h), True) for a, b, r0, r1 in g["nose_windows_side"] for h in (1, -1)]
    ports += [(window(side(b) + DIM["tail_glazing_shift"], side(a) + DIM["tail_glazing_shift"], height(r1), height(r0), h), True)
              for a, b, r0, r1 in g["tail_windows_side"] for h in (1, -1)]
    lookouts = [(oval(6.80, 8.00, -32, 32), False)]
    z0, z1 = W_MID - 0.85 * W_H, W_MID + 0.85 * W_H
    for h in (1, -1):
        a0, a1 = sorted((at_z(10.75 + W_SHIFT, z1, h), at_z(10.75 + W_SHIFT, z0, h)))
        lookouts.append((oval(10.38 + W_SHIFT, 11.28 + W_SHIFT, a0, a1), False))
    wrap = [([(s, a % 360) for s, a in p] if min(q[1] for q in p) < 0 <= 360 + min(q[1] for q in p) and max(q[1] for q in p) <= 0
             else p, k) for p, k in ports + lookouts[1:]]
    # The seam runs along the top centreline, which no pane crosses except the nose cap and the dorsal opening.
    split = []
    for p, k in wrap + nose + cone + lookouts[:1]:
        a = np.array(p, float)
        if a[:, 1].min() < 0 < a[:, 1].max():
            split += [(_clip(a, 1), k), (_clip(a, -1), k)]
        elif a[:, 1].max() > 360 > a[:, 1].min():
            a[:, 1] -= 360
            split += [(_clip(a, 1), k), (_clip(a, -1), k)]
        else:
            split.append((a, k))
    for half in footprint():  # the canopy stands on the skin; one cell for each stretch between its corners
        edge = half[-1][1]
        split += [(np.array([(a[0], edge), a, b, (b[0], edge)]), False, False) for a, b in zip(half[:-1], half[1:-1])]
    u = np.linspace(0, np.pi, 72)
    us = NOSE + np.clip(LENGTH * (1 - np.cos(u)) / 2, 2e-4, LENGTH - 2e-4)
    us = np.r_[us, np.linspace(2.6, 3.8, 13)]
    sheet(body, us, np.linspace(0, 360, 73), skin, split, glazing, sign=_outward(body, 5.0, 90, (0, S0 - 5.0, 0)), frame=dark,
          reveal=DIM["frame_depth"])
    parts = [skin, dark, glazing]
    for name, f, ends, rows in (("Dorsal", dorsal, D_ENDS, None), ("WaistRight", waist(1), W_ENDS, 1), ("WaistLeft", waist(-1), W_ENDS, -1)):
        frame, glass = Part(f"Fuselage/{name}Frame", None, "Upper"), Part(f"Fuselage/{name}Glass", "cabin_glass", "Glass")
        t = (1 - np.cos(np.linspace(0, np.pi, 22))) / 2
        us = ends[0] + (ends[2] - ends[0]) * np.clip(t, 2e-4, 1 - 2e-4)
        if name == "Dorsal":
            cut = [side(c) for c in DB["frames_side"]]
            bays, lanes = [(ends[0] + 0.07, cut[1] - 0.018), (cut[1] + 0.018, cut[0] - 0.018), (cut[0] + 0.018, ends[2] - 0.16)], \
                [(-80, -43), (-39, -2.5), (2.5, 39), (43, 80)]
        else:
            cut = [side(c) + W_SHIFT for c in WB["frames_side"]]
            bays, lanes = [(ends[0] + 0.06, cut[1] - 0.018), (cut[1] + 0.018, cut[0] - 0.018), (cut[0] + 0.018, ends[2] - 0.10)], \
                [(-80, -24), (-19, 17), (22, 80)]
        holes = [([(a, c), (b, c), (b, d), (a, d)], True) for a, b in bays for c, d in lanes]
        mid = ((ends[0] + ends[2]) / 2, 0.0)
        inside = f(*mid) - (np.array([0, 0, 0.6]) if rows is None else np.array([rows * 0.6, 0, 0]))
        sheet(f, us, np.linspace(-90, 90, 19), frame, holes, glass, sign=_outward(f, *mid, inside), reveal=0.018)
        parts += [frame, glass]
    return parts


def _clip(a, hand):
    """Half of a convex (s, angle) polygon on one side of angle 0; the left half moves to 360."""
    out = []
    for p, q in zip(a, np.roll(a, -1, 0)):
        if p[1] * hand >= 0:
            out.append(tuple(p))
        if p[1] * q[1] < 0:
            t = p[1] / (p[1] - q[1])
            out.append((p[0] + t * (q[0] - p[0]), 0.0))
    r = np.array(out)
    if hand < 0:
        r[:, 1] += 360
    return r


def _outward(f, u, v, inside):
    from surface import normal_of
    u, v = np.array([float(u)]), np.array([float(v)])
    return 1.0 if ((f(u, v) - inside) * normal_of(f, u, v)).sum() > 0 else -1.0


# ---------------------------------------------------------------- lifting surfaces
def thickness(u):
    """NACA four-digit half thickness for unit thickness ratio, closed at the trailing edge."""
    u = np.clip(u, 0, 1)
    return 5 * (0.2969 * np.sqrt(u) - 0.1260 * u - 0.3516 * u**2 + 0.2843 * u**3 - 0.1036 * u**4)


def spread(a, b, n):
    """Chordwise fractions from a to b, dense near the leading edge."""
    t = np.linspace(0, 1, n)
    return a + (b - a) * (t**2 if a == 0 else t)


class Lift:
    """A surface with a hinged trailing part. `place(q, u, w)` maps span position, chord
    fraction and offset in chords to 3D; `tc(q)` is the thickness ratio, `camber(u)` in chords."""

    def __init__(self, place, tc, chord, camber=lambda u: 0 * u):
        self.place, self.tc, self.chord, self.camber = place, tc, chord, camber

    def point(self, q, u, hand):
        return self.place(q, u, self.camber(u) + hand * self.tc(q) * thickness(u))

    def wrap(self, part, qs, end, start=0.0, n=18):
        """Skin over the chord from `start` to `end(q)`: round the nose if start is 0."""
        rows = []
        for q in qs:
            e = end(q)
            u = spread(start, e, n)
            rows.append(np.array([self.point(q, x, 1) for x in u[::-1]] + [self.point(q, x, -1) for x in (u[1:] if start == 0 else u)]))
        mid = np.array([r.mean(0) for r in rows])
        part.grid(rows, outward=mid)
        return rows

    def cove(self, q, h, lip=0.0, bulge=1.0):
        """The half-round between the skins at hinge fraction h, bulging forward."""
        a, b = self.point(q, h, 1), self.point(q, h, -1)
        c, r = (a + b) / 2, (a - b) / 2
        fwd = self.place(q, h - 0.01, self.camber(h)) - self.place(q, h, self.camber(h))
        fwd = fwd / np.linalg.norm(fwd) * np.linalg.norm(r) * bulge
        t = np.linspace(0, np.pi, 9)
        return np.array([c + r * (1 - lip) * np.cos(x) + fwd * np.sin(x) for x in t])

    def fixed(self, part, qs, h, caps=(True, True)):
        """The part ahead of the hinge, with a concave cove for the moving part's nose."""
        rows = self.wrap(part, qs, h)
        coves = np.array([self.cove(q, h(q)) for q in qs])
        part.grid(coves, outward=coves.mean(1) + 5 * (coves[:, 4] - coves.mean(1)))
        self._caps(part, [np.vstack([r, c[::-1]]) for r, c in zip(rows, coves)], caps)

    def moving(self, part, qs, h):
        """The hinged part with a round nose; the hinge line runs through the nose centre."""
        gap = DIM["control_gap"]
        rows, noses = [], []
        for q in qs:
            hh = h(q) + gap / self.chord(q)
            u = np.linspace(hh, 1, 8)
            rows.append((np.array([self.point(q, x, 1) for x in u]), np.array([self.point(q, x, -1) for x in u])))
            noses.append(self.cove(q, hh, lip=0.05, bulge=0.9))
        inner = np.array([(a.mean(0) + b.mean(0)) / 2 for a, b in rows])
        part.grid([a for a, _ in rows], outward=inner)
        part.grid([b for _, b in rows], outward=inner)
        part.grid(noses, outward=inner)
        self._caps(part, [np.vstack([a[::-1], n, b]) for (a, b), n in zip(rows, noses)], (True, True))
        ends = [noses[0][[0, -1]].mean(0), noses[-1][[0, -1]].mean(0)]
        return np.array(ends)

    def solid(self, part, qs, caps=(True, True)):
        """A run without a hinged part."""
        self._caps(part, self.wrap(part, qs, lambda q: 1.0), caps)

    def _caps(self, part, loops, caps):
        for loop, other, wanted in ((loops[0], loops[1], caps[0]), (loops[-1], loops[-2], caps[1])):
            if wanted:
                n = loop.mean(0) - other.mean(0)
                part.face(loop, n / np.linalg.norm(n))


def hinged(path, role, material, hinge):
    """A part whose local x runs along the hinge from its first end to its second."""
    x = hinge[1] - hinge[0]
    x /= np.linalg.norm(x)
    z = np.array([0, 0, 1.0]) - x * x[2]
    if np.linalg.norm(z) < 0.3:
        z = np.array([1.0, 0, 0]) - x * x[0]
    z /= np.linalg.norm(z)
    return Part(path, role, material, origin=hinge.mean(0), axes=[x, np.cross(z, x), z])


def moved(path, role, material, lift, qs, h, flip):
    """A hinged trailing part in a frame whose x points to the aircraft's right."""
    tmp = Part(path, role, material)
    ends = lift.moving(tmp, qs, h)
    part = hinged(path, role, material, ends[::-1] if flip else ends)
    part.points, part.normals, part.triangles = tmp.points, tmp.normals, tmp.triangles
    return part


W = OUT["wing"]["px"]
HALF_SPAN = SPAN / 2
TIP_Y = 424.5 * KY
_tip = lambda q: np.clip((q - TIP_Y) / (HALF_SPAN - TIP_Y), 0, 1)
TIP_LE = smooth([0, 0.44, 0.74, 0.926, 1], [0, 0.02, 0.10, 0.24, 0.405])
TIP_TE = smooth([0, 0.37, 0.555, 0.78, 0.963, 1], [0, 0.03, 0.15, 0.31, 0.49, 0.585])
root_c, tip_c = DIM["wing_root_chord"], DIM["wing_tip_chord"]
base_chord = lambda q: root_c + (tip_c - root_c) * q / HALF_SPAN
base_le = lambda q: DIM["wing_root_le_station"] + (DIM["wing_tip_le_station"] - DIM["wing_root_le_station"]) * q / HALF_SPAN
wing_le = lambda q: base_le(q) + base_chord(q) * float(TIP_LE(_tip(q)))
wing_chord = lambda q: base_chord(q) * max(0.004, 1 - float(TIP_LE(_tip(q))) - float(TIP_TE(_tip(q))))
BEND = [0.0]  # tip rise in flight; airframe.py --flight sets it for comparison with in-flight photographs
wing_mid = lambda q: DIM["wing_root_mid_z"] + np.tan(np.radians(DIM["wing_dihedral_deg"])) * (q - 0.94) + BEND[0] * (q / HALF_SPAN) ** 2
wing_tc = lambda q: DIM["wing_root_thickness"] + (DIM["wing_tip_thickness"] - DIM["wing_root_thickness"]) * q / HALF_SPAN
incidence = lambda q: DIM["wing_incidence_deg"] - DIM["wing_washout_deg"] * q / HALF_SPAN
camber = lambda u: DIM["wing_camber"] * np.where(u < 0.4, (0.8 * u - u * u) / 0.16, (0.2 + 0.8 * u - u * u) / 0.36)


def wing_place(hand):
    """Maps (span, chord fraction, offset in chords) onto one wing."""
    def f(q, u, w):
        c, t = wing_chord(q), np.radians(incidence(q))
        s_mid = wing_le(q) + c / 2
        d, e = (u - 0.5) * c, w * c
        return xyz(hand * q, s_mid + d * np.cos(t) - e * np.sin(t) * 0, wing_mid(q) - d * np.sin(t) + e * np.cos(t))
    return f


def wing_hinge(q):
    """Chord fraction of the drawn flap and aileron hinge line."""
    (c0, r0), (c1, r1) = W["hinge"]
    k = q / HALF_SPAN  # the wing as drawn has its leading edge at 5.47 (root) and 7.13 (tip)
    shift = (DIM["wing_root_le_station"] - 5.47) * (1 - k) + (DIM["wing_tip_le_station"] - 7.13) * k
    s = plan(c0 + (c1 - c0) * (q / KY - r0) / (r1 - r0)) + shift
    return float(np.clip((s - wing_le(q)) / wing_chord(q), 0.70, 0.90))


def wings():
    """Both wings: fixed panel, flap, aileron and root fillet."""
    out = []
    y_flap, y_joint, y_ail = W["flap_inner_row"] * KY, W["joint_row"] * KY, DIM["aileron_outer_y"]
    slit = DIM["flap_aileron_gap"] / 2
    for hand, name in ((1, "Right"), (-1, "Left")):
        lift = Lift(wing_place(hand), wing_tc, wing_chord, camber)
        panel = Part(f"Wing/{name}Panel", "wing_structure", "Upper")
        lift.solid(panel, np.linspace(0.55, y_flap, 4), (False, True))
        lift.fixed(panel, np.linspace(y_flap, y_ail, 24), wing_hinge)
        k = 1 - (1 - np.linspace(0, 1, 16)) ** 2
        lift.solid(panel, y_ail + (HALF_SPAN - 1e-3 - y_ail) * k)
        flap = moved(f"Wing/{name}Flap", f"flap_{name.lower()}", "Upper", lift, np.linspace(y_flap + 0.01, y_joint - slit, 12), wing_hinge, hand < 0)
        ail = moved(f"Wing/{name}Aileron", f"aileron_{name.lower()}", "Upper", lift, np.linspace(y_joint + slit, y_ail - 0.01, 12), wing_hinge, hand < 0)
        out += [panel, flap, ail, _fillet(name, hand, lift)]
    return out


def _fillet(name, hand, lift):
    """A small root fairing swelling the section toward the fuselage side."""
    p = Part(f"Wing/{name}Fillet", "wing_structure", "Upper")
    rows = []
    for t in np.linspace(0, 1, 8):
        q, k = 1.34 - 0.62 * t, (t**2.2)
        u = spread(0, 0.8, 16)
        ring = [lift.place(q, x, float(camber(np.array(x))) + h * (wing_tc(q) * float(thickness(x)) + 0.004 * (1 - t) + 0.055 * k * np.sqrt(max(x, 0) + 0.02)))
                for h, xs in ((1, u[::-1]), (-1, u[1:])) for x in xs]
        rows.append(np.array(ring) + np.array([0, 0.10 * k, 0]) * np.array([[1 - x / 0.8] for x in np.r_[u[::-1], u[1:]]]))
    p.grid(rows, outward=np.array([r.mean(0) for r in rows]))
    return p


T = OUT["tailplane"]["px"]


def tailplane():
    """Fixed tailplane and elevators."""
    grow = 1 + DIM["tailplane_half_span_add"] / (T["leading"][-1][1] * KY)
    le = np.array([(r * KY * grow, plan(c) + DIM["tailplane_shift"]) for c, r in T["leading"]])
    te = np.array([(r * KY * grow, plan(c) + DIM["tailplane_shift"]) for c, r in T["trailing"]])
    f_le = smooth(np.r_[0, le[:, 0]], np.r_[le[0, 1] - 0.15, le[:, 1]])
    f_te = smooth(np.r_[0, te[:, 0]], np.r_[te[0, 1], te[:, 1]])
    tip = T["leading"][-1][1] * KY * grow
    chord = lambda q: max(0.004, float(f_te(q) - f_le(q)))
    hinge_s = plan(T["elevator_hinge_col"]) + DIM["tailplane_shift"]
    h = lambda q: float(np.clip((hinge_s - f_le(q)) / chord(q), 0.3, 0.9))
    z = DIM["tailplane_z"]
    out = []
    for hand, name in ((1, "Right"), (-1, "Left")):
        place = lambda q, u, w, hand=hand: xyz(hand * q, float(f_le(q)) + u * chord(q), z + w * chord(q))
        lift = Lift(place, lambda q: DIM["tail_thickness"], chord)
        fixed = Part(f"Tail/{name}Stabiliser", None, "Upper")
        y0, y1 = T["elevator_root_row"] * KY, DIM["elevator_outer_y"]
        lift.solid(fixed, np.linspace(0.2, y0, 3), (False, True))
        lift.fixed(fixed, np.linspace(y0, y1, 14), h)
        lift.solid(fixed, y1 + (tip - 1e-3 - y1) * (1 - (1 - np.linspace(0, 1, 10)) ** 2))
        out += [fixed, moved(f"Tail/{name}Elevator", "elevator", "Upper", lift, np.linspace(y0 + 0.015, y1 - 0.01, 10), h, hand < 0)]
    return out


def fin_edges():
    """Leading and trailing stations of the fin as functions of height."""
    lead = np.array(OUT["fin"]["px"]["leading"], float)[1:]
    slope = (lead[1, 0] - lead[3, 0]) / (lead[1, 1] - lead[3, 1])
    lead = np.vstack([[lead[1, 0] + slope * 60, lead[1, 1] + 60], lead[1:]])
    trail = np.array(OUT["fin"]["px"]["trailing"], float)
    low = trail[-1] + (trail[-1] - trail[-3]) * 0.8
    trail = np.vstack([trail, low])
    lead_z, lead_s = fin_fit(height(lead[:, 1]), side(lead[:, 0]), False)
    trail_z, trail_s = fin_fit(height(trail[:, 1]), side(trail[:, 0]), True)
    trail_s[0] = lead_s[-1] = (lead_s[-1] + trail_s[0]) / 2
    return smooth(lead_z, lead_s), smooth(trail_z, trail_s)


def fin_fit(z, s, trailing):
    """Moves drawn fin points to where the photographs put them."""
    root, top = height(552.5), height(436.8)
    k = np.clip((np.asarray(z, float) - root) / (top - root), 0, 1)
    z = z - DIM["fin_top_drop"] * k
    peak = top - DIM["fin_top_drop"]
    if trailing:
        return z, s + DIM["rudder_shift"] - DIM["fin_top_round_trail"] * np.clip(1 - (peak - z) / 0.7, 0, 1)
    return z, s + DIM["fin_shift"] + DIM["fin_tip_shift"] * k + DIM["fin_top_round_lead"] * np.clip(1 - (peak - z) / 0.5, 0, 1) ** 2


def fin():
    """Fin with its dorsal lead-in, and the rudder."""
    f_le, f_te = fin_edges()
    chord = lambda q: max(0.004, float(f_te(q) - f_le(q)))
    place = lambda q, u, w: xyz(w * chord(q), float(f_le(q)) + u * chord(q), q)
    lift = Lift(place, lambda q: DIM["fin_thickness"], chord)
    (c0, r0), (c1, r1) = OUT["fin"]["px"]["rudder_hinge"]
    hs = lambda q: side(c0 + (c1 - c0) * ((604 - q / KS) - r0) / (r1 - r0)) + DIM["rudder_shift"]
    h = lambda q: float((hs(q) - f_le(q)) / chord(q))
    z0, z1, top = height(r1), height(r0) - DIM["fin_top_drop"], height(436.8) - DIM["fin_top_drop"]
    fixed = Part("Tail/Fin", None, "Upper")
    foot = float(TOP(float(f_te(0.45)))) - 0.03  # clear of the tail glazing
    lift.solid(fixed, np.linspace(foot, z0, 4), (False, True))
    lift.fixed(fixed, np.linspace(z0, z1, 16), h)
    lift.solid(fixed, z1 + (top - 1e-3 - z1) * (1 - (1 - np.linspace(0, 1, 12)) ** 2))
    tmp = Part("Tail/Rudder", "rudder", "Upper")
    ends = lift.moving(tmp, np.linspace(z0 + 0.015, z1 - 0.012, 12), h)
    axis = (ends[1] - ends[0]) / np.linalg.norm(ends[1] - ends[0])
    rudder = Part("Tail/Rudder", "rudder", "Upper", origin=ends[0], attrs={"hinge": axis})
    rudder.points, rudder.normals, rudder.triangles = tmp.points, tmp.normals, tmp.triangles
    # Lead-in that eases the fin's leading edge into the spine.
    lead = Part("Tail/FinLeadIn", None, "Upper")
    rows = []
    for t in np.linspace(0, 1, 9):
        s = side(396) + (side(352) - side(396)) * t
        crest = float(TOP(s)) + (height(526) - float(TOP(side(352)))) * t**2.4 * 0.55
        w = 0.02 + 0.075 * t
        rows.append([xyz(x * w, s, crest - (crest - float(TOP(s)) + 0.10) * abs(x) ** 1.6) for x in np.linspace(-1, 1, 11)])
    lead.grid(rows, outward=(0, S0 - 15.5, -1))
    return [fixed, rudder, lead]


# ---------------------------------------------------------------- nacelles
NX, NZ = DIM["nacelle_x"], DIM["nacelle_z"]
N_FRONT, N_FLAP0, N_FLAP1 = DIM["cowl_front_station"], side(861), side(848)
_nb = np.array(OUT["nacelle"]["px"]["side_underside"], float)
R_N = OUT["nacelle"]["px"]["front_diameter"] * KF / 2
N_END = DIM["nacelle_tail_station"]
_ahead = lambda s: np.where(np.asarray(s) > 5.9, 5.9 + (np.asarray(s) - 5.9) * (N_END - 5.9) / (9.12 - 5.9), s)  # drawn tail 9.12
N_TOP = smooth([4.4, 5.2, 5.8, 6.6, 7.4, N_END], [NZ + R_N, NZ + R_N - 0.01, NZ + R_N - 0.04, 0.38, 0.18, -0.32])
N_BOT = smooth(np.r_[4.4, _ahead(side(_nb[:, 0])), N_END], np.r_[NZ - R_N, height(_nb[:, 1]) + (NZ - R_N) - height(650), -0.36])
N_WID = smooth(_ahead([4.4, 5.6, 6.4, 7.2, 8.1, 8.75, 9.12]), [R_N, R_N, R_N * 0.985, R_N * 0.92, R_N * 0.72, R_N * 0.42, 0.03])


def nacelle_skin(hand):
    """Nacelle behind the cowl flaps; angle in degrees from the top, positive outboard."""
    def f(s, a):
        s, a = np.broadcast_arrays(np.asarray(s, float), np.radians(np.asarray(a, float)))
        t, b = N_TOP(s), N_BOT(s)
        return xyz(hand * (NX + N_WID(s) * np.sin(a)), s, (t + b) / 2 + (t - b) / 2 * np.cos(a))
    return f


def nacelles():
    """Nacelle bodies behind the cowl flaps, cut open over the wheel bays."""
    from undercarriage import bay_openings
    out = []
    for hand, name in ((1, "Right"), (-1, "Left")):
        part = Part(f"Nacelle/{name}Body", None, "Upper")
        f = nacelle_skin(hand)
        us = np.r_[N_FLAP0 + 0.06, N_FLAP1, np.linspace(N_FLAP1 + 0.1, N_END - 0.5, 24), np.linspace(N_END - 0.5, N_END - 0.002, 9)]
        sheet(f, us, np.linspace(0, 360, 73), part, [(p, False, False) for p in bay_openings()], None, sign=_outward(f, 5.5, 90, np.array([hand * NX, S0 - 5.5, NZ])))
        lip = np.array([[f(np.array(s), np.array(a)) for a in np.linspace(0, 360, 73)] for s in (N_FLAP0 + 0.06, N_FLAP0 + 0.09)])
        lip[1] = lip[0] + ([hand * NX, S0 - N_FLAP0 - 0.09, NZ] - lip[0]) * [0.06, 0, 0.06] + [0, -0.03, 0]
        part.grid(lip, outward=np.array([hand * NX, S0 - 9, NZ]))
        out.append(part)
    return out


def rotate(part, pivot, axis, angle):
    """Turns a finished part about an axis through pivot."""
    a = np.asarray(axis, float)
    k = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    r = np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k
    part.points = [(p - pivot) @ r.T + pivot for p in part.points]
    part.normals = [n @ r.T for n in part.normals]
