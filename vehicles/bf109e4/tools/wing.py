"""Wing, slats, flaps, ailerons and radiators of the Bf 109 E-4; frame and source names as in shape.py."""
import math

from shape import HALF_SPAN, ORIGIN_S, Part, lerp, pchip

ROOT_X, RIB_7, TIP_X = 0.615, 4.745, 4.79  # rib 1 and rib 7 PLAN; front corner of the tip PHOTO TIPF
ROOT_LEAD, SWEEP = 1.870, 0.073  # PHOTO GUN with the sweep from RAE's 1 deg at the quarter chord
CHORD = [(ROOT_X, 2.1404), (RIB_7, 1.0424)]  # manual rib 1: 956.2 + 1184.2 mm; RAE tip 3.42 ft, set at rib 7 as PLAN (1.038) and PHOTO TIPR show
THICK = [(ROOT_X, 0.148), (HALF_SPAN, 0.105)]  # RAE table
INCIDENCE = math.radians(1.70)  # manual 1 deg 42 min; no twist is stated
DIHEDRAL = math.tan(math.radians(5.75))  # RAE table; PHOTO GUN and TIPF agree within 0.01 m
ROOT_Z = -0.340  # leading edge at rib 1: PHOTO GUN and FIG5
CAMBER = 0.023  # fitted to the three lower-surface heights of rib 1, within 4 mm
FLAP, AILERON = (ROOT_X - 0.03, 3.149), (3.155, 4.842)  # RAE: 1.92 ft, 10.35 ft and Fig 10; the end just inside the rear corner of the tip is PHOTO dg200_snow
SLAT = (2.46, 4.735)  # RAE: 0.462 of the half span, ending at the tip joint
SLAT_CHORD = [(2.46, 0.221), (4.735, 0.127)]  # RAE Fig 6
FLAP_CHORD = [(1.0, 0.395), (2.95, 0.275)]  # aft of the upper shroud: RAE Fig 7, hinge station
AILERON_CHORD = [(3.155, 0.277), (4.86, 0.196)]  # aft of the upper shroud: RAE Fig 10
TIP = [(0.0, 4.79), (0.02, 4.822), (0.06, 4.852), (0.14, 4.882), (0.30, 4.915), (0.50, 4.940), (0.70, 4.950), (0.84, 4.936), (0.94, 4.895), (1.0, 4.852)]  # manual span; the nearly straight edge is PHOTO manston, dg200_above
RADIATOR = (0.705, 1.217, 2.965, 0.118)  # inner, outer, inlet station, depth below the skin: PHOTO RADI, RADO; RAE Fig 7


def lead(x):
    """Leading edge station."""
    return ROOT_LEAD + SWEEP * (x - ROOT_X)


def chord(x):
    """Chord length."""
    a, b = CHORD
    return a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])


def mean_line(u):
    """Camber line of the 2R1 family as fitted: highest near 0.3, slightly reflexed behind."""
    if u < 0.3:
        return CAMBER * (u / 0.3) * (2 - u / 0.3)
    t = (u - 0.3) / 0.7
    return CAMBER * (1 - t) ** 2 * (1 + 0.55 * t * 2)


def half_thick(u):
    """Four-digit thickness form closed at the trailing edge, for unit thickness."""
    return 5 * (0.2969 * math.sqrt(max(u, 0.0)) - 0.126 * u - 0.3516 * u * u + 0.2843 * u**3 - 0.1036 * u**4)


def point(x, u, surface, side=1, out=0.0):
    """Wing surface point; `surface` runs from -1 (lower) to 1 (upper), `out` moves it off the skin."""
    c, thick = chord(x), pchip(THICK, x)
    z = ROOT_Z + DIHEDRAL * (x - ROOT_X) + c * (mean_line(u) + surface * thick * half_thick(u) - math.tan(INCIDENCE) * u) + out * (1 if surface > 0 else -1)
    return (side * x, ORIGIN_S - lead(x) - c * u, z)


def bent(x, u, surface, side=1):
    """Wing point near the tip, where the joint runs outboard from the nose to the end of the aileron."""
    t = min(1.0, max(0.0, (u - 0.30) / 0.35))
    return point(x + (AILERON[1] - TIP_X) * t * t * (3 - 2 * t) * min(1.0, max(0.0, (x - 4.60) / (TIP_X - 4.60))), u, surface, side)


def spread(low, high, count, both=True):
    """Chord fractions bunched at the ends."""
    if both:
        return [low + (high - low) * (1 - math.cos(math.pi * i / count)) / 2 for i in range(count + 1)]
    return [low + (high - low) * (1 - math.cos(math.pi / 2 * i / count)) for i in range(count + 1)]


def leading(x, side, lip, low, share=1.0):
    """Leading edge from the upper lip to the lower; `share` below 1 draws the fixed nose behind the slat."""
    outer = [point(x, lip * (1 - i / 12) ** 2, 1, side) for i in range(13)] + [point(x, low * (i / 2) ** 2, -1, side) for i in (1, 2)]
    a, b, out = outer[0], outer[-1], []
    for i, p in enumerate(outer):
        base = [u + (v - u) * i / 14 for u, v in zip(a, b)]
        out.append(tuple(u + (v - u) * share for u, v in zip(base, p)))
    return out


def lips(x):
    """Chord fractions of the slat's upper and lower rear edges."""
    return pchip(SLAT_CHORD, x) / chord(x), 0.012


def main_ring(x, side, end_up, end_low, slat, count=26):
    """Closed ring of the fixed wing: upper skin forward, nose, lower skin aft."""
    lip, low = lips(x)
    nose = leading(x, side, lip, low, 0.55 if slat else 1.0)  # RAE Fig 6: the fixed nose is blunter and lies behind the slat
    upper = [bent(x, u, 1, side) for u in reversed([lip + (end_up - lip) * i / count for i in range(count + 1)])]
    lower = [bent(x, low + (end_low - low) * (i / count) ** 1.5, -1, side) for i in range(count + 1)]
    ring = upper[:-1] + nose + lower[1:]
    return ring + [ring[0]]


def trailing(x, table):
    """Chord fraction where the fixed skin ends ahead of a trailing-edge surface."""
    return 1 - lerp([(p - 9, q + 9 * slope(table)) for p, q in table[:1]] + [(p + 9, q - 9 * slope(table)) for p, q in table[1:]], x) / chord(x)


def slope(table):
    """Fall of a two-row table per metre."""
    return (table[0][1] - table[1][1]) / (table[1][0] - table[0][0])


def panel(side, word):
    """Fixed wing out to the tip joint, with steps at the slat and the trailing-edge surfaces."""
    part = Part(f"Wing/{word}Panel", "wing_structure", "Skin")
    stations = sorted({0.30, 0.45} | {ROOT_X + (TIP_X - ROOT_X) * i / 44 for i in range(45)} | {*SLAT, *AILERON[:1], FLAP[0], FLAP[1]})
    rows = []
    for x in stations:
        for near in (-1e-6, 1e-6):
            q = x + near
            table = FLAP_CHORD if FLAP[0] < q < FLAP[1] else AILERON_CHORD if AILERON[0] < q < AILERON[1] else None
            up = trailing(x, table) if table else 1.0
            ring = main_ring(x, side, up, up - (0.035 if table else 0.0), SLAT[0] < q < SLAT[1])
            if not rows or max(math.dist(a, b) for a, b in zip(ring, rows[-1])) > 1e-5:
                rows.append(ring)
    columns = len(rows[0]) - 1
    up = trailing(TIP_X + 0.02, AILERON_CHORD)
    part.ghost([rows[-1], main_ring(TIP_X + 0.02, side, up, up - 0.035, False)], side < 0)
    part.solid(rows, side < 0, lambda i, j: "Dark" if j == columns - 1 else "SkinLower" if j >= 40 else None)
    return part


def tip(side, word):
    """Squared tip cap with a rounded edge, and the skin beside the aileron's outer end."""
    part = Part(f"Wing/{word}Tip", "wing_hardware", "Skin")
    count, rows = 26, []
    for k in range(13):
        t = math.sin(math.pi / 2 * k / 12)
        ring = []
        for u, surface in [(u, 1) for u in reversed(spread(0, 1, count))] + [(u, -1) for u in spread(0, 1, count)[1:]]:
            joint = abs(bent(TIP_X, u, 0)[0])
            x = joint + (pchip(TIP, u) - joint) * t
            p, m = point(x, u, surface, side), point(x, u, 0, side)
            flat = math.sqrt(max(0.0, 1 - t**3))
            ring.append(tuple(b + (a - b) * flat for a, b in zip(p, m)))
        rows.append(ring + [ring[0]])
    part.solid(rows, side < 0, lambda i, j: "SkinLower" if j >= count else None)
    order = [(u, 1) for u in reversed(spread(0, 1, count))] + [(u, -1) for u in spread(0, 1, count)[1:]]
    inside = [bent(TIP_X - 0.03, u, surface, side) for u, surface in order]
    part.ghost([inside + inside[:1], rows[0]], side < 0)
    return part


SLAT_OPEN = ((2.46, 0.0753, 0.0175), (4.735, 0.0500, 0.0115))  # forward and down along the chord: RAE Fig 6; manual 72 mm at rib 4, 56 mm at rib 6
SLAT_TURN = 0.059  # nose down when open: RAE Fig 6, both edges


def slat_joints(side, channel):
    """Slide, sweep and turn that carry the slat from closed to open."""
    (a, fore_a, drop_a), (b, fore_b, drop_b) = SLAT_OPEN
    fore, drop, middle = (fore_a + fore_b) / 2, (drop_a + drop_b) / 2, (a + b) / 2
    move = (0.0, fore * math.cos(INCIDENCE) + drop * math.sin(INCIDENCE), fore * math.sin(INCIDENCE) - drop * math.cos(INCIDENCE))
    size, nose = math.hypot(*move), point(middle, 0.0, 1, side)
    along = (1.0, -side * SWEEP, side * DIHEDRAL)
    size_along = math.sqrt(sum(c * c for c in along))
    return [(channel, nose, tuple(c / size for c in move), size, 0.0, True), (channel, nose, (0.0, 0.0, 1.0), -side * (fore_a - fore_b) / (b - a), 0.0, False),
            (channel, nose, tuple(c / size_along for c in along), -SLAT_TURN, 0.0, False)]


def slat(side, word):
    """Automatic leading-edge slat, closed."""
    part = Part(f"Wing/{word}Slat", "wing_hardware", "Skin")
    a, b, rows = SLAT[0] + 0.004, SLAT[1] - 0.004, []
    for i in range(17):
        x = a + (b - a) * i / 16
        ring = leading(x, side, *lips(x)) + leading(x, side, *lips(x), 0.60)[-2:0:-1]
        rows.append(ring + [ring[0]])
    part.solid(rows, side < 0, lambda i, j: "Interior" if j >= 14 else None)
    part.joints = slat_joints(side, "door_0" if side < 0 else "door_1")
    return part


def surface(side, name, role, span, table, reach, hinge_back, drop):
    """Flap or aileron: a closed section with a rounded nose under the shroud."""
    part = Part(name, role, "Skin")
    a, b, rows = span[0] + 0.005, span[1] - 0.005, []
    for i in range(21):
        x = a + (b - a) * i / 20
        start = trailing(x, table)
        c = chord(x)
        nose = start - reach * (1 - start)  # RAE Fig 7 and Fig 10: the nose reaches under the shroud
        ring = [point(x, u, 1, side) for u in reversed(spread(start + 0.004 / c, 1.0, 12, False))]
        up, low = ring[-1], point(x, start + 0.05 * (1 - start), -1, side)
        mid = ((up[2] + low[2]) / 2, (up[2] - low[2]) / 2)
        for k in range(1, 9):
            t = math.pi * k / 9
            ring.append((side * x, up[1] + (low[1] - up[1]) * k / 9 + (start - nose) * c * math.sin(t), mid[0] + 0.96 * mid[1] * math.cos(t) - 0.004 * math.sin(t)))
        ring += [point(x, u, -1, side) for u in spread(start + 0.05 * (1 - start), 1.0, 12, False)]
        rows.append(ring + [ring[0]])
    part.solid(rows, side < 0, lambda i, j: "SkinLower" if j >= 18 else None)

    def axis(x):  # the hinge lies below the lower skin
        p = point(x, 1 - hinge_back(x) / chord(x), -1, side)
        return (p[0], p[1], p[2] - drop)
    part.hinge = (axis(a), axis(b))
    return part


def point_at(side, x, s, surface=-1):
    """Wing skin point by span and station."""
    return (side * x, ORIGIN_S - s, skin_z(x, s, surface))


def skin_z(x, s, side_surface):
    """Height of the wing skin at a station."""
    return point(x, min(1.0, max(0.0, (s - lead(x)) / chord(x))), side_surface)[2]


def radiator(side, word):
    """Coolant radiator duct under the wing with its inlet, core and closed exit flap."""
    inner, outer, start, deep = RADIATOR
    part, flap = Part(f"Wing/{word}Radiator", "wing_hardware", "SkinLower"), Part(f"Wing/{word}RadiatorFlap", "cowl_flap_hinged", "SkinLower")
    xs = [inner + (outer - inner) * i / 8 for i in range(9)]
    low = lambda x, s, d: (side * x, ORIGIN_S - s, skin_z(x, s, -1) - d)
    lip, rear, end = start + 0.045, start + 0.42, start + 0.60  # RAE Fig 7
    depth = [(start, 0.030), (lip, deep), (lip + 0.10, deep + 0.012), (rear, deep + 0.004)]
    s_out = [start + (lip - start) * i / 3 for i in range(4)] + [lip + (rear - lip) * i / 8 for i in range(1, 9)]
    bottom = [[low(x, s, pchip(depth, s)) for x in xs] for s in s_out]
    part.grid(bottom[3:], side > 0)
    inside = [[(p[0], p[1], p[2] + 0.012) for p in row] for row in bottom[3:]]
    part.grid(inside, side < 0, lambda i, j: "Interior")
    part.grid([bottom[3], inside[0]], side < 0)
    for x, turn in ((inner, side > 0), (outer, side < 0)):  # side walls with thickness
        for shift, face, paint in ((0.0, turn, None), (0.010 if x == inner else -0.010, not turn, "Interior")):
            wall = [[low(x + shift, s, d * pchip(depth, s) - 0.02 * (1 - d)) for d in (0.0, 0.5, 1.0)] for s in s_out]
            part.grid(wall, face, lambda i, j, paint=paint: paint)
        edge = [(start, d) for d in (0.0, 0.5, 1.0)] + [(s, 1.0) for s in s_out[1:4]]
        part.grid([[low(x + shift, s, d * pchip(depth, s) - 0.02 * (1 - d)) for s, d in edge] for shift in (0.0, 0.010 if x == inner else -0.010)], not turn)
    part.grid([bottom[-1], inside[-1]], side > 0)
    for s, paint in ((lip + 0.09, "Core"), (lip + 0.30, "Core")):  # faces of the core
        part.grid([[low(x, s, -0.02) for x in xs], [low(x, s, deep) for x in xs]], (side > 0) == (s < lip + 0.2), lambda i, j, paint=paint: paint)
    part.box(low((inner + outer) / 2, lip + 0.01, -0.01), low((inner + outer) / 2, lip + 0.01, deep), 0.012, 0.05, (0, 1, 0))
    exit_depth = [(rear, deep + 0.004), (rear + 0.05, deep), (end, 0.050)]
    rows = [[low(x, s, pchip(exit_depth, s)) for x in xs] for s in [rear + 0.003 + (end - rear) * i / 8 for i in range(9)]]
    flap.grid(rows, side > 0)
    flap.grid([[(p[0], p[1], p[2] + 0.010) for p in row] for row in rows], side < 0, lambda i, j: "Interior")
    flap.grid([rows[-1], [(p[0], p[1], p[2] + 0.010) for p in rows[-1]]], side > 0)
    for column, turn in ((0, side > 0), (-1, side < 0)):
        flap.grid([[r[column], (r[column][0], r[column][1], min(r[column][2] + 0.112 * (1 - 0.7 * i / 8), low(xs[column], ORIGIN_S - r[column][1], 0.0)[2] + 0.02))] for i, r in enumerate(rows)], not turn)
    flap.hinge = (rows[0][0], rows[0][-1])
    a, b = sorted(flap.hinge)
    size = math.dist(a, b)
    flap.joints = [("door_2" if side < 0 else "door_3", a, tuple((q - p) / size for p, q in zip(a, b)), math.radians(50.1), 0.0, False)]  # RAE Fig 7, closed to open
    return [part, flap]


def fillet(side, word):
    """Root fairing: a short lip at the leading edge and a tapered body behind the trailing edge."""
    part, rows = Part(f"Wing/{word}Fillet", "wing_structure", "Skin"), []
    from shape import hull_x
    tail = [(0.0, 0.0), (0.25, 0.06), (0.5, 0.16), (0.75, 0.28), (1.0, 0.40)]  # PLAN draws 0.6 m, PHOTO stbd_side about 0.3 m
    for k in range(9):
        t = k / 8
        x = ROOT_X - 0.02 - (ROOT_X - 0.02 - 0.36) * t
        back, ring = lead(x) + chord(x) + pchip(tail, t), []
        for u, surf in [(u, 1) for u in reversed(spread(0.55, 1.0, 12))] + [(u, -1) for u in spread(0.55, 1.0, 12)]:
            s = lead(x) + chord(x) * 0.55 + (back - lead(x) - chord(x) * 0.55) * (u - 0.55) / 0.45
            p = point(x, u, surf, side)
            lift = 0.075 * t * t * (1 - abs(2 * (u - 0.55) / 0.45 - 1) ** 2) if surf > 0 else 0.0
            rise = 0.150 * t * ((u - 0.55) / 0.45) ** 2  # PHOTO stbd_side: the fairing climbs the hull side as it ends
            ring.append((side * min(x, hull_x(s, p[2] + rise) + 0.004 + (x - 0.36) * 0.98), ORIGIN_S - s, p[2] + lift + rise + 0.002 * surf))
        rows.append(ring + [ring[0]])
    part.solid(rows, side > 0, lambda i, j: "SkinLower" if j >= 13 else None)
    return part


def wings():
    """Every part of both wings."""
    out = []
    for side, word in ((1, "Right"), (-1, "Left")):
        out += [panel(side, word), tip(side, word), slat(side, word), fillet(side, word), *radiator(side, word)]
        out.append(surface(side, f"Wing/{word}Flap", f"flap_{word.lower()}", FLAP, FLAP_CHORD, 0.30, lambda x: lerp([(1.0, 0.401), (2.95, 0.279)], x), 0.012))
        out.append(surface(side, f"Wing/{word}Aileron", f"aileron_{word.lower()}", AILERON, AILERON_CHORD, 0.28, lambda x: lerp(AILERON_CHORD, x), 0.017))
    return out
