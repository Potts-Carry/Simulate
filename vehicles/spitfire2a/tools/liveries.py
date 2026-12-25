#!/usr/bin/env python3
"""Writes the P7666 livery layer over the shared airframe, with its catalogue entry.

Marking positions were read from the wartime photograph w02 laid on the model (tools/unwrap_photos.py) and are listed in
design/p7666_markings.json together with what could not be read. Colours are named standards with approximate RGB.
"""
import json
import math
import pathlib

import airframe
import paint
import shape
from paint import both, circle, polygon, side_map, plan_map, stroke, union

ROOT = pathlib.Path(__file__).resolve().parent.parent
READ = json.loads((ROOT / "design" / "p7666_markings.json").read_text(encoding="utf-8"))
SKY, NIGHT = airframe.SKY, (0.012, 0.012, 0.013)
COLOURS = {"MarkRed": (0.200, 0.030, 0.020), "MarkWhite": (0.72, 0.72, 0.68), "MarkBlue": (0.018, 0.030, 0.075), "MarkYellow": (0.66, 0.33, 0.025),
           "MarkGrey": (0.235, 0.265, 0.270), "MarkSky": SKY, "MarkBlack": NIGHT}
SERIF = {  # strokes in a box one unit high; the width of each letter is read from w02
    "O": [[(0.5 + 0.5 * math.sin(a / 8 * math.pi), 0.5 + 0.5 * math.cos(a / 8 * math.pi)) for a in range(17)]],
    "B": [[(0.15, 0), (0.15, 1)], [(0, 1), (0.6, 1), (0.85, 0.88), (0.85, 0.66), (0.6, 0.54), (0.15, 0.54)], [(0.6, 0.54), (0.95, 0.42), (1, 0.2), (0.7, 0), (0, 0)]],
    "S": [[(0.95, 0.76), (0.85, 0.94), (0.5, 1), (0.15, 0.92), (0.1, 0.7), (0.3, 0.56), (0.75, 0.44), (0.95, 0.27), (0.85, 0.07), (0.5, 0), (0.12, 0.06), (0.03, 0.26)]],
    "E": [[(0.15, 0), (0.15, 1)], [(0, 1), (0.95, 1), (0.95, 0.82)], [(0.15, 0.53), (0.7, 0.53)], [(0, 0), (0.95, 0), (1, 0.2)]],
    "R": [[(0.15, 0), (0.15, 1)], [(0, 0), (0.32, 0)], [(0, 1), (0.6, 1), (0.85, 0.88), (0.85, 0.62), (0.6, 0.5), (0.15, 0.5)], [(0.5, 0.5), (0.9, 0), (1.05, 0)]],
    "V": [[(0.1, 1), (0.5, 0), (0.9, 1)], [(-0.05, 1), (0.25, 1)], [(0.75, 1), (1.05, 1)]],
    "C": [[(0.97, 0.75), (0.8, 0.95), (0.5, 1), (0.2, 0.9), (0.03, 0.65), (0.03, 0.35), (0.2, 0.1), (0.5, 0), (0.8, 0.05), (0.97, 0.25)]],
    "P": [[(0.15, 0), (0.15, 1)], [(0, 0), (0.32, 0)], [(0, 1), (0.6, 1), (0.88, 0.88), (0.88, 0.58), (0.6, 0.46), (0.15, 0.46)]],
}
STENCIL = {  # the serial's characters, metres from their lower left corner, height 0.205; the breaks are in w02
    "P": ([[(0.018, 0.018), (0.018, 0.187)], [(0.058, 0.187), (0.095, 0.187), (0.107, 0.172), (0.107, 0.122), (0.095, 0.107), (0.058, 0.107)]]),
    "7": ([[(0.018, 0.187), (0.112, 0.187)], [(0.100, 0.152), (0.050, 0.018)]]),
    "6": ([[(0.107, 0.160), (0.090, 0.187), (0.045, 0.187), (0.020, 0.160), (0.018, 0.045), (0.040, 0.018), (0.085, 0.018), (0.107, 0.045), (0.107, 0.085), (0.088, 0.108), (0.058, 0.108)]]),
}


def box(u0, v0, u1, v1):
    """An upright rectangle."""
    return polygon([(u0, v0), (u1, v0), (u1, v1), (u0, v1)])


def lines(rows, width):
    """Several strokes of one width."""
    return union(*(stroke(points, width) for points in rows))


def codes(starboard=False):
    """E, B and Z: read on the port side; to starboard the same letters in the order INFERRED from sister aircraft."""
    e, b, z = READ["codes"]["E"], READ["codes"]["B"], READ["codes"]["Z"]
    w = e["stroke"]
    letter_e = union(box(e["s"][0], e["z"][0], e["s"][0] + w, e["z"][1]), box(e["s"][0], e["z"][1] - w, e["s"][1], e["z"][1]),
                     box(e["s"][0], e["bar_z"][0], e["bar_s"], e["bar_z"][1]), box(e["s"][0], e["z"][0], e["s"][1], e["z"][0] + w))
    s0, s1, z0, z1, h = *b["s"], *b["z"], w / 2
    bowl = lambda low, high, right: stroke([(s0 + h, high - h), (right - 0.11, high - h), (right - h, high - 0.13), (right - h, low + 0.13), (right - 0.11, low + h), (s0 + h, low + h)], w)
    letter_b = both(box(s0, z0, s1, z1), union(box(s0, z0, s0 + w, z1), bowl(-w / 2, z1, s1 - 0.02), bowl(z0, w / 2, s1)))
    letter_z = polygon([tuple(p) for p in z["outline"]])
    if not starboard:
        return union(letter_e, letter_b, letter_z)
    place = READ["codes_starboard"]
    first = {"E": e["s"][0], "B": s0, "Z": min(p[0] for p in z["outline"])}
    def moved(letter, name):
        """The letter with its left edge at a new station, reading forward along the starboard side."""
        spot = place[name]
        return lambda u, v: letter(first[name] + (spot["left_s"] - u) / spot["narrow"], v - spot["up"])
    return union(moved(letter_e, "E"), moved(letter_b, "B"), moved(letter_z, "Z"))


def lettering():
    """OBSERVER CORPS, each letter in the width read from w02."""
    out = []
    for word in READ["lettering"]["words"]:
        for letter, (a, b) in zip(word["text"], word["letters"]):
            low, high = word["z"]
            rows = [[(a + 0.004 + u * (b - a - 0.008), low + 0.004 + v * (high - low - 0.008)) for u, v in row] for row in SERIF[letter]]
            out.append(lines(rows, 0.0085))
    return union(*out)


def serial(starboard):
    """P7666 without the characters under the Sky band."""
    row, out = READ["serial"], []
    for k, letter in enumerate(row["text"]):
        start = row["s"] + k * row["pitch"]
        far = row["s"] + 4 * row["pitch"] + 0.125
        place = (lambda u, start=start: far - (start - row["s"]) - u) if starboard else (lambda u, start=start: start + u)
        out.append(lines([[(place(u), row["z"] + v) for u, v in points] for points in STENCIL[letter]], 0.034))
    return union(*out)


def victories():
    """Two small swastikas as the airframe carried them for claimed victories."""
    out, mark = [], READ["victory_marks"]
    a, turn = mark["arm"], math.radians(mark["turn_deg"])
    for s, z in mark["centres"]:
        place = lambda u, v: (s + u * math.cos(turn) - v * math.sin(turn), z + u * math.sin(turn) + v * math.cos(turn))
        for k in range(4):
            c, d = [(0, 1), (1, 0), (0, -1), (-1, 0)][k], [(1, 0), (0, -1), (-1, 0), (0, 1)][k]
            out.append(stroke([place(0, 0), place(a * c[0], a * c[1]), place(a * (c[0] + d[0]), a * (c[1] + d[1]))], mark["stroke"]))
    return union(*out)


def crest():
    """The badge: white ring, sky, dark ground and a standing figure with one arm raised, as far as w02 and w03 show it."""
    s, z, r = READ["crest"]["s"], READ["crest"]["z"], READ["crest"]["radius"]
    inner = circle(s, z, READ["crest"]["inner_radius"])
    man = union(circle(s - 0.018, z + 0.030, 0.011), stroke([(s - 0.018, z + 0.010), (s - 0.016, z - 0.030)], 0.022), stroke([(s - 0.022, z - 0.03), (s - 0.028, z - 0.075)], 0.010),
                stroke([(s - 0.012, z - 0.03), (s - 0.006, z - 0.075)], 0.010), stroke([(s - 0.022, z + 0.010), (s - 0.045, z + 0.022), (s - 0.046, z + 0.045)], 0.009))
    ground = polygon([(s - 0.2, z + 0.03), (s - 0.05, z - 0.01), (s + 0.02, z - 0.035), (s + 0.2, z - 0.03), (s + 0.2, z - 0.2), (s - 0.2, z - 0.2)])
    return [("MarkWhite", both(inner, man)), ("MarkBlack", both(inner, ground)), ("MarkGrey", inner), ("MarkWhite", circle(s, z, r))]


def roundel(u, v, rings, to_map, side):
    """Concentric rings, smallest first, so that each takes what the last left."""
    return [(material, circle(u, v, radius), to_map, side, 0.05, paint.PAINTS) for material, radius in rings]


def markings(parts):
    """Every marking as pieces of the painted skin."""
    by_name, out = {p.name: p for p in parts}, []
    hull = by_name["Fuselage/Hull"]
    ready = paint.PAINTS
    job = lambda material, f, side, step: (material, f, side_map, side, step, ready)
    port = [job("MarkWhite", lettering(), -1, 0.004), job("MarkWhite", victories(), -1, 0.005)] + [job(m, f, -1, 0.004 if k == 0 else 0.02) for k, (m, f) in enumerate(crest())] + [job("MarkGrey", codes(), -1, 0.05)]
    band = job("MarkSky", box(READ["band"]["s"][0], -2, READ["band"]["s"][1], 2), 0, 0.05)
    mark = READ["hull_roundel"]
    rounds = [r for side in (-1, 1) for r in roundel(mark["s"], mark["z"], list(zip(("MarkRed", "MarkWhite", "MarkBlue", "MarkYellow"), mark["radii"])), side_map, side)]
    out += paint.lifted(hull, "Hull", [band] + rounds + port + [job("MarkGrey", codes(True), 1, 0.05), job("MarkBlack", serial(False), -1, 0.02), job("MarkBlack", serial(True), 1, 0.02)])
    for word, starboard in (("Left", False), ("Right", True)):  # the letters run on over the wing-root fillet
        out += paint.lifted(by_name[f"Wing/{word}Fillet"], f"{word}Fillet", [("MarkGrey", codes(starboard), side_map, 0, 0.05, (None, "SkinBrown"))])
    flash, low, high = READ["fin_flash"], *READ["fin_flash"]["z"]
    stripes = [job(m, box(a, low, b, high), 0, 0.05) for m, a, b in zip(("MarkRed", "MarkWhite", "MarkBlue"), flash["edges"], flash["edges"][1:])]
    out += paint.lifted(by_name["Tail/Fin"], "Fin", stripes)
    top, under = READ["wing_roundel_upper"], READ["wing_roundel_lower"]
    for word, side in (("Left", -1), ("Right", 1)):
        panel = by_name[f"Wing/{word}Panel"]
        upper = [(m, circle(top["x"], top["s"], r), plan_map, 0, 0.05, (None, "SkinBrown")) for m, r in zip(("MarkRed", "MarkBlue"), top["radii"])]
        names = ("MarkRed", "MarkWhite", "MarkBlue") + (("MarkYellow",) if side < 0 else ())
        lower = [(m, circle(under["x"], under["s"], r), plan_map, 0, 0.05, ("SkinLower", "SkinPort")) for m, r in zip(names, under["radii"])]
        out += paint.lifted(panel, f"Wing{word}", upper + lower)
    return out


def layer(meshes):
    """The composed USD root."""
    colours = {"SkinPort": NIGHT, "Spinner": SKY}
    over = "".join(f'''        over "Mat{name}"
        {{
            over "PreviewSurface"
            {{
                color3f inputs:diffuseColor = {airframe.triple(rgb)}
            }}
        }}
''' for name, rgb in colours.items())
    airframe.MATERIALS = {name: (rgb, 0.0, 0.75, 1, 0) for name, rgb in COLOURS.items()}
    own = airframe.materials().split("    {\n", 1)[1]
    count = [0]
    body = airframe.write_tree(airframe.tree(meshes), 1, count)
    print(f"{count[0]} triangles of markings")
    return f'''#usda 1.0
(
    defaultPrim = "Spitfire2a"
    doc = "Generated by vehicles/spitfire2a/tools/liveries.py; do not edit."
    metersPerUnit = 1
    subLayers = [@spitfire2a_airframe.usda@]
    upAxis = "Z"
)

over "Spitfire2a"
{{
    over "Materials"
    {{
{over}{own}{body}}}
'''


def put(path, text):
    """Writes one file with LF line endings."""
    full = ROOT / path
    full.parent.mkdir(parents=True, exist_ok=True)
    with open(full, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def main():
    """Writes the layer, the catalogue and the set file's livery."""
    put("usd/spitfire2a_p7666.usda", layer(markings(shape.build("spinner_wartime"))))
    entry = {"id": "p7666", "name": "P7666 EB-Z Observer Corps, January 1941", "variant": "Supermarine Spitfire Mk IIa", "serial_number": "P7666", "tail_code": "EB-Z", "tactical_number": "Z",
             "unit": "No. 41 Squadron RAF", "pilot": "none", "upper_surface_ana": "Dark Green and Dark Earth, approximate", "lower_surface_ana": "Sky, port wing Night, approximate",
             "flightgear_xml": "Models/Liveries/p7666.xml", "upper_rgb": list(airframe.GREEN), "lower_rgb": list(SKY), "accent_rgb": list(airframe.EARTH), "metallic": 0.0, "roughness": 0.8,
             "dlc_pack": None, "usd_root_layer": "usd/spitfire2a_p7666.usda", "usd_sublayers": ["usd/spitfire2a_airframe.usda"], "livery_spec_path": None}
    catalog = {"schema_version": 1, "aircraft_id": "spitfire2a", "family": "spitfire", "family_name": "Supermarine Spitfire", "flightgear_set_file": "spitfire2a-set.xml",
               "default_livery": "p7666", "dlc_mount_point": "dlc/liveries/spitfire2a", "liveries": [entry]}
    put("Liveries/catalog.json", json.dumps(catalog, indent=2) + "\n")
    rows = "".join(f'        <{k} type="string">{", ".join(map(str, v)) if isinstance(v, list) else v}</{k}>\n' for k, v in entry.items() if isinstance(v, (str, list)) and not k.startswith("usd"))
    put(entry["flightgear_xml"], f'<?xml version="1.0" encoding="UTF-8"?>\n<PropertyList>\n  <sim>\n    <model>\n      <livery>\n{rows}      </livery>\n    </model>\n  </sim>\n</PropertyList>\n')


if __name__ == "__main__":
    main()
