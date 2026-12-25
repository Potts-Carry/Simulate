#!/usr/bin/env python3
"""Measures the generated aircraft against the photograph picks and writes design/photo_comparison.json.

`placed` features were put where these photographs show them, so they only check the generator.
`independent` ones come from printed dimensions or the ONI outlines, so their error is a real one.
"""
import json
import math
import pathlib

import canopy
import details
import shape

DESIGN = pathlib.Path(__file__).resolve().parent.parent / "design"


def features():
    """Model points, metres: x right, s aft of the spinner tip, z above the propeller axis."""
    wing = {p.name.split("/")[1]: p for p in shape.wing(1)}
    aft = lambda p: (p[0], shape.ORIGIN_S - p[1], p[2])
    trail = lambda y: aft(shape.section(y, 1)[0])
    hinge = [aft(p) for p in wing["RightAileron"].hinge]
    tail = [aft(p) for p in shape.tailplane(1)[0].v]
    tyre = [aft(p) for part in details.main_gear(1) if part.name.endswith("Tyre") for p in part.v]
    tilt = math.atan2(1.75 - 0.428, 8.592 - 1.97)  # three-point attitude: the tyre meets the ground aft of its axle
    peak = max((aft(p) for part in shape.fin() for p in part.v), key=lambda p: p[2])
    rail = lambda s: (canopy.point(s, 0.0)[0], s, canopy.SILL_STEP)
    slot = shape.FIREWALL * shape.LENGTH
    return {
        "SPIN": ("independent", (0, 0, 0)), "TCONE": ("independent", (0, shape.LENGTH, 0)),
        "RH_TOP": ("placed", (0, 7.98, peak[2])), "WSFOOT": ("placed", (0, canopy.FLAT_FOOT[1], canopy.FLAT_FOOT[2])),
        "MAST": ("placed", (0, 4.221, 1.11)), "HOOD_RB_R": ("placed", rail(canopy.HOOD[2] + 0.018)), "RAIL_F_R": ("placed", rail(canopy.HOOD[0] - 0.018)),
        "SLOT_T_R": ("independent", (0.343, slot, shape.hull_height(0.343, slot))),
        "AIL_I_R": ("independent", trail(shape.AILERON[0])), "AIL_O_R": ("independent", trail(shape.AILERON[1])),
        "AILH_I_R": ("placed", hinge[0]), "AILH_O_R": ("placed", hinge[1]),
        "WTIP_R": ("independent", max((aft(p) for p in wing["RightFoldingTip"].v), key=lambda p: p[0])),
        "HTIP_R": ("independent", max(tail, key=lambda p: p[0])), "WHEEL_R": ("placed", max(tyre, key=lambda p: p[1] * math.sin(tilt) - p[2] * math.cos(tilt))),
    }


def project(camera, size, point):
    """Pixel position of a model point; the camera is a rotation vector, offset, log focal and centre."""
    r, t, focal = camera[:3], camera[3:6], math.exp(camera[6]) * size[0]
    angle = math.sqrt(sum(c * c for c in r))
    turned = details.turn(point, (0, 0, 0), tuple(c / angle for c in r), angle)
    x, y, z = (a + b for a, b in zip(turned, t))
    return x / z * focal + size[0] / 2 + camera[7] * 100, y / z * focal + size[1] / 2 + camera[8] * 100


def main():
    """Writes the table and prints it."""
    solved = json.loads((DESIGN / "photo_solution.json").read_text(encoding="utf-8"))
    picks = {p["id"]: p for p in json.loads((DESIGN / "photo_landmarks.json").read_text(encoding="utf-8"))["photos"]}
    origin, rows, pixels = solved["frame_origin_m"], [], {}
    for name, (kind, (x, s, z)) in features().items():
        px, py, pz = solved["points_from_spinner_tip_m"][name]
        want = (px, -py, pz + shape.PITCH * py)
        error = [round((a - b) * 1000) for a, b in zip((x, s, z), want)]
        rows.append({"feature": name, "kind": kind, "model_minus_photo_mm": {"out": error[0], "aft": error[1], "up": error[2]}})
        print(f"{name:10} {kind:12} out {error[0]:5} aft {error[1]:5} up {error[2]:5} mm")
        place = (x + origin[0], -s + origin[1], z + shape.PITCH * s + origin[2])
        for key, shot in solved["photos"].items():
            if name in picks[key]["picks"] and "excluded" not in picks[key]["picks"][name]:
                u, v = project(shot["camera"], picks[key]["size"], place)
                a, b = picks[key]["picks"][name]["pixel"]
                pixels.setdefault(key, {})[name] = [round(u - a, 1), round(v - b, 1)]
    for key, found in pixels.items():
        rms = math.sqrt(sum(a * a + b * b for a, b in found.values()) / (2 * len(found)))
        print(f"{key:8} model against picks, {len(found)} features: rms {rms:.1f} px per axis of {picks[key]['size'][0]} px width; {found}")
    out = {"basis": "fitted", "note": "Solved photo length is 9.131 m and the model keeps the printed 9.05 m, so aft errors grow to about 80 mm at the tail.",
           "points": rows, "model_minus_pick_px": pixels}
    with open(DESIGN / "photo_comparison.json", "w", encoding="utf-8", newline="\n") as handle:
        handle.write(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
