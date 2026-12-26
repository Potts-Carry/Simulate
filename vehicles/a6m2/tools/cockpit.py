"""Cockpit of the A6M2: lining, panel, sight, guns, stick, rudder bar, consoles, trim wheel and seat.

Instrument positions come from design/cockpit_panel.json, checked on 1942 photographs of this very cockpit. The rest follows genuine cockpits: the Model 21
AI-154 (80-G-22158) for the right side and the stick, the restored Model 52 in Smithsonian photograph SI 2009-12443
for the rest. Sizes and travels marked ESTIMATE were judged by eye; no drawing of the cockpit was found.
"""
import json
import math

import canopy
from details import box, slab, tube, world
from shape import COCKPIT, DESIGN, LENGTH, ORIGIN_S, Part, cockpit_floor, hull_height, hull_ring

PANEL = json.loads((DESIGN / "cockpit_panel.json").read_text(encoding="utf-8"))
UNIT, MIDDLE = PANEL["scale"]["metres_per_unit"], PANEL["centre_line_units"]
CASE = {"large": PANEL["scale"]["large_case_m"], "small": PANEL["scale"]["small_case_m"]}
SHARE = PANEL["scale"]["face_share_of_case"]
PANEL_S, PANEL_Z = 2.66, 0.38  # station and height of the airspeed row, ESTIMATE: puts the sight glass at eye height
EYE = (0.0, 3.25, 0.86)  # ESTIMATE: 0.19 m ahead of the headrest, level with its middle, 0.13 m of head under the hood
FOOTWELL = (2.12, 0.33)  # front end and half width, ESTIMATE
STICK = (0.0, 2.98)
STICK_PITCH, STICK_ROLL, BAR_TURN, LEVER_TURN, TRIM_TURN = (math.radians(d) for d in (15, 15, 15, 50, 270))  # ESTIMATE


def part(name, material="Cockpit", role="cabin_interior", joints=()):
    """A cockpit part."""
    out = Part(f"Cockpit/{name}", role, material)
    out.joints = list(joints)
    return out


def at_panel(u, v):
    """Lateral place and height of a point on the panel."""
    return (u - MIDDLE) * UNIT, PANEL_Z + v * UNIT


def ring(x, z, s, radius, count=32):
    """A circle facing aft, clockwise from the top as the pilot sees it."""
    return [world(x + radius * math.sin(a), s, z + radius * math.cos(a)) for a in (2 * math.pi * (i % count) / count for i in range(count + 1))]


def lathe(piece, x, z, profile):
    """A closed ring of revolution about a fore-and-aft axis from (radius, station) corners."""
    first = len(piece.t)
    piece.grid([ring(x, z, s, r) for r, s in profile + profile[:1]])
    outward(piece, first)


def outward(piece, first):
    """Turns the triangles from `first` on so that the closed body they make faces out."""
    volume = 0.0
    for t in piece.t[first:]:
        a, b, c = (piece.v[i] for i in t)
        volume += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    if volume < 0:
        piece.t[first:] = [t[::-1] for t in piece.t[first:]]


def block(piece, lows, highs):
    """An axis-aligned block with its faces outward."""
    first = len(piece.t)
    box(piece, lows, highs)
    outward(piece, first)


def knob(piece, centre, radius=0.016):
    """A round lever knob."""
    first, (x, s, z) = len(piece.t), centre
    rows = []
    for i in range(9):
        a = math.pi * i / 8
        rows.append([world(x + max(radius * math.sin(a), 1e-4) * math.cos(b), s + max(radius * math.sin(a), 1e-4) * math.sin(b), z + radius * math.cos(a))
                     for b in (2 * math.pi * (j % 12) / 12 for j in range(13))])
    piece.solid(rows)
    outward(piece, first)


def lining():
    """Footwell ahead of the hull opening, with the cased deck above it."""
    out, (front, half) = part("Footwell"), FOOTWELL

    def section(s, gap, half=half):
        low = cockpit_floor()
        across = [half * k / 6 for k in range(-6, 7)]
        top = [world(x, s, hull_height(x, s) - gap) for x in across]
        base = [world(x, s, low) for x in reversed(across)]
        return top + base + top[:1]

    rows = [section(front + (COCKPIT[0] - front) * i / 8, 0.030) for i in range(9)] + [section(COCKPIT[0], 0.0, COCKPIT[2] + 0.015)]
    out.grid(rows, True)
    out.cap(rows[0], False)
    return [out]


def rails():
    """Rail under each hood sill, wall frames and longeron. Sections and spacing ESTIMATE."""
    out = part("SideRails")
    for side in (1, -1):
        sill = lambda s: canopy.point(s, 0.0)[0]
        stations = [2.70 + 0.92 * i / 12 for i in range(13)]
        edge = lambda k, s: [world(side * x, s, z) for x, z in ((sill(s) - 0.045, 0.610), (sill(s) - 0.045, hull_height(sill(s) - 0.045, s) - 0.030))]
        slab(out, [edge(0, s) for s in stations], [[(p[0] + side * 0.028, *p[1:]) for p in edge(0, s)] for s in stations])
        def on_wall(s, z, lift):
            """A point of the hull opening's upper side wall, moved inboard."""
            x, _, top = hull_ring(s / LENGTH)[5]
            foot = COCKPIT[2] + 0.015
            return world(side * (foot + (x - foot) * z / top - lift), s, z)

        strips = [[(s + k, z) for z in (0.0, 0.25, 0.50)] for s in (2.82, 3.04, 3.36, 3.54) for k in (-0.012, 0.012)]
        pairs = [strips[i : i + 2] for i in range(0, len(strips), 2)] + [[[(2.68 + 0.093 * i, z) for i in range(11)] for z in (0.420, 0.445)]]
        for pair in pairs:
            slab(out, *([[on_wall(s, z, lift) for s, z in row] for row in pair] for lift in (0.012, -0.004)))
    return [out]


def panel():
    """Panel plate with its legs, posts beside the compass, and the housing of the two gyro instruments."""
    plate, black = part("Panel"), part("PanelHousings", "Dark")
    span = lambda piece, a, b, s: block(piece, (at_panel(*a)[0], s[0], at_panel(*a)[1]), (at_panel(*b)[0], s[1], at_panel(*b)[1]))
    sheet = (PANEL_S, PANEL_S + 0.003)
    shape = PANEL["outline_units"]
    span(plate, (shape["side"][0], shape["sheet"][0]), (shape["side"][1], shape["sheet"][1]), sheet)
    for a, b in shape["posts"]["spans"]:
        span(plate, (a, shape["sheet"][1]), (b, shape["posts"]["top"]), sheet)
    for a, b in shape["legs"]["spans"]:
        span(plate, (a, shape["legs"]["foot"]), (b, shape["sheet"][0]), sheet)
    gyro, case = PANEL["gyro_housing_units"], PANEL["compass_case_units"]
    span(black, gyro["low"], gyro["high"], (PANEL_S - 0.012, PANEL_S + 0.002))
    span(black, case["low"], case["high"], (PANEL_S + 0.002, PANEL_S + 0.012))
    card = part("CompassCard", "Card")
    span(card, *case["card"], (PANEL_S + 0.010, PANEL_S + 0.014))
    metal, (x, z) = part("DiscUnderCompass", "Metal"), at_panel(*case["disc"]["at"])
    tube(metal, world(x, PANEL_S, z), world(x, PANEL_S + 0.016, z), case["disc"]["radius"] * UNIT, count=24)
    return [plate, black, card, metal]


def dials():
    """Bezels and faces. A face the photographs do not identify stays blank."""
    bezels, blank, out = part("Bezels", "Dark"), part("BlankFaces", "Dark"), []
    for hole in PANEL["holes"]:
        x, z = at_panel(*hole["at_units"])
        case, face = CASE[hole["size"]] / 2, CASE[hole["size"]] / 2 * SHARE
        s = PANEL_S + (0.012 if hole["slot"] == "compass" else 0.003)
        lathe(bezels, x, z, [(face, s), (face, s + 0.007), (case, s + 0.005), (case, s)])
        name = f"{hole['slot']}/{hole['instrument']}" if "instrument" in hole else f"{hole['print']}/print" if "print" in hole else None
        if name:
            out.append(disc(Part(f"Cockpit/Instruments/{name}", "display_surface", "Dark"), x, z, s + 0.0015, face))
        else:
            disc(blank, x, z, s + 0.0015, face)
    return [bezels, blank] + out


def disc(piece, x, z, s, radius):
    """A flat face toward the pilot, with texture coordinates from its upper left corner."""
    base, rim = len(piece.v), ring(x, z, s, radius, 48)[:-1]
    piece.v += [world(x, s, z)] + rim
    piece.t += [(base, base + 1 + (i + 1) % 48, base + 1 + i) for i in range(48)]
    if piece.role == "display_surface":
        piece.uv = [(0.5 + (p[0] - x) / (2 * radius), 0.5 - (p[2] - z) / (2 * radius)) for p in piece.v]
        piece.at = world(x, s, z)
    return piece


def sight():
    """Type 98 reflector sight: body, lamp, leather pad, tilted glass, on a bracket above the gyro housing."""
    body, pad, glass = part("SightBody", "Dark"), part("SightPad", "Leather"), Part("Cockpit/SightGlass", "cabin_glass", "Glass")
    s, z = PANEL_S, PANEL_Z  # sizes ESTIMATE from photo si, where the glass stands 16 units above the airspeed row
    block(body, (-0.030, s - 0.10, z + 0.27), (0.030, s + 0.010, z + 0.41))
    tube(body, world(0, s + 0.010, z + 0.30), world(0, s + 0.030, z + 0.30), 0.024)
    tube(body, world(0, s - 0.05, z + 0.41), world(0, s - 0.05, z + 0.43), 0.026)
    block(pad, (-0.028, s + 0.010, z + 0.335), (0.028, s + 0.045, z + 0.405))
    for x in (-0.034, 0.031):
        block(body, (x, s - 0.075, z + 0.41), (x + 0.003, s - 0.045, z + 0.46))
    first = lambda d: [[world(x, s - 0.10 + 0.07 * k + d, z + 0.42 + 0.09 * k) for x in (-0.031, 0.031)] for k in (0, 1)]
    slab(glass, first(0.0), first(0.003))
    bracket = part("SightBracket")
    for x in (-0.085, 0.075):
        block(bracket, (x, s - 0.02, z + 0.195), (x + 0.010, s, z + 0.33))
    block(bracket, (-0.085, s - 0.02, z + 0.255), (0.085, s, z + 0.268))
    return [body, pad, glass, bracket]


def guns():
    """Breeches of the two 7.7 mm guns over the panel, with charging handles. 4593 had lost both when it was salvaged."""
    out = part("GunBreeches", "Dark")
    for side in (1, -1):
        x = side * 0.205  # place and size from the camera solve of photo si
        pair = lambda a, b: (min(x + a, x + b), max(x + a, x + b))
        lo, hi = pair(-0.044, 0.044)
        block(out, (lo, 2.24, PANEL_Z + 0.075), (hi, PANEL_S + 0.07, PANEL_Z + 0.200))
        lo, hi = pair(-0.030, 0.030)
        block(out, (lo, 2.24, PANEL_Z + 0.200), (hi, PANEL_S + 0.02, PANEL_Z + 0.225))
        inboard = x - side * 0.060
        tube(out, world(inboard, PANEL_S - 0.02, PANEL_Z + 0.10), world(inboard, PANEL_S + 0.03, PANEL_Z + 0.215), 0.006, count=8)
        tube(out, world(inboard, PANEL_S + 0.03, PANEL_Z + 0.205), world(inboard, PANEL_S + 0.035, PANEL_Z + 0.245), 0.013, count=12)
    return [out]


def stick():
    """Plain control column without a trigger (iis-59), on a cross tube."""
    x, s = STICK
    pivot = world(x, s, cockpit_floor() + 0.06)
    moves = [("pitch", pivot, (1, 0, 0), STICK_PITCH, 0.0, False), ("roll", pivot, (0, 1, 0), STICK_ROLL, 0.0, False)]
    column, grip = part("Stick", role="cockpit_control", joints=moves), part("StickGrip", role="cockpit_control", joints=moves)
    bend, top = world(x, s - 0.01, cockpit_floor() + 0.59), world(x, s + 0.02, cockpit_floor() + 0.74)  # length from the camera solve of photo si
    tube(column, pivot, bend, 0.019)
    tube(grip, bend, top, 0.021, 0.018)
    tube(grip, top, world(x, s + 0.022, cockpit_floor() + 0.752), 0.023)
    base = part("StickBase")
    tube(base, world(-0.11, s, cockpit_floor() + 0.06), world(0.11, s, cockpit_floor() + 0.06), 0.022)
    for side in (-0.11, 0.085):
        block(base, (side, s - 0.03, cockpit_floor()), (side + 0.025, s + 0.03, cockpit_floor() + 0.075))
    return [column, grip, base]


def rudder_bar():
    """Pivoted bar with ribbed foot plates."""
    s, z = 2.50, cockpit_floor() + 0.085  # place and spread from the camera solve of photo si
    pivot = world(0, s, z)
    bar = part("RudderBar", role="cockpit_control", joints=[("yaw", pivot, (0, 0, 1), BAR_TURN, 0.0, False)])
    tube(bar, world(-0.26, s, z), world(0.26, s, z), 0.016)
    for side in (-1, 1):
        a, b = sorted((side * 0.145, side * 0.270))
        face = lambda d: [[world(x, s + 0.02 - 0.05 * k + d, z - 0.03 + 0.17 * k) for x in (a, b)] for k in (0, 1)]
        slab(bar, face(0.0), face(0.006))
        for k in range(7):  # ribs
            t = 0.45 + 0.08 * k
            tube(bar, world(a, s + 0.027 - 0.05 * t, z - 0.03 + 0.17 * t), world(b, s + 0.027 - 0.05 * t, z - 0.03 + 0.17 * t), 0.003, count=6)
    post = part("RudderPost")
    tube(post, world(0, s, cockpit_floor()), world(0, s, z + 0.02), 0.028)
    return [bar, post]


def lever(name, channel, x, s, z, length, material, rest=0.0):
    """A quadrant lever that moves forward with its command."""
    pivot = world(x, s, z)
    moves = [(channel, pivot, (-1, 0, 0), LEVER_TURN, rest, False)] if channel else []
    role = "cockpit_control" if channel else "cabin_interior"
    lean = lambda r: world(x, s + r * math.sin(LEVER_TURN / 2), z + r * math.cos(LEVER_TURN / 2))
    arm, end = part(name, "Metal", role, moves), part(name + "Knob", material, role, moves)
    tube(arm, pivot, lean(length), 0.006, count=8)
    tip = lean(length)
    knob(end, (tip[0], ORIGIN_S - tip[1], tip[2]))
    return [arm, end]


def left_side():
    """Throttle quadrant, switch box, console with two blank gauges, trim wheel, fuel levers."""
    x = -COCKPIT[2]
    frame, dark = part("LeftConsole"), part("SwitchBox", "Dark")
    block(frame, (x, 2.70, 0.06), (x + 0.105, 3.46, 0.075))  # console top: photo si
    block(frame, (x + 0.100, 2.70, cockpit_floor()), (x + 0.105, 3.46, 0.06))
    block(frame, (x, 2.78, 0.33), (x + 0.075, 3.00, 0.36))  # quadrant
    block(dark, (x, 2.76, 0.13), (x + 0.065, 3.06, 0.27))
    for i in range(8):
        tube(dark, world(x + 0.065, 2.80 + 0.032 * i, 0.235), world(x + 0.080, 2.80 + 0.032 * i, 0.240), 0.004, count=8)
    out = [frame, dark]
    # iis-59: throttle outboard to inboard and below, supercharger, then propeller; mixture apart, higher and forward
    out += lever("Throttle", "throttle_0", x + 0.045, 2.92, 0.34, 0.15, "Dark")
    out += lever("Propeller", "propeller_0", x + 0.085, 2.90, 0.31, 0.10, "Red")
    out += lever("Mixture", "mixture_0", x + 0.030, 2.80, 0.40, 0.09, "Red")
    out += lever("Supercharger", None, x + 0.065, 2.96, 0.31, 0.09, "Red")
    face = part("ConsoleGauges", "Dark")
    for s in (2.80, 2.93):  # gauges on the console top; quantity not established
        rim = [world(x + 0.053 + 0.040 * math.sin(a), s + 0.040 * math.cos(a), 0.075) for a in (2 * math.pi * (i % 24) / 24 for i in range(25))]
        first = len(face.t)
        face.solid([rim, [(p[0], p[1], p[2] + 0.008) for p in rim]])
        outward(face, first)
    wheel = part("TrimWheel", "Dark", "cockpit_control", [("trim_elevator", world(x + 0.05, 3.30, 0.15), (-1, 0, 0), TRIM_TURN, 0.0, False)])
    rows = []
    for i in range(33):
        a = 2 * math.pi * (i % 32) / 32
        rows.append([world(x + 0.05 + 0.011 * math.cos(b), 3.30 + (0.085 + 0.011 * math.sin(b)) * math.sin(a), 0.15 + (0.085 + 0.011 * math.sin(b)) * math.cos(a))
                     for b in (2 * math.pi * (j % 10) / 10 for j in range(11))])
    wheel.grid(rows)
    outward(wheel, 0)
    for k in range(3):
        a = 2 * math.pi * k / 3
        tube(wheel, world(x + 0.05, 3.30, 0.15), world(x + 0.05, 3.30 + 0.08 * math.sin(a), 0.15 + 0.08 * math.cos(a)), 0.006, count=8)
    out += [face, wheel]
    for i in range(3):  # selector levers behind the gauges, purpose not established
        out += lever(f"ConsoleLever{i + 1}", None, x + 0.030 + 0.028 * i, 3.12, 0.075, 0.075, "Red")
    return out


def right_side():
    """Radio boxes, control box, air vent and the hand lever beside the seat, as in AI-154 (80-G-22158)."""
    x = COCKPIT[2]
    boxes, metal, green = part("RadioBoxes", "Dark"), part("RightMetal", "Metal"), part("RightSide")
    block(boxes, (x - 0.09, 2.78, 0.02), (x, 2.99, 0.19))
    block(boxes, (x - 0.09, 3.06, 0.02), (x, 3.27, 0.21))
    block(boxes, (x - 0.08, 3.00, 0.25), (x, 3.13, 0.37))
    tube(metal, world(x - 0.02, 2.84, 0.30), world(x - 0.10, 2.90, 0.285), 0.030)  # vent
    tube(metal, world(x - 0.005, 3.20, 0.40), world(x - 0.055, 3.20, 0.40), 0.045, count=20)  # Fairchild control crank
    tube(metal, world(x - 0.055, 3.20, 0.40), world(x - 0.055, 3.20, 0.32), 0.009, count=8)
    block(green, (x - 0.09, 2.78, 0.00), (x, 3.30, 0.02))
    tube(boxes, world(x - 0.105, 3.12, -0.02), world(x - 0.105, 3.24, -0.02), 0.012)
    tube(boxes, world(x - 0.105, 3.08, -0.02), world(x - 0.105, 3.12, -0.02), 0.019)
    return [boxes, metal, green]


def seat():
    """Sheet metal bucket with lightening holes left out. Pan height sets the eye 0.78 m above it, ESTIMATE."""
    out, half, pan = part("Seat"), 0.205, EYE[2] - 0.78
    path = ((2.98, pan + 0.035), (3.02, pan + 0.005), (3.12, pan - 0.012), (3.32, pan), (3.385, pan + 0.03), (3.42, pan + 0.12), (3.455, pan + 0.33), (3.475, pan + 0.55))
    across = [-1, -0.97, -0.9, -0.6, 0, 0.6, 0.9, 0.97, 1]
    rise = lambda k: 0.13 * max(0.0, (abs(k) - 0.9) / 0.1)

    def grid(d):
        rows = []
        for i, (s, z) in enumerate(path):
            a, b = path[max(i - 1, 0)], path[min(i + 1, len(path) - 1)]
            size = math.hypot(b[0] - a[0], b[1] - a[1])
            n = (-(b[1] - a[1]) / size, (b[0] - a[0]) / size)  # toward the pilot
            rows.append([world(half * k + (0.004 if k < 0 else -0.004) * (d > 0) * (abs(k) > 0.9), s + n[0] * (rise(k) * (0.5 if i < 5 else 0.7) + d), z + n[1] * (rise(k) + d)) for k in across])
        return rows

    slab(out, grid(0.0), grid(0.004))
    for x in (-half + 0.02, half - 0.02):
        tube(out, world(x, 3.10, cockpit_floor()), world(x, 3.12, pan - 0.01), 0.012)
        tube(out, world(x, 3.36, cockpit_floor()), world(x, 3.35, pan), 0.012)
    return [out]


def build():
    """Every cockpit part."""
    return lining() + rails() + panel() + dials() + sight() + guns() + stick() + rudder_bar() + left_side() + right_side() + seat()
