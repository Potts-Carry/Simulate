"""Solve cameras and airframe landmarks together from design/photo_landmarks.json; writes design/photo_solution.json.

Scale comes from the sourced lengths named in the file. Tail span and the held-back photograph are reported, not fitted.
Run: uv run --no-project --python 3.12 --with numpy --with scipy python -I solve_photos.py
"""
import json
import pathlib
import sys

import numpy as np
from scipy.optimize import least_squares
from scipy.spatial.transform import Rotation

DESIGN = pathlib.Path(__file__).resolve().parent.parent / "design"
PRIOR = 0.6  # metres, a loose hold on the starting positions
NC = 9  # camera numbers: rotation 3, offset 3, log focal in widths, centre shift in widths 2


def expand(spec, values):
    """Named points from the free coordinates; pairs are mirrored about x = 0."""
    out, i = {}, 0
    for name, p in spec.items():
        if p["kind"] == "centreline":
            out[name] = np.array([0.0, values[i], values[i + 1]])
            i += 2
        else:
            r = np.array(values[i:i + 3])
            out[name + "_R"], out[name + "_L"] = r, r * [-1, 1, 1]
            i += 3
    return out


def project(cam, size, pts):
    """Pixels of points under one camera."""
    q = Rotation.from_rotvec(cam[:3]).apply(np.atleast_2d(pts)) + cam[3:6]
    return q[:, :2] / q[:, 2:] * np.exp(cam[6]) * size[0] + np.array(size) / 2 + cam[7:9] * size[0]


def camera_terms(photo, cam):
    """Prior residuals of focal length and principal point."""
    return np.r_[(cam[6] - np.log(photo["focal_start_widths"])) / photo["focal_log_sigma"], cam[7:9] / np.array(photo["centre_sigma_widths"])]


def errors(photo, cam, points):
    """Names, pixel residuals (model minus photo) and the same in sigmas."""
    names = list(photo["picks"])
    e = project(cam, photo["size"], np.array([points[n] for n in names])) - np.array([photo["picks"][n]["px"] for n in names], float)
    w = np.array([photo["picks"][n]["w"] for n in names])[:, None]
    return names, e, e / w / (2.0 * photo["size"][0] / 1920)


def start_camera(photo, points):
    """Best single-camera fit from many starting attitudes."""
    d = np.array(photo["look"], float)
    best = None
    for yaw in (-25, 0, 25):
        for pitch in (-15, 0, 15):
            for roll in (-15, 0, 15):
                look = Rotation.from_euler("z", yaw, degrees=True).apply(d)
                look = look / np.linalg.norm(look) + [0, 0, np.sin(np.radians(pitch))]
                look /= np.linalg.norm(look)
                x = np.cross(-look, [0, 0, 1.0])
                x /= np.linalg.norm(x)
                base = Rotation.from_euler("z", roll, degrees=True).as_matrix() @ np.stack([x, np.cross(-look, x), -look])
                f = photo["focal_start_widths"]
                eye = np.array([0, -4.2, 0.2]) + look * 10 * f
                c0 = np.r_[Rotation.from_matrix(base).as_rotvec(), -base @ eye, np.log(f), 0, 0]
                got = least_squares(lambda c: np.r_[errors(photo, c, points)[2].ravel(), camera_terms(photo, c)], c0, loss="soft_l1", x_scale="jac", max_nfev=80)
                if best is None or got.cost < best.cost:
                    best = got
    return best.x


def report(photo, cam, points):
    """Residual table of one camera."""
    names, e, _ = errors(photo, cam, points)
    r = Rotation.from_rotvec(cam[:3]).as_matrix()
    depth = (Rotation.from_rotvec(cam[:3]).apply(np.array([points[n] for n in names])) + cam[3:6])[:, 2]
    mm = np.hypot(*e.T) * depth / (np.exp(cam[6]) * photo["size"][0]) * 1000
    return {"rms_px_per_axis": round(float(np.sqrt((e**2).mean())), 2), "rms_mm": round(float(np.sqrt((mm**2).mean())), 1), "width_px": photo["size"][0],
            "focal_px": round(float(np.exp(cam[6]) * photo["size"][0]), 1), "centre_px": np.round(np.array(photo["size"]) / 2 + cam[7:9] * photo["size"][0], 1).tolist(),
            "eye_m": np.round(-r.T @ cam[3:6], 3).tolist(), "world_to_camera": np.round(r, 7).tolist(),
            "residual_px_model_minus_photo": {n: np.round(v, 1).tolist() for n, v in zip(names, e)}, "residual_mm": {n: round(float(v)) for n, v in zip(names, mm)}}


def main():
    data = json.loads((DESIGN / "photo_landmarks.json").read_text(encoding="utf-8"))
    spec, scale, level = data["points"], data["scale"], data["datum"]
    sweep = data["sweep"]
    fit_photos = [p for p in data["photos"] if not p.get("held_back")]
    start = np.concatenate([p["start"] if p["kind"] == "pair" else p["start"][1:] for p in spec.values()]).astype(float)
    n = len(start)
    cams = [start_camera(p, expand(spec, start)) for p in fit_photos]

    def cost(v):
        pts = expand(spec, v[:n])
        out = [(v[:n] - start) / PRIOR, pts["SPIN"][1:] / 1e-4, [(pts[k["from"]] - pts[k["to"]])[k.get("axis", 1)] / k["sigma"] - k["metres"] / k["sigma"] for k in scale],
               [((pts[sweep["from"]] - pts[sweep["to"]])[1] + sweep["aft_per_metre_out"] * (pts[sweep["from"]] - pts[sweep["to"]])[0]) / sweep["sigma"]],
               [(pts[k][2] - (level["axis_y_px"] - y) * level["mm_per_px"] / 1000) / level["sigma_m"] for k, y in level["y_px"].items()]]
        for i, p in enumerate(fit_photos):
            c = v[n + NC * i:n + NC * (i + 1)]
            out += [errors(p, c, pts)[2].ravel(), camera_terms(p, c)]
        return np.concatenate(out)

    got = least_squares(cost, np.r_[start, np.concatenate(cams)], loss="soft_l1", x_scale="jac", max_nfev=600)
    if not got.success:
        sys.exit("the solve did not converge")
    pts = expand(spec, got.x[:n])
    sigma = expand(spec, np.sqrt(np.diag(np.linalg.pinv(got.jac.T @ got.jac)))[:n])
    result = {"basis": "fitted", "points_m": {k: np.round(v, 3).tolist() for k, v in pts.items() if not k.endswith("_L")},
              "sigma_m": {k: np.round(np.abs(v), 3).tolist() for k, v in sigma.items() if not k.endswith("_L")}, "photos": {}, "held_back": {}}
    for i, p in enumerate(fit_photos):
        result["photos"][p["id"]] = report(p, got.x[n + NC * i:n + NC * (i + 1)], pts)
    for p in data["photos"]:
        if p.get("held_back"):  # only the camera is solved; the points stay as the other photographs left them
            result["held_back"][p["id"]] = report(p, start_camera(p, pts), pts)
    with open(DESIGN / "photo_solution.json", "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(result, indent=1) + "\n")
    for group in ("photos", "held_back"):
        for k, r in result[group].items():
            worst = sorted(r["residual_mm"].items(), key=lambda t: -t[1])[:6]
            print(f"{group[:4]} {k:20} rms {r['rms_px_per_axis']:6} px of {r['width_px']}  {r['rms_mm']:5} mm  f {r['focal_px'] / r['width_px']:.2f}w eye {r['eye_m']} worst {worst}")
    for k, v in result["points_m"].items():
        print(f"{k:8} {v}  +- {result['sigma_m'][k]}")


if __name__ == "__main__":
    main()
