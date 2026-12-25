"""Compares points of the exported mesh with the picks in every photograph; the cameras stay as solved.

Run: uv run --no-project --python 3.12 --with numpy --with usd-core python -B compare_photos.py [-v]
A row is the distance in millimetres at the point's depth, so it holds the error of the shape, the pick and the camera.
"""
import json
import pathlib
import sys

import numpy as np
from pxr import Usd, UsdGeom

ROOT = pathlib.Path(__file__).resolve().parent.parent
ORIGIN_S = 2.50


def points(stage):
    """World vertices of each mesh, by its path without the root."""
    cache, out = UsdGeom.XformCache(), {}
    for prim in stage.Traverse():
        if prim.IsA(UsdGeom.Mesh):
            p = np.array(UsdGeom.Mesh(prim).GetPointsAttr().Get(), float)
            m = np.array(cache.GetLocalToWorldTransform(prim))
            out[str(prim.GetPath()).split("/", 2)[2]] = p @ m[:3, :3] + m[3, :3]
    return out


def features(mesh):
    """Landmarks read off the mesh as extreme vertices along a direction (x right, y forward, z up)."""
    def far(part, *way, keep=None):
        p = np.concatenate([v for k, v in mesh.items() if k.startswith(part)])
        p = p[keep(p)] if keep else p
        return p[np.argmax(p @ np.array(way, float))]

    middle = lambda p: p * [0, 1, 1]
    out = {"SPIN": np.array([0.0, far("Propeller/Spinner", 0, 1, 0)[1], 0.0]), "RUDAFT": middle(far("Tail/Rudder", 0, -1, 0)), "RBOTF": middle(far("Tail/Rudder", 0, 0.8, -1)),
           "MASTT": middle(far("Fuselage/Mast", 0, 0, 1)), "RHORN": np.array([0.0, ORIGIN_S - 8.10, 1.258])}
    right = {"EXR": far("Fuselage/RightExhaustShroud", 1, -9, 0), "RADO": far("Wing/RightRadiator", 1, 0.6, -1), "RADI": far("Wing/RightRadiator", -1, 0.6, -1),
             "TIPF": far("Wing/RightTip", 0.2, 1, 0), "TIPR": far("Wing/RightTip", 0.6, -1, 0), "HTIP": far("Tail/RightElevator", 1, 0, 0), "STRL": far("Tail/RightStrut", 0, 0, -1),
             "RGL": far("Hood/HoodRear", 1, 0.2, -1), "WSL": far("Hood/Windscreen", 1, -1, -1)}
    for name, p in right.items():
        out[name + "_R"], out[name + "_L"] = p, p * [-1, 1, 1]
    return out


def main():
    mesh = features(points(Usd.Stage.Open(str(ROOT / "usd" / "bf109e4_airframe.usda"))))
    solved = json.loads((ROOT / "design" / "photo_solution.json").read_text(encoding="utf-8"))
    picks = {p["id"]: p["picks"] for p in json.loads((ROOT / "design" / "photo_landmarks.json").read_text(encoding="utf-8"))["photos"]}
    table, by_point = {}, {}
    for key, shot in {**solved["photos"], **solved["held_back"]}.items():
        rows = {}
        for name, pick in picks[key].items():
            if name in mesh:
                q = np.array(shot["world_to_camera"]) @ (mesh[name] - np.array(shot["eye_m"]) - [0, ORIGIN_S, 0])
                off = q[:2] / q[2] * shot["focal_px"] + shot["centre_px"] - pick["px"]
                rows[name] = round(float(np.hypot(*off) * q[2] / shot["focal_px"] * 1000))
                by_point.setdefault(name[:-2] if name[-2:] in ("_R", "_L") else name, []).append(rows[name])
        table[key] = {"held_back": key in solved["held_back"], "rms_mm": round(float(np.sqrt(np.mean(np.square(list(rows.values()))))), 1), "error_mm": rows}
        print(f"{key:20} {'held back' if table[key]['held_back'] else 'fitted':9} rms {table[key]['rms_mm']:5} mm over {len(rows):2}  worst {sorted(rows.items(), key=lambda t: -t[1])[:3]}")
    print("median by point, mm:", {k: int(np.median(v)) for k, v in sorted(by_point.items(), key=lambda t: -np.median(t[1]))})
    if "-v" in sys.argv:
        print(json.dumps(table, indent=1))
    with open(ROOT / "design" / "photo_comparison.json", "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(table, indent=1) + "\n")


if __name__ == "__main__":
    main()
