#!/usr/bin/env python3
"""Writes the livery layer, the catalogue, camera views and landmarks.

"Black 12" is W.Nr 4101 of I. (Jagd)/LG 2 as it came down at Manston on 27 November 1940. PHOTO is the photograph
of that day, its picks met with the drawn skin by the solved camera; design/airframe.json, `markings`, has the list.
The later RAF, museum and restoration paint is not used.
"""
import json
import math
import pathlib

import airframe
import details
import shape
import wing
from openings import side_point
from tail import FIN_LEAD, HINGE_S

ROOT = pathlib.Path(__file__).resolve().parent.parent
BLACK, WHITE = (0.012, 0.012, 0.013), (0.74, 0.74, 0.71)
YELLOW = airframe.MATERIALS["Cowl"][0]
CROSS = (5.697, 0.345)  # station and height of its middle: PHOTO
CODE = 4.40  # middle of the number: PHOTO
FIN = (7.807, 1.222, 0.283)  # middle and side of the square: PHOTO
WING, WING_LOW = (2.80, 2.75), (3.40, 2.72)  # span and station of the upper cross: PHOTO; of the lower one: ASSUMED, clear of the drum blister
LIFT = 0.004


def hull(side, layer):
    """Maps station and height to a point just off the fuselage."""
    def place(s, z):
        p, q, r = side_point(side, s, z), side_point(side, s + 0.01, z), side_point(side, s, z - 0.01)
        n = shape.unit(shape.cross(shape.sub(q, p), shape.sub(r, p))) or (side, 0.0, 0.0)
        if n[0] * side < 0:
            n = tuple(-c for c in n)
        return shape.add(p, n, LIFT * layer)
    return place


def fin_side(side, layer):
    """Maps station and height to a point just off the fin."""
    from tail import blade, back_at, lerp

    def place(s, z):
        ring = blade(lambda t, d: (t, d), lerp(FIN_LEAD, z), max(back_at(z), HINGE_S), 0.085, lerp(FIN_LEAD, z), HINGE_S, 60)
        half = max(abs(a[1] + (b[1] - a[1]) * (s - a[0]) / (b[0] - a[0])) for a, b in zip(ring, ring[1:]) if min(a[0], b[0]) <= s <= max(a[0], b[0]) and a[0] != b[0])
        return (side * (half + LIFT * layer), shape.ORIGIN_S - s, z)
    return place


def wing_side(side, surface, layer):
    """Maps span and station to a point just off the wing."""
    return lambda x, s: (side * x, shape.ORIGIN_S - s, wing.skin_z(x, s, surface) + surface * LIFT * layer)


def clip(poly, axis, limit, above):
    """Part of a flat convex polygon on one side of a grid line."""
    out, f = [], lambda p: (p[axis] - limit) * (1 if above else -1)
    for p, q in zip(poly, poly[1:] + poly[:1]):
        a, b = f(p), f(q)
        if a >= 0:
            out.append(p)
        if a * b < 0:
            out.append(tuple(u + (v - u) * a / (a - b) for u, v in zip(p, q)))
    return out


def lay(name, material, polygons, place, outward, pitch=0.03):
    """Lays flat convex polygons on a skin, cut small enough to follow it."""
    part = shape.Part(f"Markings/{name}", "cabin_exterior", material)
    for poly in polygons:
        low, high = ([f(p[k] for p in poly) for k in (0, 1)] for f in (min, max))
        for i in range(math.floor(low[0] / pitch), math.ceil(high[0] / pitch)):
            for j in range(math.floor(low[1] / pitch), math.ceil(high[1] / pitch)):
                cell = poly
                for axis, k in ((0, i), (1, j)):
                    cell = clip(clip(cell, axis, k * pitch, True), axis, (k + 1) * pitch, False) if len(cell) > 2 else cell
                points = [place(*p) for p in cell]
                for a, b in zip(points[1:], points[2:]):
                    n = shape.cross(shape.sub(a, points[0]), shape.sub(b, points[0]))
                    if math.hypot(*n) < 1e-9:
                        continue
                    first = len(part.v)
                    part.v += [points[0], a, b] if sum(u * v for u, v in zip(n, outward)) > 0 else [points[0], b, a]
                    part.t.append((first, first + 1, first + 2))
    return part


def box(x0, x1, y0, y1):
    """A rectangle."""
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def balkenkreuz(half, bar, white, edge):
    """Bars, white angles and thin black edges of a cross, open at its ends, as rectangles about its middle."""
    b, w, e = bar / 2, bar / 2 + white, bar / 2 + white + edge
    black, light = [box(-half, half, -b, b), box(-b, b, b, half), box(-b, b, -half, -b)], []
    for i in (1, -1):
        for j in (1, -1):
            turn = lambda x0, x1, y0, y1, i=i, j=j: box(*sorted((i * x0, i * x1)), *sorted((j * y0, j * y1)))
            light += [turn(b, half, b, w), turn(b, w, w, half)]
            black += [turn(w, half, w, e), turn(w, e, e, half)]
    return black, light


def hakenkreuz(size, border):
    """The black arms on their own white outline, standing on one corner, as the square about its middle."""
    unit = (size - 2 * border) / 5
    turned = lambda p, k: p if k == 0 else turned((p[1], -p[0]), k - 1)
    arm = lambda g: [box(-unit / 2 - g, unit / 2 + g, 0.0, 2.5 * unit + g), box(unit / 2, 2.5 * unit + g, 1.5 * unit - g, 2.5 * unit + g)]
    lean = lambda p: ((p[0] - p[1]) / math.sqrt(2), (p[0] + p[1]) / math.sqrt(2))
    return [[[lean(turned(p, k)) for p in piece] for k in range(4) for piece in arm(g)] for g in (0.0, border)]


def number(inset):
    """The figures 1 and 2 about station CODE, drawn `inset` inside their outline. The top of the 1 is hidden by damage: ASSUMED."""
    i, out = inset, []
    out.append(box(4.150 + i, 4.266 - i, -0.036 + i, 0.600 - i))
    out.append([(4.027 + i, 0.320 + 2.37 * i), (4.150 + i, 0.437 + 2.37 * i), (4.150 + i, 0.600 - i), (4.027 + i, 0.478 - 0.4 * i)])
    cx, cz, outer, inner = 4.550, 0.378, 0.226 - i, 0.118 + i
    spot = lambda r, a: (cx + r * math.cos(a), cz + r * math.sin(a))
    low = math.radians(-53)
    turns = [math.pi - i / 0.17 + (low - math.pi + i / 0.17) * k / 36 for k in range(37)]
    out += [[spot(inner, a), spot(outer, a), spot(outer, b), spot(inner, b)] for a, b in zip(turns, turns[1:])]
    along = lambda p, z: (p[0] - (p[1] - z) * 0.80 / 0.60, z)
    out.append([spot(inner, low), spot(outer, low), along(spot(outer, low), 0.085 - i), along(spot(inner, low), 0.085 - i)])
    out.append([(4.335 + i, -0.028 + i), (4.780 - i, -0.028 + i), (4.780 - i, 0.085 - i), (4.335 + i, 0.085 - i)])
    return out


def marks():
    """Every marking, in the order it lies on the paint."""
    out = []
    shift = lambda polygons, s, z: [[(s + u, z + v) for u, v in p] for p in polygons]
    for side, word in ((1, "Right"), (-1, "Left")):
        # What is read from left to right runs aft on the port side and forward on the other.
        read = lambda polygons, middle, side=side: polygons if side < 0 else [[(2 * middle - u, v) for u, v in p] for p in polygons]
        away = (side, 0.0, 0.0)
        black, white = balkenkreuz(0.457, 0.217, 0.122, 0.024)
        # The hull narrows below: the lower arm ends where the photograph shows it.
        fit = lambda polygons: [[(s, max(-0.095, min(0.757, z))) for s, z in p] for p in shift(polygons, *CROSS)]
        out += [lay(f"{word}CrossBlack", "MarkBlack", fit(black), hull(side, 1), away), lay(f"{word}CrossWhite", "MarkWhite", fit(white), hull(side, 1), away)]
        out += [lay(f"{word}NumberWhite", "MarkWhite", read(number(0.0), CODE), hull(side, 1), away), lay(f"{word}NumberBlack", "MarkBlack", read(number(0.018), CODE), hull(side, 2), away)]
        black, white = hakenkreuz(FIN[2], 0.014)
        out += [lay(f"{word}FinWhite", "MarkWhite", read(shift(white, *FIN[:2]), FIN[0]), fin_side(side, 1), away), lay(f"{word}FinBlack", "MarkBlack", read(shift(black, *FIN[:2]), FIN[0]), fin_side(side, 2), away)]
        for surface, name, sizes in ((1, "Upper", (0.50, 0.25, 0.05, 0.022)), (-1, "Lower", (0.42, 0.20, 0.11, 0.022))):
            black, white = balkenkreuz(*sizes)
            for shade, polygons in (("Black", black), ("White", white)):
                out.append(lay(f"{word}{name}Cross{shade}", f"Mark{shade}", shift(polygons, *(WING if surface > 0 else WING_LOW)), wing_side(side, surface, 1), (0.0, 0.0, surface)))
    corner = [(4.894, 0.721), (4.799, 0.568), (4.989, 0.568)]  # PHOTO: white outline, port side; any figures inside it cannot be read
    middle = [sum(p[k] for p in corner) / 3 for k in (0, 1)]
    inner = [tuple(m + (c - m) * 0.60 for c, m in zip(p, middle)) for p in corner]
    ring = [[corner[k], corner[(k + 1) % 3], inner[(k + 1) % 3], inner[k]] for k in range(3)]
    return out + [lay("LeftFuelTriangle", "MarkWhite", ring, hull(-1, 1), (-1.0, 0.0, 0.0))]


def layer():
    """The livery's root layer over the shared airframe."""
    airframe.MATERIALS = {"MarkBlack": (BLACK, 0.0, 0.65, 1, 0), "MarkWhite": (WHITE, 0.0, 0.6, 1, 0)}
    own = airframe.materials().split("    {\n", 1)[1]
    count, parts = [0], marks()
    for part in parts:
        part.faces = airframe.skin.faces(part)
    meshes = airframe.write_tree(airframe.tree(parts), 1, count)
    print(count[0], "triangles in the markings")
    return f'''#usda 1.0
(
    defaultPrim = "BF109E4"
    doc = "Generated by vehicles/bf109e4/tools/liveries.py; do not edit."
    metersPerUnit = 1
    subLayers = [@bf109e4_airframe.usda@]
    upAxis = "Z"
)

over "BF109E4"
{{
    over "Materials"
    {{
{own}{meshes}}}
'''


def entry():
    """The catalogue entry."""
    paint = airframe.MATERIALS
    return {"id": "black_12", "name": "Black 12, Manston, 27 November 1940", "variant": "Messerschmitt Bf 109 E-4", "serial_number": "4101", "tail_code": "12",
            "tactical_number": "12", "unit": "I. (Jagd)/LG 2", "pilot": "Wolfgang Teumer", "upper_surface_ana": "RLM 71 and RLM 02, assumed", "lower_surface_ana": "RLM 65, assumed",
            "flightgear_xml": "Models/Liveries/black_12.xml", "upper_rgb": list(paint["Skin"][0]), "lower_rgb": list(paint["SkinLower"][0]), "accent_rgb": list(YELLOW),
            "metallic": 0.0, "roughness": 0.62, "dlc_pack": None, "usd_root_layer": "usd/bf109e4_black_12.usda", "usd_sublayers": ["usd/bf109e4_airframe.usda"], "livery_spec_path": None}


def views():
    """Camera views; outside eyes are forward, right and down in metres. The pilot views use the seat eye the simulator gives the aircraft."""
    out = [{"id": "chase", "title": "Chase", "fov_y_deg": 52.0, "airframe": "external", "placement": {"kind": "chase", "back_m": 12.5, "up_m": 3.0}}]
    look = lambda key, title, fov, eye, target, **more: out.append({"id": key, "title": title, "fov_y_deg": float(fov), "airframe": "external",
                                                                    "placement": {"kind": "look_at", "eye_frd_m": eye, "target_frd_m": target, **more}})
    look("side_left", "Side Profile, Left", 30, [-1.9, -17.5, -0.3], [-1.9, 0.0, -0.3])
    look("side_right", "Side Profile, Right", 30, [-1.9, 17.5, -0.3], [-1.9, 0.0, -0.3])
    look("rear_quarter", "Rear Quarter, Left", 38, [-9.5, -7.5, -1.6], [-1.2, 0.0, -0.2])
    look("front_quarter", "Front Quarter, Left, High", 38, [7.4, -7.4, -3.2], [-1.2, 0.0, 0.0])
    look("underside", "Underside", 40, [-1.6, 0.0, 14.0], [-1.6, 0.0, 0.0], up_frd=[1.0, 0.0, 0.0])
    look("top_down", "Planform", 40, [-1.6, 0.0, -14.0], [-1.6, 0.0, 0.0], up_frd=[1.0, 0.0, 0.0])
    look("canopy", "Hood Close-up", 34, [-0.3, -3.9, -1.6], [-0.9, 0.0, -0.6])
    look("cowling", "Cowling Close-up", 36, [4.4, -3.4, 0.2], [1.2, 0.0, 0.0])
    for key, title, fov, pitch in (("pilot_eye", "Pilot eye", 65, -8), ("cockpit_panel", "Instrument panel", 50, -36)):
        out.append({"id": key, "title": title, "fov_y_deg": float(fov), "airframe": "pilot_eye", "placement": {"kind": "cockpit_look", "yaw_deg": 0.0, "pitch_deg": float(pitch)}})
    return {"schema_version": 1, "views": out}


def landmarks():
    """Stations shared by the drawn model and the flight model."""
    inch = lambda metres: round(metres / 0.0254, 2)
    _, _, axle, down, _, _ = details.leg_axes()
    hub = [a + details.STATIC * d for a, d in zip(axle, down)]
    box = lambda path: {"rule": "prim_box_centre", "prim_path": f"/BF109E4/{path}"}
    source = "design/photo_solution.json: main wheels on two photographs, struts unloaded"
    wheel = lambda side: {"name": f"{side} main axle", "station_in": inch(shape.ORIGIN_S - hub[1]), "source": source, "feature": box(f"Gear/{side.capitalize()}Wheel")}
    return {"source_station_offset_in": 0.0, "source_frame": "x inches aft of the spinner nose, y inches right, z inches above the propeller axis.",
            "height": {"feature": box("Gear/LeftWheel"), "structural_up_in": inch(hub[2]), "source": source},
            "landmarks": [wheel("left"), wheel("right"), {"name": "tail wheel axle", "station_in": inch(details.TAIL_AXLE[1]), "source": "design/photo_solution.json", "feature": box("Gear/TailWheel")}]}


def put(path, doc):
    """Writes one document with LF line endings."""
    full = ROOT / path
    full.parent.mkdir(parents=True, exist_ok=True)
    with open(full, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(doc if isinstance(doc, str) else json.dumps(doc, indent=2, ensure_ascii=False) + "\n")


def main():
    """Writes every document."""
    row = entry()
    put("Liveries/catalog.json", {"schema_version": 1, "aircraft_id": "bf109e4", "family": "bf109", "family_name": "Messerschmitt Bf 109", "flightgear_set_file": "bf109e4-set.xml",
                                  "default_livery": "black_12", "dlc_mount_point": "dlc/liveries/bf109e4", "liveries": [row]})
    lines = "".join(f'        <{k} type="string">{", ".join(map(str, v)) if isinstance(v, list) else v}</{k}>\n' for k, v in row.items() if isinstance(v, (str, list)) and not k.startswith("usd"))
    put(row["flightgear_xml"], f'<?xml version="1.0" encoding="UTF-8"?>\n<PropertyList>\n  <sim>\n    <model>\n      <livery>\n{lines}      </livery>\n    </model>\n  </sim>\n</PropertyList>\n')
    put("views/cameras.json", views())
    put("geometry/landmarks.json", landmarks())
    put("usd/bf109e4_black_12.usda", layer())


if __name__ == "__main__":
    main()
