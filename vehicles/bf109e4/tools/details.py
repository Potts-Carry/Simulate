"""Propeller, exhausts, intake, landing gear and small fittings of the Bf 109 E-4; names as in shape.py."""
import math

from shape import ORIGIN_S, PROP_S, SPINNER, Part, circle, cross, hull_x, pchip, sub, unit

RADIUS = 1.55  # manual: VDM 9-11081E, 3.10 m
# Blade outline as radius share, chord and thickness share: chord measured in front_gear and 5587, thickness and twist ASSUMED
BLADE = [(0.150, 0.125, 1.0), (0.185, 0.130, 0.85), (0.22, 0.160, 0.55), (0.28, 0.205, 0.33), (0.36, 0.236, 0.23), (0.46, 0.255, 0.160), (0.56, 0.260, 0.125), (0.68, 0.247, 0.100), (0.78, 0.222, 0.085),
         (0.87, 0.183, 0.075), (0.935, 0.137, 0.070), (0.975, 0.086, 0.068), (0.994, 0.038, 0.066), (1.0, 0.008, 0.065)]
PITCH = 2.35  # metres at the drawn setting, ASSUMED: about 25 deg at three quarters of the radius
AXLE, PIVOT = (0.953, 1.955, -1.390), (0.606, 2.165, -0.445)  # PHOTO front_gear: leg axis and tyre outline on the planes s = 2.2 to 1.98
CAMBER, TOE = math.radians(4.9), math.radians(-7.5)  # PHOTO front_gear: the wheel leans outward below; the cover's front edge stands outboard
DISC = 0.315  # radius of the leg cover's wheel disc, PHOTO low_front
TYRE, TAIL_TYRE = (0.325, 0.075), (0.145, 0.055)  # manual 650 x 150 and 290 x 110
TAIL_AXLE = (0.0, 7.75, -0.030)  # PHOTO TW


def propeller():
    """Spinner with its open nose and three blades."""
    spinner = Part("Propeller/Spinner", "propeller_spinner", "Spinner")
    rows = [circle(0.10, 0.058), *(circle(s, r) for s, r in SPINNER), circle(0.360, 0.30)]
    spinner.solid(rows, zone=lambda i, j: "Dark" if i == 0 else None, ends="Dark")
    out = [spinner]
    for n in range(3):
        part, turn, rows = Part(f"Propeller/Blade{n + 1}", "propeller_blades", "Blade"), 2 * math.pi * n / 3, []
        for share, chord, thick in BLADE:
            r = share * RADIUS
            twist = math.atan2(PITCH, 2 * math.pi * r) if share > 0.22 else math.atan2(PITCH, 2 * math.pi * 0.22 * RADIUS)
            ring = []
            for k in range(25):
                u = (1 - math.cos(2 * math.pi * (k % 24) / 24)) / 2
                across = (0.35 - u) * chord
                form = math.sqrt(max(0.0, u * (1 - u))) * (1.25 - 0.5 * u if share > 0.22 else 1.0)
                off = (1 if k % 24 < 12 else -0.45 if share > 0.3 else -1) * form * thick * chord
                # clockwise from the cockpit: the leading edge moves to +x at the top
                x, y = across * math.cos(twist) + off * -math.sin(twist), across * math.sin(twist) + off * math.cos(twist)
                ring.append((x * math.cos(turn) + r * math.sin(turn), ORIGIN_S - PROP_S + y, r * math.cos(turn) - x * math.sin(turn)))
            rows.append(ring)
        part.solid(rows)
        cuff, axis = Part(f"Propeller/Root{n + 1}", "propeller_blades", "Metal"), (math.sin(turn), 0, math.cos(turn))
        cuff.tube([tuple(c * r + (0, ORIGIN_S - PROP_S, 0)[k] for k, c in enumerate(axis)) for r in (0.17, 0.262)], [0.080, 0.080], 24)
        out += [part, cuff]
    return out


def exhausts():
    """Six ejector stubs on each side under a shroud."""
    out = []
    for side, word in ((1, "Right"), (-1, "Left")):
        shroud, stubs = Part(f"Fuselage/{word}ExhaustShroud", "cabin_exterior", "Cowl"), Part(f"Fuselage/{word}Exhausts", "cabin_exterior", "Exhaust")
        wall = lambda s, z: hull_x(s, z) - 0.012
        edge = lambda s: pchip([(0.64, 0.450), (0.75, 0.492), (0.90, 0.503), (1.855, 0.467)], s)  # PHOTO EXF, EXR, front_gear
        rows = []
        for i in range(27):  # flat strip above the stubs
            s = 0.64 + (1.862 - 0.64) * i / 26
            reach = edge(s) - wall(s, -0.070)
            ring = [(wall(s, -0.070), -0.066), (wall(s, -0.070) + reach, -0.074), (wall(s, -0.070) + reach, -0.082), (wall(s, -0.082), -0.084)]
            rows.append([(side * x, ORIGIN_S - s, z) for x, z in ring + ring[:1]])
        shroud.solid(rows, side < 0)
        rows = []
        for i in range(9):  # intake scoop ahead of the first stub: PHOTO EXF, front_gear
            s = 0.64 + 0.255 * i / 8
            reach, low = edge(s) - wall(s, -0.07), -0.155
            ring = [(wall(s, -0.07), -0.070), (wall(s, -0.07) + reach, -0.076), (wall(s, -0.11) + reach, -0.115), (wall(s, -0.15) + 0.55 * reach, low), (wall(s, low), low - 0.012)]
            rows.append([(side * x, ORIGIN_S - s, z) for x, z in ring + ring[:1]])
        shroud.solid(rows, side < 0, ends="Dark")
        for n in range(6):
            a, b = 0.905 + 0.158 * n, 0.905 + 0.158 * n + 0.146
            rows = []
            for t, share in ((0.0, 0.2), (0.35, 0.65), (0.75, 0.9), (1.0, 0.95)):
                s = a + (b - a) * t
                out_by = (edge(s) - wall(s, -0.09)) * share
                ring = [(wall(s, -0.09), -0.088), (wall(s, -0.09) + out_by, -0.092), (wall(s, -0.12) + out_by, -0.120), (wall(s, -0.15) + out_by * 0.8, -0.150), (wall(s, -0.155), -0.156)]
                rows.append([(side * x, ORIGIN_S - s, z) for x, z in ring + ring[:1]])
            stubs.solid(rows, side < 0, ends="Dark")
        out += [shroud, stubs]
    return out


def intake():
    """Supercharger intake on the port side only, with a slanted grille face. PHOTO: the grille's four corners
    and the tail end meet within 20 mm in port_front_quarter, dg200_flight and manston."""
    part = Part("Fuselage/Intake", "cabin_exterior", "Cowl")
    top, low, rows = 0.236, 0.072, []
    for t in [i / 12 for i in range(13)]:
        inner_s, outer_s = 1.744 + (2.225 - 1.744) * t, 1.865 + (2.225 - 1.865) * t
        reach = 0.140 * (1 - t**2.2) + 0.002
        ring = []
        shrink = 0.028 * t
        for dz, share in ((0.0, 0.0), (0.0, 0.5), (0.0, 0.92), (0.06, 1.0), (0.5, 1.0), (0.94, 1.0), (1.0, 0.92), (1.0, 0.5), (1.0, 0.0)):
            z = top - shrink - (top - low - 2 * shrink) * dz
            s = inner_s + (outer_s - inner_s) * share
            ring.append((-(hull_x(s, z) - 0.006 + reach * share), ORIGIN_S - s, z))
        rows.append(ring + ring[:1])
    part.solid(rows, True, ends="Dark")
    face = rows[0]
    normal = unit(cross(tuple(a - b for a, b in zip(face[4], face[0])), (0, 0, 1)))
    normal = normal if normal[1] > 0 else tuple(-c for c in normal)
    grille = Part("Fuselage/IntakeGrille", "cabin_exterior", "Cowl")
    for n in range(9):  # vertical bars
        t = 0.03 + 0.94 * n / 8
        ends = [tuple(a + (b - a) * t + 0.002 * c for a, b, c in zip(face[i], face[j], normal)) for i, j in ((8, 6), (0, 2))]
        grille.box(*ends, 0.007, 0.008, normal)
    return [part, grille]


def wheel(name, role, centre, tyre, axis, rubber="Rubber"):
    """Tyre with a hub disc on each side; `tyre` is outer radius and half width."""
    part, hub = Part(name, role, rubber), Part(name + "Hub", role, "Dark")
    radius, half = tyre
    u = unit(cross(axis, (0, 1, 0)))
    v = cross(axis, u)
    place = lambda r, w, a: tuple(centre[k] + axis[k] * w + r * (u[k] * math.cos(a) + v[k] * math.sin(a)) for k in range(3))
    section = [(radius - 0.95 * half + 0.95 * half * math.cos(g), half * math.sin(g)) for g in (math.pi * (i / 12 * 1.5 - 0.75) for i in range(13))]
    around = [2 * math.pi * (i % 40) / 40 for i in range(41)]
    part.grid([[place(r, w, a) for a in around] for r, w in section + section[:1]], True)
    rim = section[0][0]
    hub.solid([[place(r, w, a) for a in around] for r, w in ((rim * 0.35, -half * 0.8), (rim * 0.5, -half * 0.45), (rim, -half * 0.62), (rim, half * 0.62), (rim * 0.5, half * 0.45), (rim * 0.35, half * 0.8))], True)
    return [part, hub]


def gear():
    """Main legs hung on the fuselage, wheels, leg covers and the fixed tailwheel."""
    out = []
    for side, word in ((1, "Right"), (-1, "Left")):
        at = lambda p: (side * p[0], ORIGIN_S - p[1], p[2])
        leg = Part(f"Gear/{word}Leg", "wing_hardware", "Gear")
        top, axle = at(PIVOT), at(AXLE)
        knee = (axle[0] - side * 0.098, axle[1] + 0.010, axle[2] + 0.030)
        mix = lambda t: tuple(a + (b - a) * t for a, b in zip(top, knee))
        leg.tube([mix(0.0), mix(0.62), mix(0.63), mix(1.0)], [0.050, 0.050, 0.042, 0.042], 20)
        leg.tube([mix(0.97), axle], [0.030, 0.026], 16)
        out += [leg, *wheel(f"Gear/{word}Wheel", "wheel", axle, TYRE, (side * math.cos(CAMBER), 0.0, math.sin(CAMBER)))]
        cover = Part(f"Gear/{word}Cover", "wing_hardware", "SkinLower")
        # the plate lies on the inner side of the leg, with a disc over the wheel cut on a slant: PHOTO low_front, front_gear, port_front_quarter
        down, fore = unit(tuple(b - a for a, b in zip(top, knee))), (0.0, 1.0, 0.0)
        inner = unit(cross(down, fore))
        inner = inner if inner[0] * side < 0 else tuple(-c for c in inner)
        fore = unit(cross(inner, down))
        fore = fore if fore[1] > 0 else tuple(-c for c in fore)
        fore, inner = (tuple(p * math.cos(TOE) + q * math.sin(TOE) * sign for p, q in zip(a, b)) for a, b, sign in ((fore, inner, 1), (inner, fore, -1)))
        away = sub(axle, top)
        deep, ahead = sum(p * q for p, q in zip(away, down)), sum(p * q for p, q in zip(away, fore))
        middle = ahead + 0.040  # the disc sits a little ahead of the axle
        cut = lambda w: deep + 0.07 - 0.15 * (w - ahead)
        # the outline as distance down the leg and distance forward of it
        outline = [(0.10, 0.100), (0.10, -0.140), (0.32, -0.105)]
        for i in range(45):  # from the neck round the back, along the cut and up the front
            a = math.radians(107 + 324 * i / 44)
            w, d = middle + DISC * math.cos(a), deep - DISC * math.sin(a)
            outline.append((min(d, cut(w)), w))
        outline.append((0.35, 0.070))
        rows = [[tuple(top[k] + down[k] * d + fore[k] * w + inner[k] * (0.095 - 0.053 * d + lift) for k in range(3)) for d, w in outline + outline[:1]] for lift in (0.0, 0.008)]  # nearer the leg below: PHOTO front_gear
        cover.solid(rows, side > 0)
        out.append(cover)
    fork = Part("Gear/TailFork", "wing_hardware", "Gear")
    axle = (0.0, ORIGIN_S - TAIL_AXLE[1], TAIL_AXLE[2])
    fork.tube([(0.0, ORIGIN_S - 7.52, 0.22), (0.0, ORIGIN_S - 7.545, 0.075), (-0.07, ORIGIN_S - 7.62, 0.03), (-0.075, axle[1], axle[2]), (0.0, axle[1], axle[2])], [0.034, 0.034, 0.026, 0.020, 0.018], 12)
    return out + [fork, *wheel("Gear/TailWheel", "wheel", axle, TAIL_TYRE, (1.0, 0.0, 0.0))]


def fittings():
    """Aerial mast and pitot tube."""
    mast = Part("Fuselage/Mast", "cabin_exterior", "Skin")
    rows = []
    for t in (0.0, 0.12, 0.5, 1.0):  # PHOTO MASTB, MASTT
        s, z = 4.175 - 0.014 * t, 0.835 + (1.384 - 0.835) * t
        half = 0.052 - 0.036 * min(1.0, t * 1.0) - (0.004 if t > 0.1 else 0)
        rows.append([(0.35 * half * math.sin(a), ORIGIN_S - s + half * math.cos(a), z) for a in (2 * math.pi * (i % 16) / 16 for i in range(17))])
    mast.solid(rows, True)
    from wing import lead, point
    x = 10.95 * 0.3048  # manual and RAE: 10.95 ft to port, 18.35 in ahead of the leading edge
    pitot = Part("Wing/Pitot", "wing_hardware", "Metal")
    foot = point(x, 0.16, -1, -1)
    y = ORIGIN_S - lead(x)
    pitot.tube([(foot[0], foot[1], foot[2] + 0.01), (foot[0], foot[1] + 0.02, foot[2] - 0.05), (foot[0], y - 0.02, foot[2] - 0.055), (foot[0], y + 0.466, foot[2] - 0.055)], [0.011, 0.011, 0.010, 0.007], 10)
    bump = Part("Fuselage/CowlHump", "cabin_exterior", "Cowl")  # PHOTO: hump ahead of the cowl joint, 0.08 m to starboard in four photographs
    from shape import CREST
    rows = []
    for i in range(9):
        t = i / 8
        s, high = 1.62 + 0.25 * t, 0.055 * math.sin(math.pi * t) ** 0.7 if 0 < t < 1 else 0.0
        z = pchip(CREST, s) - 0.012
        rows.append([(0.080 + 0.085 * math.sin(a) * (0.35 + 0.65 * math.sin(math.pi * min(max(t, 0.05), 0.95))), ORIGIN_S - s, z + (high + 0.006) * max(math.cos(a), -0.2)) for a in (2 * math.pi * (k % 16) / 16 for k in range(17))])
    bump.solid(rows)
    return [mast, pitot, bump]


def details():
    """Everything in this module."""
    return [*propeller(), *exhausts(), *intake(), *gear(), *fittings()]
