#!/usr/bin/env python3
"""Asks why both wing tips of w05 miss the airframe: each camera or wing freedom is added in turn.

The airframe of design/photo_solution.json is held fixed. Every case is fitted to the same readings, then fitted again
without the wing readings to see whether the fuselage alone predicts the wings.
Run: uv run --no-project --python 3.12 --with numpy --with scipy python test_w05.py
"""
import json
import pathlib

import numpy as np
from scipy.optimize import least_squares
from scipy.spatial.transform import Rotation

from shape import AILERON_HINGE, LEAD, TRAIL, hinge_u, wing_point

DESIGN = pathlib.Path(__file__).resolve().parent.parent / "design"
SIZE = np.array([1920.0, 1323.0])
BODY = {"MASTT": (1217, 363, 1), "TAILLIGHT": (1815, 478, 2), "GLZR_L": (1182, 552, 1), "HHC_L": (1864, 599, 1), "EXR_L": (697, 695, 1), "ARCHB_L": (1035, 582, 2)}
CORNERS = {("hinge", -4.858): (1434, 1207), ("trail", -4.858): (1465, 1203), ("trail", 2.811): (842, 494)}
EDGES = {-1: ((1281, 905), (1325, 960), (1363, 1003), (1400, 1052), (1425, 1100), (1440, 1130), (1453, 1165), (1470, 1245), (1468, 1280), (1455, 1310),
              (800, 948), (850, 995), (880, 1023), (920, 1058), (1200, 1278), (1250, 1300)),
         1: ((442, 345), (445, 370), (452, 405), (463, 440), (480, 480), (495, 515), (510, 545), (528, 583), (460, 316), (500, 303), (570, 320), (600, 333),
             (650, 357), (700, 385), (750, 420), (800, 460), (880, 525))}
CASES = {"camera": (), "camera, centre": ("cx", "cy"), "camera, k1": ("k1",), "camera, k1 k2 centre": ("k1", "k2", "cx", "cy"), "camera, skew": ("skew", "aspect"),
         "camera, bending": ("bend",), "camera, k1, skew": ("k1", "skew", "aspect"), "camera, k1, bending": ("k1", "bend"), "camera, skew, bending": ("skew", "aspect", "bend"),
         "camera, bending each side": ("bend", "bend_port"), "camera, bending, twist": ("bend", "twist")}


def outline(side):
    """Leading edge out to the tip and back along the trailing edge."""
    xs = 5.626 * np.sin(np.linspace(0.12, np.pi / 2, 160))
    lead = [(side * x, -LEAD(x), wing_point(x, 0.0, 0)[1]) for x in xs]
    return np.array(lead + [(side * x, -TRAIL(x), wing_point(x, 1.0, 0)[1]) for x in xs[::-1]])


def corner(kind, x):
    u = 1.0 if kind == "trail" else hinge_u(AILERON_HINGE, abs(x))
    s, z = wing_point(abs(x), u, 1 if kind == "hinge" else 0)
    return x, -s, z


def view(values, names, p, wing=False):
    """Projects points; the wing may bend (metres at the tip) and twist (radians at the tip)."""
    extra = dict(zip(names, values[7:]))
    p = np.array(p, float)
    if wing:
        f = np.maximum(0, np.abs(p[:, 0]) - 0.6) / 5.03
        tip = np.where(p[:, 0] < 0, extra.get("bend_port", extra.get("bend", 0.0)), extra.get("bend", 0.0))
        p[:, 2] += tip * f**2 + extra.get("twist", 0.0) * f**2 * (p[:, 1] + 3.0)
    q = Rotation.from_rotvec(values[:3]).apply(p) + values[3:6]
    q = q[:, :2] / q[:, 2:]
    r2 = ((q * np.exp(values[6]) - np.array([extra.get("cx", 0), extra.get("cy", 0)])) ** 2).sum(1)[:, None]
    q = q * np.exp(values[6]) * (1 + extra.get("k1", 0) * r2 + extra.get("k2", 0) * r2**2)
    q = np.stack([q[:, 0] + extra.get("skew", 0) * q[:, 1], q[:, 1] * (1 + extra.get("aspect", 0))], 1)
    return (q + [extra.get("cx", 0), extra.get("cy", 0)]) * SIZE[0] + SIZE / 2


def misses(values, names, known, with_wings=True):
    body = (view(values, names, [known[n] for n in BODY]) - np.array([v[:2] for v in BODY.values()])) / np.array([v[2] for v in BODY.values()])[:, None]
    corners = view(values, names, [corner(*k) for k in CORNERS], True) - np.array(list(CORNERS.values()))
    edge = {}
    for side, spots in EDGES.items():
        line = view(values, names, outline(side), True)
        a, d = line[:-1], np.diff(line, axis=0)
        n = np.stack([-d[:, 1], d[:, 0]], 1) / (np.linalg.norm(d, axis=1)[:, None] + 1e-9)
        out = []
        for spot in np.array(spots, float):
            t = np.clip(((spot - a) * d).sum(1) / ((d * d).sum(1) + 1e-9), 0, 1)
            gap = spot - a - t[:, None] * d
            k = (gap**2).sum(1).argmin()
            out.append(gap[k] @ n[k])
        edge[side] = np.array(out)
    return body, corners, edge


def main():
    solved = json.loads((DESIGN / "photo_solution.json").read_text(encoding="utf-8"))
    known = {n: np.array(p) for n, p in solved["points_m"].items()}
    known.update({n[:-2] + "_L": p * [-1, 1, 1] for n, p in list(known.items()) if n.endswith("_R")})
    shot = solved["photos"]["w05"]
    turn = Rotation.from_matrix(shot["world_to_camera"])
    base = np.r_[turn.as_rotvec(), -turn.apply(shot["eye_m"]), np.log(shot["focal_px"] / SIZE[0])]
    soft = {"cx": 0.05, "cy": 0.05, "k1": 0.3, "k2": 1.0, "skew": 0.05, "aspect": 0.05, "bend": 0.5, "bend_port": 0.5, "twist": 0.1}
    rms = lambda e: float(np.sqrt(np.mean(np.square(e))))
    report = {}
    for case, names in CASES.items():
        for wings in (True, False):
            if not wings and set(names) & {"bend", "bend_port", "twist"}:
                continue

            def cost(v):
                body, corners, edge = misses(v, names, known)
                parts = [body.ravel() / 2] + ([corners.ravel() / 2, edge[-1] / 2, edge[1] / 2] if wings else [])
                return np.concatenate(parts + [np.array([a / soft[n] for a, n in zip(v[7:], names)])])

            fit = least_squares(cost, np.r_[base, np.zeros(len(names))], x_scale="jac", loss="linear", max_nfev=400)
            body, corners, edge = misses(fit.x, names, known)
            label = case + ("" if wings else " | fuselage readings only")
            report[label] = {"cost": round(float(2 * fit.cost), 1), "focal_px": round(float(np.exp(fit.x[6]) * SIZE[0])), "extra": {n: round(float(a), 4) for n, a in zip(names, fit.x[7:])},
                             "rms_px": {"fuselage": round(rms(body), 1), "aileron corners": round(rms(corners), 1), "port edge": round(rms(edge[-1]), 1), "starboard edge": round(rms(edge[1]), 1)}}
            print(label, json.dumps(report[label]))
            if wings:
                print("    ", {n: np.round(e, 1).tolist() for n, e in zip(BODY, body)}, np.round(corners, 1).tolist())
    with open(DESIGN / "w05_test.json", "w", encoding="utf-8", newline="\n") as handle:
        handle.write(json.dumps({"basis": "fitted", "cases": report}, indent=1) + "\n")


if __name__ == "__main__":
    main()
