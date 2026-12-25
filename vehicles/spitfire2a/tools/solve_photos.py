#!/usr/bin/env python3
"""Solves the cameras and airframe landmarks together from the pixel picks in design/photo_landmarks.json.

Scale comes from the printed wing span, tailplane span and aileron length of NACA WR L-334. Overall length is
reported, never imposed. A pick may carry a third number, its weight as a multiple of the usual pixel error.
Run: uv run --no-project --python 3.12 --with numpy --with scipy python -I solve_photos.py [--hold]
"""
import json
import pathlib
import sys

import numpy as np
from scipy.optimize import least_squares
from scipy.spatial.transform import Rotation

DESIGN = pathlib.Path(__file__).resolve().parent.parent / "design"
MIRROR = np.array([-1.0, 1.0, 1.0])
START_SIGMA = 0.6  # metres; only keeps points seen in one photograph from running away


def expand(spec, values):
    """Named 3D points from the free coordinates; pairs are mirrored about x = 0."""
    out, i = {}, 0
    for name, point in spec.items():
        if point["kind"] == "centre":
            out[name] = np.array([0.0, values[i], values[i + 1]])
            i += 2
            continue
        p = np.array(values[i : i + 3])
        i += 3
        if point["kind"] == "pair":
            out[name + "_R"], out[name + "_L"] = p, p * MIRROR
        else:
            out[name] = p
    return out


def project(camera, size, points):
    """Pinhole: rotation vector, translation, log focal length in image widths."""
    local = Rotation.from_rotvec(camera[:3]).apply(points) + camera[3:6]
    return local[:, :2] / local[:, 2:] * np.exp(camera[6]) * size[0] + np.array(size) / 2


def names_of(photo, drop=()):
    return [n for n in photo["picks"] if (photo["id"], n) not in drop]


def start_camera(photo, points):
    """Best of many starting poses round the stated direction."""
    names = names_of(photo)
    model, pixels = np.array([points[n] for n in names]), np.array([photo["picks"][n][:2] for n in names], float)
    span = np.ptp(pixels, axis=0).max() / photo["size"][0]
    best = None
    for focal in (2.0, 5.0):
        for spin in range(0, 360, 45):
            toward = np.array(photo["from"], float)
            toward /= np.linalg.norm(toward)
            x = np.cross(-toward, np.array(photo["up"], float))
            x /= np.linalg.norm(x)
            base = np.stack([x, np.cross(-toward, x), -toward])
            middle = model.mean(0)
            shift = -base @ (middle + toward * focal * np.ptp(model, axis=0).max() / span)
            roll = Rotation.from_rotvec([0, 0, np.radians(spin)])
            first = np.r_[(roll * Rotation.from_matrix(base)).as_rotvec(), roll.apply(shift), np.log(focal)]
            fit = least_squares(lambda c: (project(c, photo["size"], model) - pixels).ravel() / (0.01 * photo["size"][0]),
                                first, loss="soft_l1", x_scale="jac", max_nfev=200)
            if best is None or fit.cost < best.cost:
                best = fit
    return best.x


def solve(data, drop=()):
    """Bundle adjustment. `drop` holds (photo, landmark) picks left out of the fit."""
    spec, photos = data["points"], data["photos"]
    start = np.concatenate([p["start"][1:] if p["kind"] == "centre" else p["start"] for p in spec.values()]).astype(float)
    count, first = len(start), expand(spec, start)
    cameras = np.concatenate([start_camera(p, first) for p in photos])

    def errors(values):
        points = expand(spec, values[:count])
        for i, photo in enumerate(photos):
            names = names_of(photo, drop)
            pixels = np.array([photo["picks"][n][:2] for n in names], float)
            yield photo, names, project(values[count + 7 * i :][:7], photo["size"], np.array([points[n] for n in names])) - pixels

    def cost(values):
        p, known = expand(spec, values[:count]), data["known"]
        parts = [(values[:count] - start) / START_SIGMA, p["SPIN"][1:] / 1e-3,
                 [(p["WTIP_R"][0] - known["WTIP_x"][0]) / known["WTIP_x"][1], (p["HTIP_R"][0] - known["HTIP_x"][0]) / known["HTIP_x"][1],
                  (np.linalg.norm(p["AH_O_R"] - p["AH_I_R"]) - known["AILERON"][0]) / known["AILERON"][1]]]
        for photo, names, error in errors(values):
            weight = np.array([(photo["picks"][n] + [1])[2] for n in names])
            sigma = data["sigma_px"] * max(1.0, photo["size"][0] / 3500)
            parts.append((error / weight[:, None]).ravel() / sigma)
        for i, photo in enumerate(photos):
            camera = values[count + 7 * i :][:7]
            if "focal_widths" in photo:
                parts.append([(camera[6] - np.log(photo["focal_widths"][0])) / photo["focal_widths"][1]])
            if "axis_slope" in photo:  # the thrust line is the axis of the spinner outline
                a, b = project(camera, photo["size"], np.array([[0, 0, 0], [0, -0.5, 0.0]]))
                parts.append([((b - a)[1] / (b - a)[0] - photo["axis_slope"][0]) / photo["axis_slope"][1]])
        return np.concatenate(parts)

    values = np.r_[start, cameras]
    for scale in (100.0, 10.0, 1.0):  # large errors count fully at first, then a wrong pick loses its pull
        fit = least_squares(cost, values, loss="soft_l1", f_scale=scale, x_scale="jac", max_nfev=300)
        values = fit.x
    if not fit.success:
        sys.exit("the solve did not converge")
    sigma = np.sqrt(np.abs(np.diag(np.linalg.pinv(fit.jac.T @ fit.jac))))[:count]
    return fit.x, count, expand(spec, fit.x[:count]), expand(spec, sigma), list(errors(fit.x))


def main():
    data = json.loads((DESIGN / "photo_landmarks.json").read_text(encoding="utf-8"))
    x, count, points, sigma, found = solve(data)
    out = {"basis": "fitted", "points_m": {n: np.round(p, 4).tolist() for n, p in points.items() if not n.endswith("_L") or n[:-2] not in data["points"]},
           "sigma_m": {n: np.round(np.abs(p), 4).tolist() for n, p in sigma.items() if not n.endswith("_L") or n[:-2] not in data["points"]}, "photos": {}}
    for i, (photo, names, error) in enumerate(found):
        camera = x[count + 7 * i :][:7]
        turn = Rotation.from_rotvec(camera[:3])
        eye = -turn.inv().apply(camera[3:6])
        out["photos"][photo["id"]] = {"file": photo["file"], "size": photo["size"], "rms_px": round(float(np.sqrt((error**2).sum(1).mean())), 2),
                                      "focal_px": round(float(np.exp(camera[6]) * photo["size"][0]), 1), "eye_m": np.round(eye, 4).tolist(),
                                      "world_to_camera": np.round(turn.as_matrix(), 8).tolist(),
                                      "mm_per_px": round(float(np.linalg.norm(eye - [0, -4, 0]) / np.exp(camera[6]) / photo["size"][0] * 1000), 2),
                                      "residual_px": {n: np.round(e, 1).tolist() for n, e in zip(names, error)}}
    if "--hold" in sys.argv:  # leave each photograph's picks out one at a time and predict them
        out["held_back"] = {}
        for i, photo in enumerate(data["photos"]):
            if photo["id"] not in ("m16", "m11", "m09", "m17", "w01"):
                continue
            shared = [n for n in photo["picks"] if sum(n in q["picks"] or MATE(n) in q["picks"] for q in data["photos"]) >= 3][::3]
            x2, c2, p2, _, _ = solve(data, {(photo["id"], n) for n in shared})
            miss = project(x2[c2 + 7 * i :][:7], photo["size"], np.array([p2[n] for n in shared])) - np.array([photo["picks"][n][:2] for n in shared])
            out["held_back"][photo["id"]] = {n: np.round(e, 1).tolist() for n, e in zip(shared, miss)}
    with open(DESIGN / "photo_solution.json", "w", encoding="utf-8", newline="\n") as handle:
        handle.write(json.dumps(out, indent=1) + "\n")
    for n, p in out["points_m"].items():
        print(f"{n:10} {np.round(p, 3)}  sigma {np.round(out['sigma_m'][n], 3)}")
    for k, v in out["photos"].items():
        print(k, "rms", v["rms_px"], "px,", v["mm_per_px"], "mm/px, f", v["focal_px"], "eye", np.round(v["eye_m"], 1))
        print("   ", {n: e for n, e in v["residual_px"].items() if max(map(abs, e)) > 4})
    print(out.get("held_back"))


def MATE(name):
    """The mirrored landmark's name."""
    return name[:-2] + {"_L": "_R", "_R": "_L"}.get(name[-2:], name[-2:])


if __name__ == "__main__":
    main()
