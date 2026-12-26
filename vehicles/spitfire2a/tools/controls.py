"""Controls and furniture of the cockpit: spade-grip column, pedals, levers, wheels, seat and frames.

Which side each item sits on: A.P. 1565B Figures 1 and 2. The column's place and the height of its grip are read from
k02. Shapes follow x01 and x02, a Mk IX with the same column, pedals and undercarriage selector; sizes are ESTIMATES.
"""
import math

from cockpit import EYE, FLOOR, block, boss, circle, hoop, knob, part, tube, wall
from shape import SILL, lerp, orient, spread, world

STICK_S, HINGE_Z, GRIP_Z = 3.49, 0.040, 0.155  # k02 shows 3.43 with the elevator hanging down; upright is ESTIMATE
FOOT_Z = -0.47
PITCH, ROLL, PEDAL, THROTTLE = (math.radians(d) for d in (14, 25, 0, 55))  # ESTIMATE
PEDAL_TRAVEL = 0.07


def column():
    """Column that rocks fore and aft as a whole; the spade above its joint turns sideways, as on every Spitfire."""
    foot = world(0, STICK_S + 0.02, FOOT_Z)
    pitch = ("pitch", foot, (1, 0, 0), PITCH, 0.0, False)
    roll = ("roll", world(0, STICK_S, HINGE_Z), (0, 1, 0), ROLL, 0.0, False)
    lower, cables = part("Column", "Metal", "cockpit_control", [pitch]), part("ColumnCables", "Rubber", "cockpit_control", [pitch])
    first = len(lower.t)
    side = lambda s, z, half, deep: [world(x, s + d, z) for x, d in ((-half, -deep), (half, -deep), (half, deep), (-half, deep), (-half, -deep))]
    lower.solid([side(STICK_S + 0.02, FOOT_Z, 0.030, 0.022), side(STICK_S + 0.012, -0.22, 0.040, 0.022), side(STICK_S, HINGE_Z - 0.03, 0.022, 0.018), side(STICK_S, HINGE_Z + 0.01, 0.020, 0.016)])
    orient(lower, first)
    for x in (-0.014, 0.014):
        tube(cables, [world(x * 0.7, STICK_S + 0.026, HINGE_Z - 0.02), world(x, STICK_S + 0.040, -0.10), world(x * 1.5, STICK_S + 0.045, -0.26), world(x, STICK_S + 0.046, -0.44)], [0.006] * 4, 8)
    spade, metal, button = (part(n, m, "cockpit_control", [pitch, roll]) for n, m in (("SpadeGrip", "Rubber"), ("SpadeStem", "Metal"), ("FiringButton", "Brass")))
    middle, top = world(0, STICK_S, GRIP_Z), GRIP_Z + 0.062
    hoop(spade, middle, (1, 0, 0), (0, 0, 1), 0.054, 0.060, 0.0125)
    tube(metal, [world(0, STICK_S, HINGE_Z - 0.005), world(0, STICK_S, GRIP_Z - 0.056)], [0.017, 0.015], 14)
    boss(metal, 0, HINGE_Z, STICK_S - 0.022, 0.018, 0.044, 1.0)
    boss(button, -0.030, top - 0.012, STICK_S + 0.004, 0.019, 0.016, 1.0)  # single milled button of the IIa, upper left as in k02
    boss(button, -0.030, top - 0.012, STICK_S + 0.018, 0.010, 0.007, 1.0)
    tube(metal, [world(-0.026, STICK_S + 0.020, top - 0.030), world(-0.034, STICK_S + 0.030, GRIP_Z), world(-0.020, STICK_S + 0.026, GRIP_Z - 0.046)], [0.004, 0.005, 0.004], 8)  # wheel brake lever
    return [lower, cables, spade, metal, button]


def pedals():
    """Two-step pedals that slide fore and aft against each other on their bar."""
    out = []
    for side, name in ((-1, "Left"), (1, "Right")):
        piece = part(f"Pedal{name}", "Metal", "cockpit_control", [("yaw", (0, 0, 0), (0, side, 0), PEDAL_TRAVEL, 0.0, True)])
        x = side * 0.150
        for z in (-0.30, -0.18):  # lower and upper step, each a ribbed tread
            for k in range(6):
                a = math.radians(-50 + 28 * k)
                tube(piece, [world(x - 0.055, 2.80 + 0.026 * math.cos(a), z + 0.026 * math.sin(a)), world(x + 0.055, 2.80 + 0.026 * math.cos(a), z + 0.026 * math.sin(a))], [0.0075, 0.0075], 8)
        for edge in (-0.060, 0.060):
            tube(piece, [world(x + edge, 2.80, -0.335), world(x + edge, 2.80, -0.145)], [0.007, 0.007], 8)
        tube(piece, [world(x, 2.79, -0.335), world(x, 2.78, -0.40)], [0.013, 0.013], 10)
        out.append(piece)
    bar = part("PedalBar", "Metal")
    tube(bar, [world(-0.23, 2.77, -0.41), world(0.23, 2.77, -0.41)], [0.016, 0.016], 12)
    boards = part("HeelBoards", "Bare")
    for side in (-1, 1):
        block(boards, (side * 0.105, 2.70, -0.490), (side * 0.195, 3.62, -0.480))
        for edge in (0.105, 0.187):
            block(boards, (side * edge, 2.70, -0.500), (side * (edge + 0.008), 3.62, -0.468))
    shaft = part("ControlShaft")
    tube(shaft, [world(0, 3.51, FOOT_Z - 0.01), world(0, 4.13, FOOT_Z - 0.01)], [0.025, 0.025], 14)
    tube(shaft, [world(-0.09, 3.51, FOOT_Z), world(0.09, 3.51, FOOT_Z)], [0.020, 0.020], 14)
    return out + [bar, boards, shaft]


def lever(name, channel, pivot, length, colour, travel, start, knob_radius=0.014, axis=(-1, 0, 0), rest=0.0):
    """A lever turning about a cross axis; `start` is its lean aft from upright, in radians."""
    joint = [(channel, pivot, axis, travel, rest, False)]
    arm, end = part(name, "Metal", "cockpit_control", joint), part(name + "Knob", colour, "cockpit_control", joint)
    tip = (pivot[0], pivot[1] - length * math.sin(start), pivot[2] + length * math.cos(start))
    tube(arm, [pivot, tip], [0.006, 0.0045], 8)
    knob(end, tip, knob_radius)
    return [arm, end]


def left_side():
    """Throttle quadrant, trim wheels, radiator flap lever, map case and wireless controller, port side."""
    x = -wall(3.42, 0.10)
    box = part("ThrottleQuadrant", "Dark")
    first = len(box.t)
    arc = [(3.42 + 0.085 * math.cos(a), 0.045 + 0.085 * math.sin(a)) for a in spread(0, math.pi, 0.25)]
    outline = [(s, z) for s, z in arc] + [(3.335, 0.015), (3.505, 0.015), arc[0]]
    box.solid([[world(x - 0.02, s, z) for s, z in outline], [world(x + 0.028, s, z) for s, z in outline]])
    orient(box, first)
    out = [box]
    out += lever("Throttle", "throttle_0", world(x + 0.036, 3.42, 0.045), 0.150, "Dark", THROTTLE, THROTTLE / 2, 0.018)
    out += lever("Mixture", "mixture_0", world(x + 0.016, 3.42, 0.045), 0.120, "Dark", -THROTTLE, -THROTTLE / 2 + 0.1)  # forward is weak, back is rich, A.P. 1565B
    out += lever("AirscrewLever", "propeller_0", world(x + 0.050, 3.42, 0.030), 0.105, "Dark", THROTTLE, THROTTLE / 2, 0.012)
    out += lever("RadiatorLever", "door_1", world(-wall(3.62, -0.20) + 0.030, 3.62, -0.300), 0.300, "Dark", math.radians(40), math.radians(20), 0.016)
    for name, channel, s, z, radius in (("ElevatorTrimWheel", "trim_elevator", 3.62, -0.085, 0.066), ("RudderTrimWheel", "trim_rudder", 3.80, -0.180, 0.036)):
        wx = -wall(s, z) + 0.035
        centre = world(wx, s, z)
        wheel = part(name, "Dark", "cockpit_control", [(channel, centre, (-1, 0, 0), math.radians(270), 0.0, False)])
        hoop(wheel, centre, (0, 1, 0), (0, 0, 1), radius, radius, 0.009)
        for k in range(3):
            a = math.pi * k / 3 + 0.3
            reach = (0, radius * math.cos(a), radius * math.sin(a))
            tube(wheel, [tuple(c - r for c, r in zip(centre, reach)), tuple(c + r for c, r in zip(centre, reach))], [0.005, 0.005], 8)
        tube(wheel, [world(wx - 0.045, s, z), world(wx + 0.008, s, z)], [0.012, 0.012], 12)
        out.append(wheel)
    case, dark = part("MapCase"), part("PortFittings", "Dark")
    block(case, (-wall(3.72, -0.35) - 0.010, 3.58, -0.40), (-wall(3.72, -0.35) + 0.045, 3.86, -0.23))
    block(dark, (-wall(3.60, 0.22) - 0.010, 3.55, 0.175), (-wall(3.60, 0.22) + 0.035, 3.64, 0.255))  # wireless controller, item 19
    block(dark, (-wall(3.70, -0.18) - 0.008, 3.70, -0.200), (-wall(3.70, -0.18) + 0.022, 3.735, -0.160))  # pressure head heater switch, item 4
    return out + [case, dark]


def undercarriage():
    """Selector drum with its long lever and the emergency lever, starboard side, as in x01."""
    s, z = 3.44, -0.135
    x = wall(s, z) - 0.075
    drum, mark = part("UndercarriageSelector", "Dark"), part("SelectorMarks", "Lume")
    first = len(drum.t)
    turn = lambda px, r: [world(px, s + r * math.cos(a), z + r * math.sin(a)) for a in (2 * math.pi * (i % 28) / 28 for i in range(29))]
    drum.solid([turn(x, 0.070), turn(x, 0.074), turn(x + 0.095, 0.074)])
    orient(drum, first)
    block(drum, (x + 0.020, s - 0.14, z - 0.07), (x + 0.090, s + 0.02, z + 0.02))
    for dz in (0.040, -0.044):
        block(mark, (x - 0.0008, s - 0.018, z + dz), (x + 0.001, s + 0.018, z + dz + 0.006))
    out = [drum, mark]
    # lever hangs aft and down when the wheels are down, and swings forward to raise them
    pivot = world(x + 0.055, s, z)
    joint = [("gear_lever", pivot, (1, 0, 0), math.radians(110), 1.0, False)]
    arm, grip = part("UndercarriageLever", "Metal", "cockpit_control", joint), part("UndercarriageGrip", "Dark", "cockpit_control", joint)
    tube(arm, [world(x + 0.050, s + 0.05, z - 0.05), world(x + 0.030, s + 0.155, z - 0.125)], [0.008, 0.006], 8)
    tube(grip, [world(x + 0.010, s + 0.158, z - 0.128), world(x + 0.060, s + 0.158, z - 0.128)], [0.013, 0.013], 12)
    out += [arm, grip]
    red = part("EmergencyLever", "Red")
    tube(red, [world(x + 0.055, 3.60, -0.33), world(x + 0.045, 3.72, -0.28)], [0.007, 0.007], 8)
    knob(red, world(x + 0.045, 3.72, -0.28), 0.013)
    return out + [red]


def right_side():
    """Primer, signal box, oxygen socket, contactor and seat lever, starboard side; fuel cocks under the panel."""
    metal, dark, brass = part("StarboardFittings", "Metal"), part("StarboardBoxes", "Dark"), part("Primer", "Brass")
    boss(brass, 0.236, -0.095, 3.27, 0.022, 0.055, 1.0)
    boss(brass, 0.236, -0.095, 3.325, 0.028, 0.014, 1.0)
    inner = lambda s, z: wall(s, z)
    block(dark, (inner(3.50, 0.20) - 0.045, 3.45, 0.150), (inner(3.50, 0.20) + 0.010, 3.56, 0.235))  # signal switch box, item 64
    boss(dark, inner(3.50, 0.20) - 0.030, 0.140, 3.555, 0.010, 0.030)
    block(dark, (inner(3.75, 0.12) - 0.035, 3.72, 0.080), (inner(3.75, 0.12) + 0.010, 3.82, 0.160))  # wireless contactor, item 66
    tube(metal, [world(inner(3.42, 0.05) - 0.002, 3.30, 0.02), world(inner(3.42, 0.05) - 0.004, 3.42, 0.055), world(inner(3.62, 0.03) - 0.004, 3.62, 0.030), world(inner(3.95, 0.0) - 0.004, 3.95, 0.0)], [0.006] * 4, 8)
    tube(metal, [world(inner(3.66, 0.0) - 0.004, 3.60, 0.080), world(inner(3.66, 0.0) - 0.020, 3.60, 0.080)], [0.013, 0.013], 12)  # oxygen socket, item 65
    cocks = part("FuelCocks", "Dark")
    for x in (0.055, 0.105):
        block(cocks, (x - 0.017, 3.292, -0.105), (x + 0.017, 3.300, -0.040))
        boss(cocks, x, -0.080, 3.300, 0.009, 0.012)
        tube(cocks, [world(x, 3.312, -0.080), world(x, 3.318, -0.045)], [0.0045, 0.006], 8)
    return [metal, dark, brass, cocks]


def seat():
    """Moulded bucket seat of brown plastic with its height lever, harness and the frame behind it (x01, k01)."""
    pan, straps, half = part("Seat", "SeatBrown"), part("Harness", "Webbing"), 0.200
    low = EYE[2] - 0.80  # eye height over the pan with a seat-type parachute, ESTIMATE
    path = ((3.72, low + 0.030), (3.76, low + 0.012), (3.86, low - 0.004), (4.00, low), (4.055, low + 0.035), (4.09, low + 0.12), (4.135, low + 0.32), (4.170, low + 0.50))
    walls_ = (0.10, 0.12, 0.14, 0.15, 0.13, 0.09, 0.05, 0.03)
    rows = []
    for i, (s, z) in enumerate(path):
        (a, c), (b, d) = path[max(i - 1, 0)], path[min(i + 1, len(path) - 1)]
        size = math.hypot(b - a, d - c)
        n = (-(d - c) / size, (b - a) / size)  # toward the pilot
        wide = half * (1.0 if i < 5 else 1.0 - 0.05 * (i - 4))
        put = lambda x, k: world(x, s + n[0] * k, z + n[1] * k)
        rim = walls_[i]
        inside = [put(-wide, rim), put(-wide, 0.035), put(-wide + 0.035, 0.0), put(0.0, 0.0), put(wide - 0.035, 0.0), put(wide, 0.035), put(wide, rim)]
        behind = [put(wide + 0.004, rim), put(wide + 0.004, 0.033), put(wide - 0.033, -0.004), put(0.0, -0.004), put(-wide + 0.033, -0.004), put(-wide - 0.004, 0.033), put(-wide - 0.004, rim)]
        rows.append(inside + behind + inside[:1])
    pan.grid(rows)
    last = len(pan.v) - len(rows[0])
    for base, flip in ((0, False), (last, True)):  # strips, since a fan would fill the bucket
        for j in range(6):
            quad = [(base + j, base + j + 1, base + 13 - j), (base + j + 1, base + 12 - j, base + 13 - j)]
            pan.t += [t[::-1] for t in quad] if flip else quad
    orient(pan)

    def strap(points):
        """A flat belt 45 mm wide along (x, s, z) points."""
        first, rows_ = len(straps.t), []
        for i, p in enumerate(points):
            a, b = points[max(i - 1, 0)], points[min(i + 1, len(points) - 1)]
            ds, dz = b[1] - a[1], b[2] - a[2]
            size = math.hypot(ds, dz) or 1.0
            up = (-dz / size * 0.003, ds / size * 0.003)
            quad = [world(p[0] + w, p[1] + up[0] * k, p[2] + up[1] * k) for w, k in ((-0.0225, 0), (0.0225, 0), (0.0225, 1), (-0.0225, 1))]
            rows_.append(quad + quad[:1])
        straps.solid(rows_)
        orient(straps, first)

    for side in (-1, 1):
        strap([(side * 0.075, 4.150, low + 0.52), (side * 0.070, 4.118, low + 0.34), (side * 0.068, 4.070, low + 0.12), (side * 0.060, 4.030, low + 0.04), (side * 0.050, 3.900, low + 0.010)])
        strap([(side * 0.160, 4.020, low + 0.040), (side * 0.120, 3.960, low + 0.014), (side * 0.070, 3.880, low + 0.014)])
    frame, arm = part("SeatFrame"), part("SeatLever", "Dark")
    for side in (-1, 1):
        tube(frame, [world(side * 0.17, 4.10, -0.53), world(side * 0.17, 4.215, 0.16)], [0.012, 0.012], 10)
        tube(frame, [world(side * 0.17, 4.12, -0.40), world(side * 0.17, 3.78, low - 0.03)], [0.010, 0.010], 10)
    tube(arm, [world(0.235, 3.98, -0.33), world(0.240, 3.84, -0.14)], [0.010, 0.012], 10)
    return [pan, straps, frame, arm]


def frames():
    """Hoops and stringers on the side walls, in the places x01 shows between the panel and the seat; section ESTIMATE."""
    out = part("WallFrames")
    on = lambda side, s, z, d=0.0: world(side * (wall(s, z) - 0.004 - d), s, z)
    for side in (-1, 1):
        for s in (3.52, 3.80, 4.06):
            top = lerp(SILL, s) - 0.012
            run = spread(max(lerp(FLOOR, s) + 0.06, -0.50), top, 0.11)
            for a, b in zip(run, run[1:]):
                first = len(out.t)
                ring = lambda z: [on(side, s + ds, z, d - (0.022 if z == top else 0.0)) for ds, d in ((-0.011, -0.010), (0.011, -0.010), (0.011, 0.010), (-0.011, 0.010), (-0.011, -0.010))]
                out.solid([ring(a), ring(b)])
                orient(out, first)
        for z in (-0.02, 0.17):
            run = spread(3.32, 4.12, 0.16)
            for a, b in zip(run, run[1:]):
                first = len(out.t)
                ring = lambda s: [on(side, s, z + dz, d) for dz, d in ((-0.008, -0.010), (0.008, -0.010), (0.008, 0.006), (-0.008, 0.006), (-0.008, -0.010))]
                out.solid([ring(a), ring(b)])
                orient(out, first)
    tank = part("TankBulkhead")  # the lower tank fills the hull ahead of the panel; the legs pass under it
    block(tank, (-0.33, 2.60, -0.055), (0.33, 3.24, 0.20))
    return [out, tank]


def flap_lever():
    """Two-position flap control at the panel's upper left, item 25."""
    from cockpit import FACE_S, PANEL, place

    x, z = place(PANEL["knobs_px"]["flap_lever"])
    base = part("FlapControl", "Dark")
    block(base, (x - 0.018, FACE_S - 0.001, z - 0.018), (x + 0.018, FACE_S + 0.014, z + 0.014))
    pivot = world(x, FACE_S + 0.018, z)
    move = [("flap_handle", pivot, (1, 0, 0), math.radians(100), 0.0, False)]
    arm = part("FlapLever", "Metal", "cockpit_control", move)
    first = len(arm.t)
    arm.solid([[world(x + w, FACE_S + 0.016 + d, z + h) for w, d in ((-r, 0), (r, 0), (r, 0.004), (-r, 0.004), (-r, 0))] for h, r in ((-0.006, 0.006), (0.022, 0.006), (0.034, 0.016), (0.048, 0.012))])
    orient(arm, first)
    return [base, arm]


def build():
    """Every control and the furniture."""
    return column() + pedals() + left_side() + undercarriage() + right_side() + flap_lever() + seat() + frames()
