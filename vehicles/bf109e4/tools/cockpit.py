"""Cockpit of the Bf 109 E-4: tub, both instrument panels, sight, stick, pedals, levers and seat.

Panel places come from design/cockpit_panel.json. The rest follows the parts list (plates 109.12 and 109.14: stepped
floor, sloping rear wall, seat, harness, twin handwheels), the manual's Abb. 26 and the RAE photograph of W.Nr 1304.
No drawing of the cockpit gives sizes: those marked ESTIMATE were judged by eye.
"""
import json
import math
import pathlib

import shape
from instrument_pack import height
from shape import DECK, ORIGIN_S, SILL, Part, lerp  # shape.py loads this module midway, so its later names are taken when used

PANEL = json.loads((pathlib.Path(__file__).resolve().parents[1] / "design" / "cockpit_panel.json").read_text(encoding="utf-8"))
SCALE = PANEL["scale"]
CASE = {"large": SCALE["large_case_m"], "small": SCALE["small_case_m"], "clock": SCALE["clock_case_m"]}
PANEL_S, PANEL_Z = 2.785, 0.392  # station of the panel face and height of the airspeed row: the panel's top meets the screen's foot, ESTIMATE
EYE = (0.0, 3.43, 0.700)  # ESTIMATE: 0.13 m under the hood's top frame, clear of the head armour
TUB = (2.72, 3.79)  # opening under the hood
FOOTWELL, ROOF = 2.33, 0.40  # front end just behind the firewall, and height of the lintel under the gun cowl, ESTIMATE
# Floor: low ahead of the main spar, a step up to the pan over the tank, then the rear wall (plate 109.12). Heights ESTIMATE
FLOOR = [(2.33, -0.330), (2.965, -0.330), (2.985, -0.180), (3.44, -0.165), (3.47, -0.130), (3.76, 0.385), (3.79, 0.395)]
WELL, WING_TOP = 0.285, -0.165  # half width of the footwell between the wing roots, and the shelf over them, ESTIMATE
GAP = 0.028  # frames and lining between the skin and the inner wall, ESTIMATE
STICK_S = 3.06
STICK_PITCH, STICK_ROLL, PEDAL, LEVER, WHEEL = (math.radians(d) for d in (16, 16, 14, 50, 270))  # ESTIMATE


def at(x, s, z):
    """Model point from the offset to the right, the station and the height."""
    return (x, ORIGIN_S - s, z)


def tub_half(s, sill_x):
    """Inner outline from the middle of the floor to the hull's edge: one point for each deck column."""
    low = lerp(FLOOR, s)
    wall = lambda z: max(0.05, shape.hull_x(s, z) - GAP)
    if low < WING_TOP:  # the wing roots reach into the hull here, so the footwell stands between them
        rows, shoulder = [(0.0, low), (WELL / 2, low), (WELL, low), (WELL, WING_TOP)], WING_TOP
    else:
        corner = min(wall(low + 0.05), wall(low))
        rows, shoulder = [(0.0, low), (corner * 0.45, low), (corner * 0.90, low), (corner, low + 0.03)], low + 0.03
    rows += [(wall(z), z) for z in (shoulder + (SILL - 0.004 - shoulder) * k for k in (0.02, 0.33, 0.67))]
    rows.append((sill_x - GAP, SILL - 0.004))
    return rows[:DECK] + [(sill_x, SILL)]


def tub_ring(s, sill_x):
    """The same outline from the left edge to the right edge, as model points."""
    half = tub_half(s, sill_x)
    return [at(-x, s, z) for x, z in half[::-1]] + [at(x, s, z) for x, z in half[1:]]


def footwell(outer, inner):
    """Rows that carry the skin from the cowl's rear edge under the lintel, round the footwell and back to the tub's first ring."""
    front, inner = ORIGIN_S - inner[1][1], [outer[0]] + inner[1:-1] + [outer[-1]]  # the hull joins its edges at the first ring
    at_station = lambda s, ring: [(p[0], ORIGIN_S - s, p[2]) for p in ring] if s != front else ring
    wide = inner[-2][0]  # the skin leans in above the shoulder, so the lintel is no wider than the sill
    roof = [(max(-wide, min(wide, p[0])), p[1], ROOF) if 0 < k < len(inner) - 1 else p for k, p in enumerate(inner)]
    narrow = lambda ring: [(p[0] * 0.88, p[1], p[2]) if k in (0, len(ring) - 1) else p for k, p in enumerate(ring)]  # the edge stays under the skin
    steps = [FOOTWELL + (front - FOOTWELL) * k / 5 for k in range(5)]  # out and back at the same stations, so that the edges meet
    return [outer, roof] + [at_station(s, narrow(roof)) for s in steps[::-1]] + [at_station(s, narrow(inner)) for s in steps] + [inner]


def part(name, material="Interior", role="cabin_interior", joints=()):
    """A cockpit part."""
    out = Part(f"Cockpit/{name}", role, material)
    out.joints = list(joints)
    return out


def place(px):
    """Offset and height on the panel plane of a plate pixel."""
    x, y = px
    return (x - PANEL["centre_line_px"]["lower" if y > 1000 else "upper"]) * SCALE["metres_per_px"], PANEL_Z + height(y)


def block(piece, lows, highs):
    """Axis-aligned block between two (x, s, z) corners."""
    (a, c, e), (b, d, f) = [min(p) for p in zip(lows, highs)], [max(p) for p in zip(lows, highs)]
    ring = lambda s: [at(x, s, z) for x, z in ((a, e), (a, f), (b, f), (b, e), (a, e))]
    piece.solid([ring(c), ring(d)])


def circle(x, z, s, radius, count=40):
    """Ring facing aft."""
    return [at(x + radius * math.sin(a), s, z + radius * math.cos(a)) for a in (2 * math.pi * (i % count) / count for i in range(count + 1))]


def outward(piece, first):
    """Turns the triangles from `first` on so that their closed body faces out."""
    volume = 0.0
    for t in piece.t[first:]:
        a, b, c = (piece.v[i] for i in t)
        volume += a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])
    if volume < 0:
        piece.t[first:] = [t[::-1] for t in piece.t[first:]]


def knob(piece, centre, radius=0.016):
    """A round knob at a model point."""
    x, y, z = centre
    first, rows = len(piece.t), []
    for i in range(9):
        a = math.pi * i / 8
        r = max(radius * math.sin(a), 1e-4)
        rows.append([(x + r * math.cos(b), y + r * math.sin(b), z + radius * math.cos(a)) for b in (2 * math.pi * (j % 12) / 12 for j in range(13))])
    piece.solid(rows)
    outward(piece, first)


def ears(outline):
    """Triangles of a simple flat outline by clipping its ears."""
    points = list(range(len(outline)))
    turn = lambda a, b, c: (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    if sum(p[0] * q[1] - p[1] * q[0] for p, q in zip(outline, outline[1:] + outline[:1])) < 0:
        points.reverse()
    out = []
    while len(points) > 3:
        for k in range(len(points)):
            i, j, m = points[k - 1], points[k], points[(k + 1) % len(points)]
            a, b, c = outline[i], outline[j], outline[m]
            inside = lambda p: min(turn(a, b, p), turn(b, c, p), turn(c, a, p)) >= 0
            if turn(a, b, c) > 0 and not any(inside(outline[n]) for n in points if n not in (i, j, m)):
                out.append((i, j, m))
                points.pop(k)
                break
        else:
            raise SystemExit("panel outline crosses itself")
    return out + [tuple(points)]


def plate(piece, outline, s, thick=0.003):
    """Flat sheet across the aircraft with a free outline; the pilot sees the face at station s + thick."""
    first, n = len(piece.t), len(outline)
    base = len(piece.v)
    piece.v += [at(x, s, z) for x, z in outline] + [at(x, s + thick, z) for x, z in outline]
    faces = ears(outline)
    piece.t += [tuple(base + i for i in t[::-1]) for t in faces] + [tuple(base + n + i for i in t) for t in faces]
    forward = sum(p[0] * q[1] - p[1] * q[0] for p, q in zip(outline, outline[1:] + outline[:1])) > 0
    for i in range(n):
        a, b = base + i, base + (i + 1) % n
        quad = [(a, b, b + n), (a, b + n, a + n)]
        piece.t += quad if forward else [t[::-1] for t in quad]
    outward(piece, first)


def panel():
    """Both panel sheets with the plates, switches, lamps and knobs the parts list and the manual show."""
    sheet, black, metal, paper = part("Panel", "Panel"), part("PanelFittings", "Dark"), part("PanelMetal", "Metal"), part("PanelNotices", "Card")
    for name in ("upper", "lower"):
        plate(sheet, [place(p) for p in PANEL[f"{name}_outline_px"]], PANEL_S)
    face = PANEL_S + 0.003

    def pad(piece, key, lift):
        (x0, z0), (x1, z1) = (place(p) for p in PANEL["plates_px"][key])
        block(piece, (x0, face - 0.001, z0), (x1, face + lift, z1))

    for key in ("ignition_switch", "pitot_heat", "propeller_switch", "gear_indicator", "pump_slot", "gun_panel", "left_plate"):
        pad(black, key, 0.004)
    pad(black, "ignition_handle", 0.022)
    for key in ("flap_notice", "deviation_table", "small_notice"):
        pad(paper, key, 0.0015)
    for key, radius, lift, piece in (("main_switch", 0.016, 0.014, black), ("sight_socket", 0.021, 0.010, metal), ("low_fuel_lamp", 0.010, 0.010, metal),
                                     ("signal", 0.016, 0.006, black), ("gear_emergency", 0.008, 0.020, metal)):
        x, z = place(PANEL["knobs_px"][key])
        piece.solid([circle(x, z, face - 0.001, radius, 20), circle(x, z, face + lift, radius * 0.9, 20)])
        outward(piece, 0)
    return [sheet, black, metal, paper]


def dials():
    """Bezels, live faces, and blank faces where the simulator has nothing to show."""
    bezels, blank, lamps, out, s = part("Bezels", "Dark"), part("BlankFaces", "Dark"), part("GearLamps", "Lamp"), [], PANEL_S + 0.003
    for hole in PANEL["holes"]:
        x, z = place(hole["at_px"])
        case = CASE[hole["size"]] / 2
        glass = case * SCALE["face_share_of_case"]
        if hole["slot"] == "empty":
            blank.solid([circle(x, z, s, glass), circle(x, z, s + 0.001, glass)])
            continue
        first = len(bezels.t)
        bezels.grid([circle(x, z, k, r) for r, k in ((glass, s), (glass, s + 0.008), (case, s + 0.006), (case, s), (glass, s))])
        outward(bezels, first)
        name = f"{hole['slot']}/{hole['instrument']}" if "instrument" in hole else f"{hole['print']}/print" if "print" in hole else None
        if name:
            out.append(disc(Part(f"Cockpit/Instruments/{name}", "display_surface", "Dark"), x, z, s + 0.0015, glass))
        else:
            blank.solid([circle(x, z, s, glass), circle(x, z, s + 0.0015, glass)])
        for dx, dy in hole.get("lamps", ()):
            px = SCALE["metres_per_px"] / 1.6
            lamps.solid([circle(x + dx * px, z - dy * px, k, 0.006, 14) for k in (s + 0.001, s + 0.005)])
        if hole.get("control"):
            blank.solid([circle(x, z, s + 0.001, 0.012, 16), circle(x, z, s + 0.016, 0.010, 16)])
    for piece in (blank, lamps):
        outward(piece, 0)
    return [bezels, blank, lamps] + out


def disc(piece, x, z, s, radius):
    """A flat face toward the pilot, with texture coordinates from its upper left corner."""
    rim = circle(x, z, s, radius, 48)[:-1]
    piece.v += [at(x, s, z)] + rim
    piece.t += [(0, 1 + (i + 1) % 48, 1 + i) for i in range(48)]
    piece.uv = lambda p: (0.5 + (p[0] - x) / (2 * radius), 0.5 - (p[2] - z) / (2 * radius))
    piece.at = at(x, s, z)
    return piece


def sight():
    """Reflector sight in the panel's notch: body, lamp housing, pad and slanted glass. Revi C/12 is likely for an E-4
    but not confirmed for W.Nr 4101; its sizes are ESTIMATE."""
    body, pad, glass = part("SightBody", "Dark"), part("SightPad", "Leather"), Part("Cockpit/SightGlass", "cabin_glass", "Glass")
    x, z = 0.044, 0.645  # over the panel's notch, which stands right of the middle
    block(body, (x - 0.030, 2.80, z - 0.085), (x + 0.030, 2.90, z))
    body.tube([at(x, 2.84, z - 0.001), at(x, 2.84, z + 0.022)], [0.026, 0.024], 20)
    for side in (-0.032, 0.029):
        block(body, (x + side, 2.815, z), (x + side + 0.003, 2.850, z + 0.050))
    block(pad, (x - 0.028, 2.90, z - 0.060), (x + 0.028, 2.925, z - 0.012))
    glass.box(at(x, 2.805, z + 0.024), at(x, 2.862, z + 0.096), 0.058, 0.003, up=(0, 1, 0))
    block(body, (x - 0.020, PANEL_S, z - 0.12), (x + 0.020, 2.82, z - 0.080))
    return [body, pad, glass]


def stick():
    """Control column with a grip and a firing button, on a floor bearing."""
    pivot = at(0, STICK_S, lerp(FLOOR, STICK_S) + 0.05)
    moves = [("pitch", pivot, (1, 0, 0), STICK_PITCH, 0.0, False), ("roll", pivot, (0, 1, 0), STICK_ROLL, 0.0, False)]
    column, grip = part("Stick", "Dark", "cockpit_control", moves), part("StickGrip", "Rubber", "cockpit_control", moves)
    base = pivot[2]
    column.tube([pivot, at(0, STICK_S - 0.02, base + 0.16), at(0, STICK_S - 0.02, base + 0.27)], [0.017, 0.017, 0.019], 16)
    grip.tube([at(0, STICK_S - 0.02, base + 0.27), at(0, STICK_S - 0.015, base + 0.33), at(0, STICK_S - 0.005, base + 0.40)], [0.020, 0.022, 0.021], 16)
    knob(grip, at(0, STICK_S - 0.004, base + 0.402), 0.022)
    grip.tube([at(0, STICK_S - 0.028, base + 0.385), at(0, STICK_S - 0.046, base + 0.345)], [0.006, 0.006], 8)
    boot = part("StickBoot", "Leather")
    low = lerp(FLOOR, STICK_S)
    boot.tube([at(0, STICK_S, low - 0.004), at(0, STICK_S, low + 0.03), at(0, STICK_S, low + 0.075)], [0.075, 0.055, 0.021], 20)
    return [column, grip, boot]


def pedals():
    """Two hanging pedals with toe straps; each swings with the rudder."""
    out = []
    for side, name in ((-1, "Left"), (1, "Right")):
        pivot = at(side * 0.135, 2.47, 0.10)
        piece = part(f"Pedal{name}", "Metal", "cockpit_control", [("yaw", pivot, (-side, 0, 0), PEDAL, 0.0, False)])
        x = side * 0.135
        piece.tube([pivot, at(x, 2.47, -0.10)], [0.010, 0.010], 10)
        # Rounded plate with a raised rim and a toe strap, as in RAE's Fig 3 of W.Nr 1304; sizes read by eye, ESTIMATE
        lean = lambda h, off: (2.505 - 0.256 * (h + 0.255) + off * 0.97, h + off * 0.25)

        def rounded(grow, off):
            """Outline of the plate, `off` in front of its face."""
            ring = []
            for k in range(33):
                a = 2 * math.pi * (k % 32) / 32
                u, v = (math.copysign(abs(c) ** 0.55, c) for c in (math.cos(a), math.sin(a)))
                ring.append(at(x + (0.052 + grow) * u, *lean(-0.158 + (0.095 + grow) * v, off)))
            return ring
        first = len(piece.t)
        piece.solid([rounded(0, -0.004), rounded(0, 0.010), rounded(-0.006, 0.010), rounded(-0.006, 0.002)])
        outward(piece, first)
        piece.tube([at(x - 0.049, *lean(-0.13, 0.004)), at(x - 0.046, *lean(-0.12, 0.060)), at(x + 0.046, *lean(-0.12, 0.060)), at(x + 0.049, *lean(-0.13, 0.004))], [0.006] * 4, 8)
        out.append(piece)
    bar = part("PedalShaft")
    bar.tube([at(-0.30, 2.47, 0.10), at(0.30, 2.47, 0.10)], [0.014, 0.014], 12)
    return out + [bar]


def lever(name, channel, x, s, z, length, colour, rest=0.0):
    """A quadrant lever that moves forward with its command."""
    pivot = at(x, s, z)
    moves = [(channel, pivot, (-1, 0, 0), LEVER, rest, False)] if channel else []
    role = "cockpit_control" if channel else "cabin_interior"
    tip = at(x, s + length * math.sin(LEVER / 2), z + length * math.cos(LEVER / 2))
    arm, end = part(name, "Metal", role, moves), part(name + "Knob", colour, role, moves)
    arm.tube([pivot, tip], [0.006, 0.005], 8)
    knob(end, tip)
    return [arm, end]


def left_side():
    """Throttle quadrant, starter and primer knobs, and the two handwheels for flaps and tailplane beside the seat."""
    box, x = part("ThrottleQuadrant", "Dark"), -(shape.hull_x(3.0, 0.24) - GAP)
    block(box, (x - 0.005, 2.92, 0.19), (x + 0.045, 3.08, 0.29))
    out = [box] + lever("Throttle", "throttle_0", x + 0.055, 3.02, 0.24, 0.14, "Yellow")
    out += lever("Mixture", "mixture_0", x + 0.030, 2.94, 0.27, 0.07, "Red")
    # Outer wheel lowers the flaps and the droop of the ailerons, inner wheel trims the tailplane: manual. Which is outer is ASSUMED
    for name, channel, wx, turn in (("FlapWheel", "flap_handle", x + 0.055, WHEEL), ("TailplaneWheel", "trim_elevator", x + 0.085, WHEEL)):
        centre = at(wx, 3.30, -0.02)
        wheel = part(name, "Dark", "cockpit_control", [(channel, centre, (-1, 0, 0), turn, 0.0, False)])
        rows = []
        for i in range(37):
            a = 2 * math.pi * (i % 36) / 36
            rows.append([at(wx + 0.010 * math.cos(b), 3.30 + (0.130 + 0.010 * math.sin(b)) * math.sin(a), -0.02 + (0.130 + 0.010 * math.sin(b)) * math.cos(a))
                         for b in (2 * math.pi * (j % 10) / 10 for j in range(11))])
        wheel.grid(rows)
        outward(wheel, 0)
        for k in range(4):
            a = math.pi * k / 2 + 0.4
            wheel.tube([centre, at(wx, 3.30 + 0.125 * math.sin(a), -0.02 + 0.125 * math.cos(a))], [0.006, 0.006], 8)
        out.append(wheel)
    shaft = part("WheelShaft", "Metal")
    shaft.tube([at(x - 0.01, 3.30, -0.02), at(x + 0.100, 3.30, -0.02)], [0.014, 0.014], 12)
    return out + [shaft]


def right_side():
    """Oxygen regulator, map case and the hand pump of the landing gear."""
    x = shape.hull_x(3.0, 0.1) - GAP
    dark, case, metal = part("OxygenRegulator", "Dark"), part("MapCase"), part("HandPump", "Metal")
    block(dark, (x + 0.005, 3.02, 0.06), (x - 0.065, 3.14, 0.18))
    dark.tube([at(x - 0.064, 3.08, 0.12), at(x - 0.075, 3.08, 0.12)], [0.035, 0.033], 20)
    block(case, (x + 0.005, 3.22, -0.06), (x - 0.045, 3.48, 0.13))
    metal.tube([at(0.300, 2.84, -0.02), at(0.300, 2.92, 0.13)], [0.008, 0.008], 10)
    knob(metal, at(0.300, 2.92, 0.135), 0.018)
    return [dark, case, metal]


def seat():
    """Bucket seat with a leaning back, raised thigh edge and lap and shoulder straps (plate 109.14)."""
    pan, straps, half = part("Seat"), part("Harness", "Webbing"), 0.205
    low = EYE[2] - 0.80  # eye height above the pan, ESTIMATE
    path = ((3.06, low + 0.045), (3.10, low + 0.025), (3.22, low - 0.005), (3.40, low), (3.455, low + 0.035), (3.50, low + 0.12), (3.60, low + 0.33), (3.665, low + 0.47))
    rows = []
    for i, (s, z) in enumerate(path):
        (a, c), (b, d) = path[max(i - 1, 0)], path[min(i + 1, len(path) - 1)]
        size = math.hypot(b - a, d - c)
        n = (-(d - c) / size, (b - a) / size)  # toward the pilot
        wide = half * (1.0 if i < 5 else 1.0 - 0.06 * (i - 4))
        wall = (0.10, 0.11, 0.12, 0.12, 0.11, 0.08, 0.05, 0.03)[i]
        put = lambda x, d: at(x, s + n[0] * d, z + n[1] * d)
        inside = [put(-wide, wall), put(-wide, 0.03), put(-wide + 0.03, 0.0), put(0.0, 0.0), put(wide - 0.03, 0.0), put(wide, 0.03), put(wide, wall)]
        behind = [put(wide + 0.004, wall), put(wide + 0.004, 0.028), put(wide - 0.028, -0.004), put(0.0, -0.004), put(-wide + 0.028, -0.004), put(-wide - 0.004, 0.028), put(-wide - 0.004, wall)]
        rows.append(inside + behind + inside[:1])
    pan.grid(rows)
    last = len(pan.v) - len(rows[0])
    for base, flip in ((0, False), (last, True)):  # strips, since a fan would fill the bucket
        for j in range(6):
            quad = [(base + j, base + j + 1, base + 13 - j), (base + j + 1, base + 12 - j, base + 13 - j)]
            pan.t += [t[::-1] for t in quad] if flip else quad
    outward(pan, 0)
    for side in (-1, 1):
        straps.box(at(side * 0.075, 3.480, low + 0.10), at(side * 0.060, 3.648, low + 0.47), 0.045, 0.004, up=(0, 1, 0))
        straps.box(at(side * 0.185, 3.400, low + 0.012), at(side * 0.040, 3.300, low + 0.014), 0.045, 0.004)
        pan.box(at(side * 0.17, 3.10, lerp(FLOOR, 3.10) - 0.002), at(side * 0.17, 3.44, lerp(FLOOR, 3.44) - 0.002), 0.020, 0.10)
    return [pan, straps]


def screen_foot():
    """Sheet that closes the slits between the windscreen's foot and the cowl."""
    out, foot = part("ScreenFoot"), [(-0.322, 0.440), (-0.152, 0.642), (0.152, 0.642), (0.322, 0.440)]
    slab = lambda s: [at(x, s, z) for x, z in foot] + [at(x * 0.86, s, z - 0.045) for x, z in foot[::-1]] + [at(*[foot[0][0], s, foot[0][1]])]
    out.grid([slab(2.724), slab(2.732)])
    for base, flip in ((0, False), (9, True)):
        for j in range(3):
            quad = [(base + j, base + j + 1, base + 7 - j), (base + j + 1, base + 6 - j, base + 7 - j)]
            out.t += [t[::-1] for t in quad] if flip else quad
    outward(out, 0)
    return [out]


def walls():
    """Frames and stringers on the side walls (plate 109.12); spacing and section ESTIMATE."""
    out = part("WallFrames")
    on = lambda side, s, z: at(side * (shape.hull_x(s, z) - GAP - 0.004), s, z)
    for side in (-1, 1):
        for s in (2.88, 3.17, 3.46):
            heights = [-0.12 + 0.54 * k / 6 for k in range(7)]
            for a, b in zip(heights, heights[1:]):
                out.box(on(side, s, a), on(side, s, b + 0.002), 0.022, 0.012, up=(1, 0, 0))
        for z in (0.02, 0.22):
            stations = [2.80 + 0.84 * k / 6 for k in range(7)]
            for a, b in zip(stations, stations[1:]):
                out.box(on(side, a, z), on(side, b + 0.002, z), 0.016, 0.010, up=(1, 0, 0))
    return [out]


def armour():
    """Head armour on the hood: report 102/4 names head protection and a curved head shield. Shape and size ESTIMATE."""
    out = part("HeadArmour")
    first = [[at(x, 3.735 + 0.02 * k, 0.46 + 0.36 * k) for x in (-0.150 + 0.05 * k, 0.150 - 0.05 * k)] for k in (0, 1)]
    ring = lambda d: [(p[0], p[1] + d, p[2]) for p in (first[0][0], first[0][1], first[1][1], first[1][0], first[0][0])]
    out.solid([ring(0.0), ring(-0.008)])
    outward(out, 0)
    return [out]


def build():
    """Every cockpit part."""
    return panel() + dials() + sight() + stick() + pedals() + left_side() + right_side() + screen_foot() + walls() + seat() + armour()
