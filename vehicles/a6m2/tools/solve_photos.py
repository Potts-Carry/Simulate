"""Solve cameras and airframe landmarks jointly from pixel picks in design/photo_landmarks.json.

Scale comes only from the sourced aileron span. Overall length and wing span are reported, never imposed.
Run: uv run --no-project --python 3.12 --with numpy --with scipy python -I solve_photos.py
"""
import json
import pathlib
import sys

import numpy as np
from scipy.optimize import least_squares
from scipy.spatial.transform import Rotation

DESIGN = pathlib.Path(__file__).resolve().parent.parent / "design"
MIRROR = np.array([-1.0, 1.0, 1.0])


def landmark_points(spec, values):
    """Expand the free coordinates into named points, mirroring pairs about x = 0."""
    out, i = {}, 0
    for name, point in spec.items():
        if point["kind"] == "centreline":
            out[name] = np.array([0.0, values[i], values[i + 1]])
            i += 2
            continue
        right = np.array(values[i : i + 3])
        i += 3
        out[name + "_R"], out[name + "_L"] = right, right * MIRROR
    return out


def project(camera, size, points):
    """Project points: rotation vector, translation, log focal length in widths, centre offset / 100 px."""
    local = Rotation.from_rotvec(camera[:3]).apply(points) + camera[3:6]
    focal = np.exp(camera[6]) * size[0]
    return local[:, :2] / local[:, 2:] * focal + np.array(size) / 2 + camera[7:9] * 100


def start_camera(photo, points):
    """Fit one camera to the starting points from several roll angles; keep the best."""
    names = active(photo)
    model = np.array([points[n] for n in names])
    pixels = np.array([photo["picks"][n]["pixel"] for n in names], float)
    toward = np.array(photo["direction"], float)
    toward /= np.linalg.norm(toward)
    focal = photo["focal_start"]
    x = np.cross(-toward, np.array(photo["up"], float))
    x /= np.linalg.norm(x)
    base = np.stack([x, np.cross(-toward, x), -toward])
    shift = -base @ (np.array([0, -4.5, 0.3]) + toward * 12.5 * focal)

    def cost(c):
        error = (project(c, photo["size"], model) - pixels).ravel() / 5
        return np.r_[error, (c[6] - np.log(focal)) / 0.5, c[7:9] / 0.2]

    fits = []
    for angle in np.radians([-40, -20, 0, 20, 40]):
        roll = Rotation.from_rotvec([0, 0, angle])
        first = np.r_[(roll * Rotation.from_matrix(base)).as_rotvec(), roll.apply(shift), np.log(focal), 0, 0]
        fits.append(least_squares(cost, first, loss="soft_l1"))
    return min(fits, key=lambda fit: fit.cost).x


def active(photo):
    """Names of picks that are not excluded."""
    return [n for n, p in photo["picks"].items() if "excluded" not in p]


def main():
    data = json.loads((DESIGN / "photo_landmarks.json").read_text(encoding="utf-8"))
    spec, scale = data["points"], data["scale"]
    photos = [p for p in data["photos"] if "excluded" not in p]
    start = np.concatenate([p["start"] if p["kind"] == "pair" else p["start"][1:] for p in spec.values()]).astype(float)
    count = len(start)
    first = landmark_points(spec, start)
    cameras = np.concatenate([start_camera(p, first) for p in photos])

    def errors(values):
        points = landmark_points(spec, values[:count])
        for i, photo in enumerate(photos):
            camera = values[count + 9 * i : count + 9 * i + 9]
            names = active(photo)
            pixels = np.array([photo["picks"][n]["pixel"] for n in names], float)
            yield photo, camera, names, project(camera, photo["size"], np.array([points[n] for n in names])) - pixels

    def cost(values):
        points = landmark_points(spec, values[:count])
        measured = points[scale["outer"]][0] - points[scale["inner"]][0]
        parts = [(values[:count] - start) / data["point_prior_sigma_m"], [(measured - scale["spanwise_m"]) / scale["sigma_m"]]]
        for photo, camera, names, error in errors(values):
            weight = np.array([photo["picks"][n]["weight"] for n in names])
            parts.append((error / weight).ravel() / (data["pick_sigma_px_at_1920"] * photo["size"][0] / 1920))
            centre, sigma = photo["focal_prior"]
            parts.append(np.r_[camera[7:9] * 100 / data["principal_point_sigma_px"], (camera[6] - np.log(centre)) / sigma])
        return np.concatenate(parts)

    fit = least_squares(cost, np.r_[start, cameras], loss="soft_l1", x_scale="jac", max_nfev=400)
    if not fit.success:
        sys.exit("the solve did not converge")
    covariance = np.linalg.pinv(fit.jac.T @ fit.jac)
    sigma = np.sqrt(np.diag(covariance))[:count]
    points = landmark_points(spec, fit.x[:count])
    spread = landmark_points(spec, sigma)
    origin = points["SPIN"] * [0, 1, 1]
    length = float(np.linalg.norm(points["SPIN"] - points["TCONE"]))
    chord = float(np.linalg.norm(points["AIL_I_R"] - points["AILH_I_R"]))
    row, at = np.zeros(len(fit.x)), 0
    for name, point in spec.items():
        step = 3 if point["kind"] == "pair" else 2
        if name in ("SPIN", "TCONE"):
            row[at] = 1.0 if name == "SPIN" else -1.0
        at += step
    result = {
        "basis": "fitted",
        "frame_origin_m": origin.tolist(),
        "points_from_spinner_tip_m": {n: np.round(p - origin, 3).tolist() for n, p in points.items()},
        "sigma_m": {n: np.round(np.abs(p), 3).tolist() for n, p in spread.items() if not n.endswith("_L")},
        "photos": {
            photo["id"]: {
                "rms_px_per_axis": round(float(np.sqrt(np.mean(error**2))), 2),
                "focal_in_widths": round(float(np.exp(camera[6])), 3),
                "camera": np.round(camera, 6).tolist(),
                "residual_px": {n: np.round(e, 1).tolist() for n, e in zip(names, error)},
            }
            for photo, camera, names, error in errors(fit.x)
        },
        "held_back_checks_m": {
            "overall_length": {"solved": round(length, 3), "sigma": round(float(np.sqrt(row @ covariance @ row)), 3), "secondary": 9.05, "oni_232_label": 9.22},
            "wing_span": {"solved": round(float(2 * points["WTIP_R"][0]), 3), "secondary": 12.0},
            "wheel_track_at_ground": {"solved": round(float(2 * points["WHEEL_R"][0]), 3)},
            "aileron_inboard_chord": {"solved": round(chord, 3), "ttt_8": 0.419},
            "tail_half_span": {"solved": round(float(points["HTIP_R"][0] - points["HT_LE_R"][0]), 3), "ttt_8": 2.03},
        },
    }
    with open(DESIGN / "photo_solution.json", "w", encoding="utf-8", newline="\n") as handle:
        json.dump(result, handle, indent=1)
        handle.write("\n")
    print({k: v["rms_px_per_axis"] for k, v in result["photos"].items()})
    print(result["held_back_checks_m"])


if __name__ == "__main__":
    main()
