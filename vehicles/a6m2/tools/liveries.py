#!/usr/bin/env python3
"""Writes the two livery layers, the catalogue, camera views and landmarks.

Both liveries show c/n 4593: as captured in June 1942, and as repaired and tested by the US Navy.
Photographs are monochrome, so colours are named standards with approximate RGB, not measurements.
"""
import json
import math
import pathlib

import airframe
import shape

ROOT = pathlib.Path(__file__).resolve().parent.parent
WING_MARK, HULL_MARK = (4.95, 2.62, 0.50), (4.90, 0.14, 0.425)  # x, s, radius; s, z, radius: photo rays
GREY, GREY_RGB = "Mitsubishi overall grey, approximate", (0.42, 0.43, 0.38)
COWL_RGB = (0.012, 0.014, 0.018)
BLUE, BLUE_RGB = "US Navy non-specular blue gray, approximate", (0.18, 0.23, 0.28)
LIGHT, LIGHT_RGB = "US Navy non-specular light gray, approximate", (0.50, 0.51, 0.50)
RED, NAVY, WHITE = (0.42, 0.018, 0.018), (0.012, 0.022, 0.075), (0.80, 0.80, 0.78)


def wing_point(side, lower, lift):
    """Maps insignia plane coordinates to a point just off the wing skin."""
    x0, s0, _ = WING_MARK

    def place(u, v):
        x, s = x0 + u, s0 - v
        ring = shape.section(x, 1, count=60)
        half = ring[60:-1] if lower else ring[60::-1]
        y = shape.ORIGIN_S - s
        for a, b in zip(half, half[1:]):
            if b[1] <= y <= a[1]:
                z = a[2] + (b[2] - a[2]) * (a[1] - y) / max(a[1] - b[1], 1e-9)
                return (side * x, y, z + (-lift if lower else lift))
        end = half[-1] if y < half[-1][1] else half[0]
        return (side * x, end[1], end[2])

    return place


def hull_point(side, lift):
    """Maps insignia plane coordinates to a point just off the fuselage side."""
    s0, z0, _ = HULL_MARK

    def place(u, v):
        s, z = s0 - side * u, z0 + v
        f = s / shape.LENGTH
        top, bottom, half = shape.lerp(shape.TOP, f), shape.lerp(shape.BOTTOM, f), shape.lerp(shape.WIDTH, f) * shape.LENGTH
        t = (z - (top + bottom) / 2) / ((top - bottom) / 2)
        out = math.sqrt(max(0.0, 1 - t * t))
        normal = (out / half, t / ((top - bottom) / 2))  # of the elliptical section
        rise = lift / math.hypot(*normal)
        return (side * (half * out + rise * normal[0]), shape.ORIGIN_S - s, z + rise * normal[1])

    return place


def disc(name, material, place, radius, rings):
    """A disc laid on the skin."""
    part, spokes = shape.Part(name, "cabin_exterior", material), 80
    grid = []
    for i in range(rings + 1):
        r = radius * math.sin(math.pi / 2 * i / rings)  # closer toward the rim, where the hull curls over
        turns = [2 * math.pi * (j % spokes) / spokes for j in range(spokes + 1)]
        grid.append([place(r * math.sin(a), r * math.cos(a)) for a in turns])
    part.grid(grid)
    return part


def star(name, material, place, radius, steps):
    """A five-pointed star laid on the skin: ten triangles in even small steps, so that its long arms follow the curve."""
    part = shape.Part(name, "cabin_exterior", material)
    corner = [((radius if k % 2 == 0 else radius * 0.381966), math.pi * k / 5) for k in range(10)]
    corner = [(r * math.sin(a), r * math.cos(a)) for r, a in corner]
    for p, q in zip(corner, corner[1:] + corner[:1]):
        at = lambda i, j: place(p[0] * (i - j) / steps + q[0] * j / steps, p[1] * (i - j) / steps + q[1] * j / steps)
        first = len(part.v)
        part.v += [at(i, j) for i in range(steps + 1) for j in range(i + 1)]
        spot = lambda i, j: first + i * (i + 1) // 2 + j
        for i in range(steps):
            for j in range(i + 1):
                part.t.append((spot(i, j), spot(i + 1, j), spot(i + 1, j + 1)))
                if j < i:
                    part.t.append((spot(i, j), spot(i + 1, j + 1), spot(i, j + 1)))
    return part


def marks(us_marking):
    """The six national markings."""
    out = []
    spots = [(f"Wing{w}{'Right' if s > 0 else 'Left'}", wing_point, (s, w == "Lower"), WING_MARK[2]) for s in (1, -1) for w in ("Upper", "Lower")]
    spots += [(f"Hull{'Right' if s > 0 else 'Left'}", hull_point, (s,), HULL_MARK[2]) for s in (1, -1)]
    for name, build, args, radius in spots:
        fine = 36 if name.startswith("Hull") else 14
        out.append(disc(f"Markings/{name}Disc", "MarkNavy" if us_marking else "MarkRed", build(*args, 0.004), radius, fine))
        if us_marking:
            out.append(star(f"Markings/{name}Star", "MarkWhite", build(*args, 0.008), radius, fine))
    return out


def layer(us_marking, paint):
    """One composed USD root over the shared airframe."""
    over = "".join(f'''        over "Mat{name}"
        {{
            over "PreviewSurface"
            {{
                color3f inputs:diffuseColor = {airframe.triple(rgb)}
            }}
        }}
''' for name, rgb in paint.items())
    colours = {"MarkNavy": NAVY, "MarkWhite": WHITE} if us_marking else {"MarkRed": RED}
    airframe.MATERIALS = {name: (rgb, 0.0, 0.7, 1, 0) for name, rgb in colours.items()}
    own = airframe.materials().split("    {\n", 1)[1]
    meshes = airframe.write_tree(airframe.tree(marks(us_marking)), 1, [0])
    return f'''#usda 1.0
(
    defaultPrim = "A6M2"
    doc = "Generated by vehicles/a6m2/tools/liveries.py; do not edit."
    metersPerUnit = 1
    subLayers = [@a6m2_airframe.usda@]
    upAxis = "Z"
)

over "A6M2"
{{
    over "Materials"
    {{
{over}{own}{meshes}}}
'''


CAPTURED = {"Skin": GREY_RGB, "SkinLower": GREY_RGB, "Frame": GREY_RGB, "Cowl": COWL_RGB, "CowlLower": COWL_RGB, "Spinner": (0.45, 0.46, 0.46), "Blade": (0.45, 0.46, 0.46)}
TESTED = {"Skin": BLUE_RGB, "SkinLower": LIGHT_RGB, "Frame": BLUE_RGB, "Cowl": BLUE_RGB, "CowlLower": LIGHT_RGB}


def entry(key, name, unit, upper, lower, upper_rgb, lower_rgb, accent, code):
    """One catalogue entry."""
    return {"id": key, "name": name, "variant": "Mitsubishi A6M2 Model 21", "serial_number": "4593", "tail_code": code,
            "tactical_number": code, "unit": unit, "pilot": "Tadayoshi Koga" if key == "captured" else "none",
            "upper_surface_ana": upper, "lower_surface_ana": lower, "flightgear_xml": f"Models/Liveries/{key}.xml",
            "upper_rgb": list(upper_rgb), "lower_rgb": list(lower_rgb), "accent_rgb": list(accent), "metallic": 0.0, "roughness": 0.62,
            "dlc_pack": None, "usd_root_layer": f"usd/a6m2_{key}.usda", "usd_sublayers": ["usd/a6m2_airframe.usda"], "livery_spec_path": None}


def views():
    """Camera views; outside eyes are forward, right and down in metres. The pilot views use the seat eye the simulator gives the aircraft."""
    out = []
    look = lambda key, title, fov, eye, target, **more: out.append({"id": key, "title": title, "fov_y_deg": float(fov), "airframe": "external",
                                                                    "placement": {"kind": "look_at", "eye_frd_m": eye, "target_frd_m": target, **more}})
    out.append({"id": "chase", "title": "Chase", "fov_y_deg": 52.0, "airframe": "external", "placement": {"kind": "chase", "back_m": 15.0, "up_m": 3.6}})
    look("side_right", "Side Profile, Right", 30, [-1.9, 21.0, -0.2], [-1.9, 0.0, -0.2])
    look("rear_quarter", "Rear Quarter, Right", 38, [-11.0, 9.0, -1.6], [-1.0, 0.0, -0.1])
    look("front_quarter", "Front Quarter, Right, High", 38, [9.0, 9.0, -4.0], [-1.4, 0.0, 0.0])
    look("underside", "Underside", 40, [-1.5, 0.0, 17.0], [-1.5, 0.0, 0.0], up_frd=[1.0, 0.0, 0.0])
    look("top_down", "Planform", 40, [-1.5, 0.0, -17.0], [-1.5, 0.0, 0.0], up_frd=[1.0, 0.0, 0.0])
    look("canopy", "Canopy Close-up", 34, [-0.7, 4.2, -1.6], [-1.0, 0.0, -0.7])
    look("cowling", "Cowling Close-up", 36, [5.0, -3.4, 0.4], [1.4, 0.0, 0.1])
    aboard = lambda key, title, fov, pitch: out.append({"id": key, "title": title, "fov_y_deg": float(fov), "airframe": "pilot_eye",
                                                        "placement": {"kind": "cockpit_look", "yaw_deg": 0.0, "pitch_deg": float(pitch)}})
    aboard("pilot_eye", "Pilot eye", 65, -10)
    aboard("cockpit_panel", "Instrument panel", 50, -36)
    return {"schema_version": 1, "views": out}


def landmarks():
    """Stations shared by the drawn model and the flight model."""
    box = lambda path: {"rule": "prim_box_centre", "prim_path": f"/A6M2/{path}"}
    source = "design/photo_solution.json: main wheel from tyre contact and cover boss on two photographs"
    from details import AXLE
    inch = lambda metres: round(metres / 0.0254, 2)
    wheel = lambda side: {"name": f"{side} main axle", "station_in": inch(AXLE[1]), "source": source, "feature": box(f"Gear/{side.capitalize()}Hub")}
    return {"source_station_offset_in": 0.0, "source_frame": "x inches aft of the spinner tip, y inches right, z inches above the propeller axis.",
            "height": {"feature": box("Gear/LeftHub"), "structural_up_in": inch(AXLE[2]), "source": source},
            "landmarks": [wheel("left"), wheel("right"), {"name": "tail wheel axle", "station_in": inch(8.66), "source": "photograph langley", "feature": box("Gear/TailTyre")}]}


def main():
    """Writes every document with LF line endings."""
    def put(path, doc):
        full = ROOT / path
        full.parent.mkdir(parents=True, exist_ok=True)
        text = doc if isinstance(doc, str) else json.dumps(doc, indent=2, ensure_ascii=False) + "\n"
        with open(full, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)

    entries = [entry("captured", "As captured, June 1942", "Ryujo fighter unit, Imperial Japanese Navy", GREY, GREY, GREY_RGB, GREY_RGB, COWL_RGB, "DI-108"),
               entry("us_test", "Repaired, US Navy tests, 1942 to 1943", "US Navy, San Diego; NACA Langley", BLUE, LIGHT, BLUE_RGB, LIGHT_RGB, NAVY, "none")]
    put("usd/a6m2_captured.usda", layer(False, CAPTURED))
    put("usd/a6m2_us_test.usda", layer(True, TESTED))
    put("Liveries/catalog.json", {"schema_version": 1, "aircraft_id": "a6m2", "family": "zero", "family_name": "Mitsubishi A6M Zero", "flightgear_set_file": "a6m2-set.xml",
                                  "default_livery": "us_test", "dlc_mount_point": "dlc/liveries/a6m2", "liveries": entries})
    for e in entries:
        rows = "".join(f'        <{k} type="string">{", ".join(map(str, v)) if isinstance(v, list) else v}</{k}>\n' for k, v in e.items() if isinstance(v, (str, list)) and not k.startswith("usd"))
        put(e["flightgear_xml"], f'<?xml version="1.0" encoding="UTF-8"?>\n<PropertyList>\n  <sim>\n    <model>\n      <livery>\n{rows}      </livery>\n    </model>\n  </sim>\n</PropertyList>\n')
    put("views/cameras.json", views())
    put("geometry/landmarks.json", landmarks())


if __name__ == "__main__":
    main()
