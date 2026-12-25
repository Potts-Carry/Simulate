"""Propeller, exhausts, intake, landing gear and small fittings of the Bf 109 E-4; names as in shape.py."""
import math

from shape import ORIGIN_S, PROP_S, SPINNER, Part, circle, cross, hull_x, pchip, sub, unit

RADIUS = 1.55  # manual: VDM 9-11081E, 3.10 m
# Blade outline as radius share, chord and thickness share: chord measured in front_gear and 5587, thickness and twist ASSUMED
BLADE = [(0.150, 0.125, 1.0), (0.185, 0.130, 0.85), (0.22, 0.160, 0.55), (0.28, 0.205, 0.33), (0.36, 0.236, 0.23), (0.46, 0.255, 0.160), (0.56, 0.260, 0.125), (0.68, 0.247, 0.100), (0.78, 0.222, 0.085),
         (0.87, 0.183, 0.075), (0.935, 0.137, 0.070), (0.975, 0.086, 0.068), (0.994, 0.038, 0.066), (1.0, 0.008, 0.065)]
PITCH = 2 * math.pi * 0.75 * RADIUS * math.tan(math.radians(24))  # drawn at 24 deg at three quarters of the radius, where the simulator starts to turn the blades
HUB = (0.0, ORIGIN_S - PROP_S, 0.0)
AXLE, PIVOT = (0.953, 1.955, -1.390), (0.606, 2.165, -0.445)  # PHOTO front_gear: leg axis and tyre outline on the planes s = 2.2 to 1.98
CAMBER, TOE = math.radians(4.9), math.radians(-7.5)  # PHOTO front_gear: the wheel leans outward below; the cover's front edge stands outboard
# Hinge of the leg: the one axis that takes the drawn wheel into the photographed well and its cover into the lower skin,
# fitted within 11 mm; it runs just under the wing root, where the parts list (p. 50) draws the pin
HINGE, HINGE_AXIS, SWING = (0.483, ORIGIN_S - 2.165, -0.491), unit((0.2408, 0.9351, 0.2602)), math.radians(81.46)
STATIC, TAIL_STATIC = 0.060, 0.050  # strut stroke at rest: the manual's 224 mm at 4700 kg shared out in proportion; tail ESTIMATE
DISC = 0.315  # radius of the leg cover's wheel disc, PHOTO low_front
TYRE, TAIL_TYRE = (0.325, 0.075), (0.145, 0.055)  # manual 650 x 150 and 290 x 110
TAIL_AXLE = (0.0, 7.75, -0.030)  # PHOTO TW


def shaft_frame(turn):
    """Axes of a rotating part: X along the blade, Y forward along the shaft. The simulator turns a clockwise propeller
    about +Y (since "Turn clockwise propellers the right way"; before it, about -Y)."""
    x = (math.sin(turn), 0.0, math.cos(turn))
    return x, (0.0, 1.0, 0.0), cross(x, (0.0, 1.0, 0.0)), HUB


def propeller():
    """Spinner with its open nose, three blades that turn in pitch, and the disc shown while they are a blur."""
    spinner = Part("Propeller/Spinner", "propeller_spinner", "Spinner")
    rows = [circle(0.10, 0.058), *(circle(s, r) for s, r in SPINNER), circle(0.360, 0.30)]
    spinner.solid(rows, zone=lambda i, j: "Dark" if i == 0 else None, ends="Dark")
    spinner.frame = shaft_frame(math.pi / 2)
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
        for piece in (part, cuff):
            piece.frame, piece.turns = shaft_frame(turn), (1, 0, 0)
        out += [part, cuff]
    # Above 330 rpm the simulator hides the solid blades, and its blur shader draws three blades only on a prim
    # whose path contains "P38". Without this name the propeller would vanish in flight.
    disc = Part("Propeller/DiscAsP38ThreeBlade", "propeller_disc", "Blade")
    around = [2 * math.pi * (k % 96) / 96 for k in range(97)]
    disc.grid([[(r * math.sin(a), HUB[1], r * math.cos(a)) for a in around] for r in (0.0001, RADIUS)], True)
    disc.uv = lambda p: (p[2] / RADIUS, -p[0] / RADIUS)  # the first blade stands up at rest and its angle grows backwards
    return out + [disc]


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


def wheel(name, role, centre, tyre, axis, rubber="Rubber", spokes=0):
    """Tyre with a hub disc on each side; `tyre` is outer radius and half width. `spokes` opens the hub on the side `axis` points to."""
    part, hub = Part(name, role, rubber), Part(name + "Hub", role, "Wheel" if spokes else "Dark")
    radius, half = tyre
    u = unit(cross(axis, (0, 1, 0)))
    v = cross(axis, u)
    place = lambda r, w, a: tuple(centre[k] + axis[k] * w + r * (u[k] * math.cos(a) + v[k] * math.sin(a)) for k in range(3))
    section = [(radius - 0.95 * half + 0.95 * half * math.cos(g), half * math.sin(g)) for g in (math.pi * (i / 12 * 1.5 - 0.75) for i in range(13))]
    around = [2 * math.pi * (i % 40) / 40 for i in range(41)]
    part.grid([[place(r, w, a) for a in around] for r, w in section + section[:1]], True)
    rim = section[0][0]
    outer = ((rim * 0.5, half * 0.45), (rim * 0.35, half * 0.8))
    if spokes:  # PHOTO stbd_low, dg200_snow: rim, boss and six spokes; the depths are ESTIMATED
        outer = ((rim * 0.94, half * 0.66), (rim * 0.90, half * 0.45), (rim * 0.90, -half * 0.25), (rim * 0.28, -half * 0.25), (rim * 0.28, half * 0.52), (rim * 0.24, half * 0.60),
                 (rim * 0.13, half * 0.60), (rim * 0.13, half * 0.30))
        for k in range(spokes):
            a = 2 * math.pi * k / spokes
            wide = tuple(q * math.cos(a) - p * math.sin(a) for p, q in zip(u, v))
            rows = []
            for r, broad, back, front in ((rim * 0.25, 0.010, -half * 0.25, half * 0.42), (rim * 0.92, 0.016, -half * 0.25, half * 0.28)):
                corner = lambda w, side: tuple(c + side * broad * e for c, e in zip(place(r, w, a), wide))
                rows.append([corner(back, -1), corner(back, 1), corner(front, 0.6), corner(front, -0.6), corner(back, -1)])
            hub.solid(rows)
    hub.solid([[place(r, w, a) for a in around] for r, w in ((rim * 0.35, -half * 0.8), (rim * 0.5, -half * 0.45), (rim, -half * 0.62), (rim, half * 0.62), *outer)], True)
    return [part, hub]


def swing(p, angle):
    """Turns a point of the right-hand leg about its hinge."""
    q, (ax, ay, az) = sub(p, HINGE), HINGE_AXIS
    c, s, k = math.cos(angle), math.sin(angle), (q[0] * ax + q[1] * ay + q[2] * az) * (1 - math.cos(angle))
    w = cross(HINGE_AXIS, q)
    return tuple(o + v * c + e * s + a * k for o, v, e, a in zip(HINGE, q, w, HINGE_AXIS))


def stow(p):
    """Where a point of the lowered right-hand leg lies with the gear up."""
    return swing(p, -SWING)


def leg_axes():
    """Top and lower end of the right-hand strut, and the cover's directions down, forward and inward."""
    top, axle = (PIVOT[0], ORIGIN_S - PIVOT[1], PIVOT[2]), (AXLE[0], ORIGIN_S - AXLE[1], AXLE[2])
    knee = (axle[0] - 0.098, axle[1] + 0.010, axle[2] + 0.030)
    down = unit(sub(knee, top))
    inner = unit(cross(down, (0.0, 1.0, 0.0)))
    inner = inner if inner[0] < 0 else tuple(-c for c in inner)
    fore = unit(cross(inner, down))
    fore = fore if fore[1] > 0 else tuple(-c for c in fore)
    fore, inner = (tuple(p * math.cos(TOE) + q * math.sin(TOE) * sign for p, q in zip(a, b)) for a, b, sign in ((fore, inner, 1), (inner, fore, -1)))
    return top, knee, axle, down, fore, inner


def cover_point(d, w, lift):
    """Point of the leg cover `d` down the leg and `w` ahead of it. Stowed, it lies in the wing's lower skin."""
    from wing import skin_z
    top, _, _, down, fore, inner = leg_axes()
    flat = tuple(top[k] + down[k] * d + fore[k] * w + inner[k] * (0.095 - 0.053 * d) for k in range(3))
    x, y, _ = stow(flat)
    return swing((x, y, skin_z(x, ORIGIN_S - y, -1) + lift), SWING)


def cover_outline():
    """Edge of the cover, as distance down the leg and distance ahead of it: PHOTO low_front, front_gear, port_front_quarter."""
    top, _, axle, down, fore, _ = leg_axes()
    away = sub(axle, top)
    deep, ahead = sum(p * q for p, q in zip(away, down)), sum(p * q for p, q in zip(away, fore))
    middle = ahead + 0.040  # the disc sits a little ahead of the axle
    cut = lambda w: deep + 0.07 - 0.15 * (w - ahead)
    outline = [(0.10, 0.100), (0.10, -0.140), (0.32, -0.105)]
    for i in range(45):  # from the neck round the back, along the cut and up the front
        a = math.radians(107 + 324 * i / 44)
        w, d = middle + DISC * math.cos(a), deep - DISC * math.sin(a)
        outline.append((min(d, cut(w)), w))
    return outline + [(0.35, 0.070)]


def cover():
    """Leg cover, a sheet of 8 mm that closes flush with the wing."""
    part, edge, rows = Part("Gear/RightCover", "wing_hardware", "SkinLower"), cover_outline(), []
    low, high = min(d for d, _ in edge), max(d for d, _ in edge)
    for i in range(41):
        d = min(max(low + (high - low) * i / 40, low + 1e-6), high - 1e-4)
        cross_at = [w0 + (w1 - w0) * (d - d0) / (d1 - d0) for (d0, w0), (d1, w1) in zip(edge, edge[1:] + edge[:1]) if (d0 - d) * (d1 - d) < 0]
        a, b = min(cross_at), max(cross_at)
        across = [a + (b - a) * j / 8 for j in range(9)]
        ring = [cover_point(d, w, 0.0) for w in across] + [cover_point(d, w, 0.008) for w in reversed(across)]
        rows.append(ring + ring[:1])
    part.solid(rows)
    return part


def mirrored(part, name):
    """The same part on the port side."""
    out = Part(name, part.role.replace("right", "left"), part.mat)
    flip = lambda p: (-p[0], p[1], p[2])
    out.v, out.t, out.zone = [flip(p) for p in part.v], [t[::-1] for t in part.t], part.zone
    out.joints = [(c.replace("right", "left"), flip(o), (a[0], -a[1], -a[2]), rate, rest, slides) for c, o, a, rate, rest, slides in part.joints]
    if hasattr(part, "frame"):
        x, y, z, o = part.frame
        out.frame = (x[0], -x[1], -x[2]), (-y[0], y[1], y[2]), (-z[0], z[1], z[2]), flip(o)
    return out


def gear():
    """Main legs hung on the fuselage, wheels, leg covers and the fixed tailwheel.

    The photographs show the struts pressed in by the aircraft's weight; the mesh has them out, as in flight, and
    the simulator presses them in again."""
    top, knee, axle, down, _, _ = leg_axes()
    mix = lambda t: tuple(a + (b - a) * t for a, b in zip(top, knee))
    axis = (math.cos(CAMBER), 0.0, math.sin(CAMBER))
    leg, fork = Part("Gear/RightLeg", "wing_hardware", "Gear"), Part("Gear/RightFork", "brake_right", "Metal")
    leg.tube([mix(0.0), mix(0.62), mix(0.63), mix(0.66)], [0.050, 0.050, 0.046, 0.046], 20)
    leg.tube([mix(0.02), tuple(p + (q - p) * 0.85 for p, q in zip(mix(0.02), HINGE))], [0.045, 0.030], 16)  # casting to the hinge pin: parts list p. 50, size ESTIMATE
    out_by = tuple(STATIC * c for c in down)
    fork.tube([mix(0.50), mix(1.0)], [0.038, 0.038], 20)
    fork.tube([mix(0.97), axle], [0.030, 0.026], 16)
    fork.v = [tuple(a + b for a, b in zip(p, out_by)) for p in fork.v]
    hub = tuple(a + b for a, b in zip(axle, out_by))
    wheels = wheel("Gear/RightWheel", "wheel_right", hub, TYRE, axis, spokes=6)
    lift = tuple(-c for c in down)
    z = unit(tuple(a - b * sum(p * q for p, q in zip(lift, axis)) for a, b in zip(lift, axis)))
    for part in (fork, *wheels):  # X on the axle for the spin, Z as near the strut as that allows for its stroke
        part.frame = axis, cross(z, axis), z, hub
    right = [leg, fork, *wheels, cover()]
    for part in right:
        part.joints = [("gear_position_right", HINGE, HINGE_AXIS, SWING, 1.0, False)]
    # Half of each stowed wheel stays in sight, but the simulator does not draw a wheel whose leg is up. It asks the
    # first leg that a part's joints name, so that is the tailwheel's here, which stays down: a joint without travel.
    for part in (fork, *wheels):
        part.joints = [("gear_position_nose", HINGE, HINGE_AXIS, 0.0, 1.0, False), *part.joints]
    out = right + [mirrored(p, p.name.replace("Right", "Left")) for p in right]
    boot, stem = Part("Gear/TailLeg", "cabin_exterior", "Gear"), Part("Gear/TailFork", "nose_fork", "Gear")
    axle = (0.0, ORIGIN_S - TAIL_AXLE[1], TAIL_AXLE[2])
    boot.tube([(0.0, ORIGIN_S - 7.52, 0.22), (0.0, ORIGIN_S - 7.545, 0.075)], [0.034, 0.034], 16)
    stem.tube([(0.0, ORIGIN_S - 7.53, 0.16), (0.0, ORIGIN_S - 7.545, 0.075), (-0.07, ORIGIN_S - 7.62, 0.03), (-0.075, axle[1], axle[2]), (0.0, axle[1], axle[2])], [0.028, 0.028, 0.026, 0.020, 0.018], 12)
    tail = wheel("Gear/TailWheel", "nose_wheel", axle, TAIL_TYRE, (1.0, 0.0, 0.0))
    for part in (stem, *tail):
        part.v = [(p[0], p[1], p[2] - TAIL_STATIC) for p in part.v]
        part.at = (axle[0], axle[1], axle[2] - TAIL_STATIC)
    return out + [boot, stem, *tail]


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
