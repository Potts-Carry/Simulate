"""Cockpit of the Spitfire Mk IIa: lining, panel, dials and sight.

The panel comes from design/cockpit_panel.json. A.P. 1565B says what belongs where; k02 (a Mk I in 1940) gives the
places of stick, sight and spare lamps; x01 and x02 (a Mk IX) give the shapes of the small parts. No drawing gives
sizes: ESTIMATE marks what was judged by eye.
"""
import json
import math
import pathlib

from shape import DECK, SILL, TOP, UPPER, Part, hull_side, hull_x, lerp, orient, spread, world

PANEL = json.loads((pathlib.Path(__file__).resolve().parents[1] / "design" / "cockpit_panel.json").read_text(encoding="utf-8"))
SCALE = PANEL["scale"]
FACE_S, MID_Z = SCALE["face_station_m"], SCALE["centre_height_m"]
EYE = (0.0, 3.98, 0.600)  # 0.15 m under the hood's crown and level with the sight glass, ESTIMATE
FOOTWELL, LINTEL = 2.48, 0.035  # front end just behind the firewall; how far the lining stays under the skin
FLOOR = ((2.48, -0.50), (2.62, -0.56), (4.14, -0.56), (4.262, 0.25), (4.62, 0.25))  # ESTIMATE; the rear wall is the seat frame
GAP = 0.026  # frames between skin and lining, ESTIMATE
GLASS = 0.84  # visible share of a case, as in instrument_pack.py


SHELF, WELL = -0.405, 0.243  # the wing roots reach in below this height, so the footwell stands between them


def wall(s, z):
    """Half width inside the frames, following the drawn skin; between the wing roots below the shelf."""
    if z < SHELF - 0.002:
        return WELL
    side = hull_side(s)
    for (x0, z0), (x1, z1) in zip(side, side[1:]):
        if z0 >= z >= z1 and z0 > z1:
            return max(0.04, x0 + (x1 - x0) * (z0 - z) / (z0 - z1) - GAP)
    return max(0.04, hull_x(s, z) - GAP)


def half_ring(s, edge):
    """Inner outline from the middle of the floor to the sill: UPPER points, then the sill point itself."""
    low, (sill_x, sill_z) = lerp(FLOOR, s), edge
    top = min(sill_z, lerp(SILL, s)) - 0.004
    corner = min(wall(s, low + 0.02), wall(s, low))
    rows = [(corner * k, low) for k in (0.0, 0.35, 0.7, 0.93)] + [(wall(s, low + 0.03), low + 0.03)]
    count = UPPER - 1 - len(rows)
    shelf = max(SHELF, low + 0.034)
    rows += [(WELL if low < SHELF - 0.04 else wall(s, shelf), shelf - 0.003), (wall(s, shelf), shelf)]
    rows += [(wall(s, z), z) for z in (shelf + (top - shelf) * k / (count - 1) for k in range(1, count - 1))]
    return rows + [(max(sill_x - 0.014, 0.02), top), (sill_x, sill_z)]


def ring(s, edge):
    """The same outline from the right edge over the floor to the left edge."""
    half = half_ring(s, edge)
    return [world(x, s, z) for x, z in half[::-1]] + [world(-x, s, z) for x, z in half[1:]]


def lining(stations):
    """Skin inside the opening, with a tunnel that runs forward over the pilot's legs."""
    out = Part("Fuselage/Lining", "cabin_interior", "Cockpit")
    out.open = True
    edge = lambda s: hull_side(s)[UPPER]
    first = DECK[0]
    forward = []
    for s in spread(FOOTWELL, first, 0.1):
        x, z = edge(first)
        top = min(TOP(s) - LINTEL, z - 0.012)
        forward.append([world(p[0], s, p[2]) for p in ring(s, (min(x, max(wall(s, top), 0.05)), top))])
    across = lambda row: [tuple(a + (b - a) * k / (len(row) - 1) for a, b in zip(row[0], row[-1])) for k in range(len(row))]
    hull = lambda s: [world(x, s, z) for x, z in hull_side(s)[UPPER::-1]] + [world(-x, s, z) for x, z in hull_side(s)[1 : UPPER + 1]]
    rows = forward + [ring(s, edge(s)) for s in stations]
    out.grid(rows)
    out.grid([across(row) for row in forward], True)  # underside of the skin over the legs
    out.grid([across(forward[0]), forward[0]])
    out.grid([hull(first), across(forward[-1])])
    out.grid([rows[-1], hull(stations[-1])])
    out.t = [t[::-1] for t in out.t]  # facing the pilot
    return out


def part(name, material="Cockpit", role="cabin_interior", joints=()):
    """A cockpit part."""
    out = Part(f"Cockpit/{name}", role, material)
    out.joints = list(joints)
    return out


def place(px):
    """Offset and height of a pixel of the panel photograph."""
    return (px[0] - SCALE["centre_px"][0]) * SCALE["metres_per_px"], MID_Z + (SCALE["centre_px"][1] - px[1]) * SCALE["metres_per_px"]


def block(piece, lows, highs):
    """Axis-aligned block between two (x, s, z) corners."""
    first = len(piece.t)
    (a, c, e), (b, d, f) = [min(p) for p in zip(lows, highs)], [max(p) for p in zip(lows, highs)]
    side = lambda s: [world(x, s, z) for x, z in ((a, e), (a, f), (b, f), (b, e), (a, e))]
    piece.solid([side(c), side(d)])
    orient(piece, first)


def circle(x, z, s, radius, count=36):
    """Ring facing aft."""
    return [world(x + radius * math.sin(a), s, z + radius * math.cos(a)) for a in (2 * math.pi * (i % count) / count for i in range(count + 1))]


def boss(piece, x, z, s, radius, lift, taper=0.9):
    """A round knob or case standing aft of the panel."""
    first = len(piece.t)
    piece.solid([circle(x, z, s, radius, 20), circle(x, z, s + lift, radius * taper, 20)])
    orient(piece, first)


def unit(v):
    """The vector at length one."""
    n = math.sqrt(sum(c * c for c in v)) or 1.0
    return tuple(c / n for c in v)


def cross(a, b):
    """Vector product."""
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def tube(piece, path, radii, count=12):
    """Closed round tube along model points."""
    first, rows = len(piece.t), []
    side = None
    for i, p in enumerate(path):
        along = unit([b - a for a, b in zip(path[max(i - 1, 0)], path[min(i + 1, len(path) - 1)])])
        if side is None:
            side = unit(cross(along, (0, 0, 1) if abs(along[2]) < 0.9 else (1, 0, 0)))
        dot = sum(a * b for a, b in zip(side, along))
        side = unit([a - dot * b for a, b in zip(side, along)])
        up = cross(side, along)
        turn = [2 * math.pi * (j % count) / count for j in range(count + 1)]
        rows.append([tuple(p[k] + radii[i] * (math.cos(a) * side[k] + math.sin(a) * up[k]) for k in range(3)) for a in turn])
    piece.solid(rows)
    orient(piece, first)


def hoop(piece, centre, u, v, half_u, half_v, thick, count=36):
    """A closed oval ring of round section in the plane of two unit vectors."""
    first, rows, normal = len(piece.t), [], cross(u, v)
    for i in range(count + 1):
        a = 2 * math.pi * (i % count) / count
        out = tuple(math.cos(a) * u[k] + math.sin(a) * v[k] for k in range(3))
        at = tuple(centre[k] + half_u * math.cos(a) * u[k] + half_v * math.sin(a) * v[k] for k in range(3))
        rows.append([tuple(at[k] + thick * (math.cos(b) * out[k] + math.sin(b) * normal[k]) for k in range(3)) for b in (2 * math.pi * (j % 10) / 10 for j in range(11))])
    piece.grid(rows)
    orient(piece, first)


def knob(piece, centre, radius=0.014):
    """A round knob at a model point."""
    first, rows = len(piece.t), []
    for i in range(9):
        a = math.pi * i / 8
        r = max(radius * math.sin(a), 1e-4)
        rows.append([(centre[0] + r * math.cos(b), centre[1] + r * math.sin(b), centre[2] + radius * math.cos(a)) for b in (2 * math.pi * (j % 12) / 12 for j in range(13))])
    piece.solid(rows)
    orient(piece, first)


def ears(outline):
    """Triangles of a simple flat outline by clipping its ears."""
    order = list(range(len(outline)))
    turn = lambda a, b, c: (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    if sum(p[0] * q[1] - p[1] * q[0] for p, q in zip(outline, outline[1:] + outline[:1])) < 0:
        order.reverse()
    out = []
    while len(order) > 3:
        for k in range(len(order)):
            i, j, m = order[k - 1], order[k], order[(k + 1) % len(order)]
            a, b, c = outline[i], outline[j], outline[m]
            inside = lambda p: min(turn(a, b, p), turn(b, c, p), turn(c, a, p)) >= 0
            if turn(a, b, c) > 0 and not any(inside(outline[n]) for n in order if n not in (i, j, m)):
                out.append((i, j, m))
                order.pop(k)
                break
        else:
            raise SystemExit("panel outline crosses itself")
    return out + [tuple(order)]


def plate(piece, outline, s, thick):
    """Flat sheet across the aircraft with a free outline, from station s aft."""
    first, n, base = len(piece.t), len(outline), len(piece.v)
    piece.v += [world(x, s, z) for x, z in outline] + [world(x, s + thick, z) for x, z in outline]
    faces = ears(outline)
    piece.t += [tuple(base + i for i in t[::-1]) for t in faces] + [tuple(base + n + i for i in t) for t in faces]
    forward = sum(p[0] * q[1] - p[1] * q[0] for p, q in zip(outline, outline[1:] + outline[:1])) > 0
    for i in range(n):
        a, b = base + i, base + (i + 1) % n
        quad = [(a, b, b + n), (a, b + n, a + n)]
        piece.t += quad if forward else [t[::-1] for t in quad]
    orient(piece, first)


def disc(piece, centre, right, up, radius):
    """A flat face toward the pilot, with texture coordinates from its upper left corner."""
    rim = [tuple(centre[k] + radius * (math.sin(a) * right[k] + math.cos(a) * up[k]) for k in range(3)) for a in (2 * math.pi * i / 48 for i in range(48))]
    piece.v += [centre] + rim
    piece.t += [(0, 1 + (i + 1) % 48, 1 + i) for i in range(48)]
    piece.uv = [(0.5, 0.5)] + [(0.5 + math.sin(a) / 2, 0.5 - math.cos(a) / 2) for a in (2 * math.pi * i / 48 for i in range(48))]
    piece.at, piece.open = centre, True
    return piece


def panel():
    """Main panel, the instrument-flying panel on it, and the small items of A.P. 1565B Figures 1 and 2."""
    sheet, flying = part("Panel", "Panel"), part("FlyingPanel", "PanelBlack")
    fit = lambda x, z: (math.copysign(min(abs(x), wall(FACE_S, z) + 0.008), x), min(z, TOP(FACE_S) - 0.045))  # ends under the lining
    plate(sheet, [fit(*place(p)) for p in PANEL["outline_px"]], FACE_S - 0.003, 0.003)
    plate(flying, [place(p) for p in PANEL["blind_outline_px"]], FACE_S + 0.002, 0.006)
    black, metal, paper, gauge = part("PanelFittings", "Dark"), part("PanelMetal", "Metal"), part("PanelMarks", "Lume"), part("EdgewiseGauges", "GaugeFrame")
    at = {key: place(px) for key, px in PANEL["knobs_px"].items()}
    for key, radius, lift, piece in (("starter", 0.012, 0.012, black), ("dimmer_left", 0.013, 0.014, black), ("dimmer_right", 0.013, 0.014, black),
                                     ("nav_lights", 0.007, 0.020, metal), ("landing_lamps", 0.006, 0.020, metal), ("generator", 0.007, 0.018, metal),
                                     ("ignition_1", 0.006, 0.020, metal), ("ignition_2", 0.006, 0.020, metal)):
        boss(piece, *at[key], FACE_S, radius, lift)
    for key in ("nav_lights", "generator"):
        x, z = at[key]
        block(black, (x - 0.017, FACE_S - 0.001, z - 0.017), (x + 0.017, FACE_S + 0.005, z + 0.017))
    x, z = at["undercarriage_indicator"]
    block(black, (x - 0.030, FACE_S - 0.001, z - 0.032), (x + 0.030, FACE_S + 0.010, z + 0.036))
    red, green = part("WheelsUpWindow", "WindowRed"), part("WheelsDownWindow", "WindowGreen")  # dark windows: the simulator has no lamp for them
    block(red, (x - 0.022, FACE_S + 0.009, z + 0.006), (x + 0.022, FACE_S + 0.011, z + 0.024))
    block(green, (x - 0.022, FACE_S + 0.009, z - 0.020), (x + 0.022, FACE_S + 0.011, z - 0.002))
    for key in PANEL["edgewise_px"]:
        x, z = place(PANEL["edgewise_px"][key])
        for low, high in (((-0.016, -0.030), (-0.008, 0.030)), ((0.008, -0.030), (0.016, 0.030)), ((-0.009, 0.022), (0.009, 0.030)), ((-0.009, -0.030), (0.009, -0.022))):
            block(gauge, (x + low[0], FACE_S - 0.001, z + low[1]), (x + high[0], FACE_S + 0.010, z + high[1]))
        block(black, (x - 0.0085, FACE_S - 0.001, z - 0.023), (x + 0.0085, FACE_S + 0.004, z + 0.023))
        for k in range(5):  # five numbers on a drum, k02
            block(paper, (x - 0.004, FACE_S + 0.003, z - 0.0175 + 0.008 * k), (x + 0.005, FACE_S + 0.0045, z - 0.0145 + 0.008 * k))
    return [sheet, flying, black, metal, paper, gauge, red, green]


def dials():
    """Cases with live or printed faces."""
    bezels, out = part("Bezels", "Dark"), []
    for hole in PANEL["holes"]:
        x, z = place(hole["at_px"])
        s = FACE_S + (0.008 if hole["key"] in (28, 29, 30, 31, 48, 49) else 0.0)
        case, first = hole["case_m"] / 2, len(bezels.t)
        glass = case * GLASS
        bezels.grid([circle(x, z, k, r) for r, k in ((glass, s), (glass, s + 0.007), (case * 0.95, s + 0.007), (case, s + 0.004), (case, s), (glass, s))])
        orient(bezels, first)
        name = f"{hole['slot']}/{hole['instrument']}" if "instrument" in hole else f"{hole['print']}/print"
        out.append(disc(Part(f"Cockpit/Instruments/{name}", "display_surface", "Dark"), world(x, s + 0.002, z), (1, 0, 0), (0, 0, 1), glass))
    x, z = place(next(h["at_px"] for h in PANEL["holes"] if h["slot"] == "trim"))
    hand = part("TrimHand", "Lume", "cockpit_control", [("trim_elevator", world(x - 0.012, FACE_S + 0.004, z), (0, 1, 0), 0.7, 0.0, False)])
    block(hand, (x - 0.014, FACE_S + 0.0035, z - 0.001), (x + 0.020, FACE_S + 0.0045, z + 0.001))
    return [bezels, hand] + out


def compass():
    """Bowl on the bracket between the pilot's knees, its card tilted toward him (x02, k01)."""
    bowl, ring_, centre = part("CompassBowl", "Dark"), part("CompassRing", "Metal"), (-0.105, 3.40, -0.175)
    lean = math.radians(35)
    up, right = (0.0, math.cos(lean), math.sin(lean)), (1, 0, 0)
    normal = cross(right, up)
    face = world(*centre)
    along = lambda d: tuple(face[k] + normal[k] * d for k in range(3))
    tube(bowl, [along(-0.075), along(-0.060), along(-0.004)], [0.050, 0.066, 0.068], 28)
    hoop(ring_, along(0.0), right, up, 0.066, 0.066, 0.005)
    block(bowl, (-0.13, 3.29, -0.245), (-0.08, 3.40, -0.232))
    return [bowl, ring_, disc(Part("Cockpit/Instruments/compass/magnetic_compass", "display_surface", "Dark"), along(0.002), right, up, 0.061)]


def sight():
    """Reflector sight with its crash pad and the three spare lamps, heights read from k02; other sizes ESTIMATE."""
    body, pad, metal = part("SightBody", "Dark"), part("SightPad", "Rubber"), part("SightLamps", "Metal")
    glass = Part("Cockpit/SightGlass", "cabin_glass", "Glass")
    tube(body, [world(0, 3.47, 0.440), world(0, 3.47, 0.480), world(0, 3.47, 0.506)], [0.030, 0.033, 0.038], 24)
    hoop(metal, world(0, 3.47, 0.507), (1, 0, 0), (0, 1, 0), 0.037, 0.037, 0.003)
    block(body, (-0.115, 3.40, 0.425), (0.115, 3.45, 0.440))
    block(pad, (-0.062, 3.52, 0.452), (0.062, 3.56, 0.486))
    block(body, (-0.020, 3.44, 0.440), (0.020, 3.53, 0.462))
    # round glass in a thin rim, leaning 45 degrees so that it turns the light from the lens to the eye
    centre, across, up = world(0, 3.47, 0.546), (1.0, 0.0, 0.0), (0.0, -math.sqrt(0.5), math.sqrt(0.5))
    glass.v += [centre] + [tuple(centre[k] + 0.046 * (math.sin(a) * across[k] + math.cos(a) * up[k]) for k in range(3)) for a in (2 * math.pi * i / 32 for i in range(32))]
    glass.t += [(0, 1 + (i + 1) % 32, 1 + i) for i in range(32)]
    hoop(metal, centre, across, up, 0.047, 0.047, 0.0018)
    for s in (3.435, 3.470, 3.512):  # k02 gives only sight lines; a row along the starboard wall fits all three
        tube(metal, [world(0.244, s, 0.266), world(0.244, s, 0.302)], [0.006, 0.007], 10)
        knob(metal, world(0.244, s, 0.313), 0.012)
        block(body, (0.236, s - 0.008, 0.260), (wall(s, 0.26) + 0.010, s + 0.008, 0.267))
    return [body, pad, metal, glass]


def build():
    """Every cockpit part except the lining, which belongs to the hull."""
    import controls

    return panel() + dials() + compass() + sight() + controls.build()
