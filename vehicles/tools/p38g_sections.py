# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy", "scipy"]
# ///
"""Estimate bow sections and sill height independently of the cockpit photographs."""

import json
from pathlib import Path

import numpy as np
from scipy.optimize import least_squares
from scipy.spatial.transform import Rotation


def section_grid(src):
    """Recover projected inches from the reconstruction's distance grid.

    Axes are starboard, aft, down. The three equal intervals next
    to the crown and the vertical run of four at the foot are taken
    as three inches each, by analogy with the STA 130 drawing.
    """
    left = np.array(src["fore_port"])
    right = np.array(src["fore_starboard"])
    aft = np.array(src["aft_starboard"])
    spacing = src["rear_fs_in"] - src["front_fs_in"]

    def projection(x):
        u, v, w, h, slope, rise, x0, y0 = x
        matrix = np.array([[u, v, w], [u * slope, rise, h]])
        origin = np.array([x0, y0])
        profile = matrix[:, [0, 2]]
        front = np.linalg.solve(profile, (left - origin).T).T
        opposite = np.linalg.solve(profile, (right - origin).T).T
        tail = np.linalg.solve(profile, (aft - origin - spacing * matrix[:, 1]).T).T
        return matrix, origin, front, opposite, tail

    def constraints(x):
        matrix, _, port, starboard, rear = projection(x)
        metric = matrix @ matrix.T
        # A symmetric section and perpendicular, equally scaled camera
        # axes. The long construction lines set the two visible slopes.
        return np.hstack([
            (port[:, 0] + starboard[:, 0]) / 0.117,
            (port[:, 1] - starboard[:, 1]) / 0.12,
            port[0] / 0.04, starboard[0] / 0.04,
            (port[1:4, 0] + [3, 6, 9]) / 0.055,
            (starboard[1:4, 0] - [3, 6, 9]) / 0.055,
            (np.diff(starboard[6:11, 1]) - 3) / 0.10,
            (np.diff(port[6:11, 1]) - 3) / 0.10,
            rear[0, 0] / 0.10,
            (metric[0, 0] - metric[1, 1]) * 10, metric[0, 1] * 10,
            (x[4] - 0.492) / 0.002, (x[2] - 0.08) / 0.04,
        ])

    guess = [12, 12, 0, 15, 0.49, -6, *left[0]]
    fit = least_squares(constraints, guess)
    if not fit.success:
        raise ValueError(fit.message)
    matrix, origin, port, starboard, rear = projection(fit.x)
    front = (port * [-1, 1] + starboard) / 2
    return {
        "px_per_in": matrix, "origin_px": origin,
        "fore_bl_drop_in": front, "aft_bl_drop_in": rear,
        "mirror_error_in": port * [-1, 1] - starboard,
    }


def width_at_heights(sill, width):
    """STA 130 side light between the drawing's knee and the unknown pocket."""
    upper = np.array([12 + 3 / 64, 41.25 - 8 - 53 / 64])
    lower = np.array([width, sill])
    chord = lower - upper
    centre = (upper + lower) / 2 + np.array([chord[1], -chord[0]]) * np.sqrt(
        (55.5 / np.linalg.norm(chord)) ** 2 - 0.25
    )
    return centre[0] + np.sqrt(55.5 ** 2 - ([25.6, 21.0] - centre[1]) ** 2)


def post_deltas(photo, dimensions):
    """Compare rail-to-sill vectors so absolute airframe registration cancels."""
    camera = photo["camera"]
    direction = np.sign(camera["eye_mesh_m"][0])
    sill, x, tail = dimensions
    posts = np.array([
        [12.68, 126.2, 40.1 - 8.50], [11.20, 154.3, 39.25 - 8.20],
        [x, 126.2, sill], [tail, 154.3, sill],
    ])
    metric = (posts - [0, 0, 5.078]) * 0.0254 * [direction, -1, 1] + [0, 3.55, 0.04]
    rotation = Rotation.from_quat(camera["mesh_to_optical_xyzw"])
    optical = rotation.apply(metric - camera["eye_mesh_m"])
    delta = camera["focal_px"] * optical[:, :2] / optical[:, 2:] - photo["pixels"]
    return delta[2:] - delta[:2]


def sill_height(photos):
    def residual(v):
        # Two half-width readings in the general arrangement's front view.
        half = width_at_heights(*v[:2])
        return np.hstack([
            *(post_deltas(p, v).ravel() / p["sigma_px"] for p in photos),
            (half - [15.2, 16.9]) / [0.24, 0.35],
            (v[2] - 16.5) / 0.4, (v[1] - 17.95) / 0.5,
        ])

    fit = least_squares(residual, [18, 17.8, 16.4], loss="soft_l1")
    if not fit.success:
        raise ValueError(fit.message)
    return fit.x


def main():
    path = Path(__file__).resolve().parents[1] / "p38g/design/cockpit_survey.json"
    source = json.loads(path.read_text())["sections"]
    photos = source["exteriors"]
    fit = sill_height(photos)
    report = section_grid(source)
    report["sill_and_half_widths_in"] = fit
    report["post_deltas_px"] = {p["id"]: post_deltas(p, fit) for p in photos}
    report["without_view_in"] = {
        p["id"]: sill_height(photos[:i] + photos[i + 1:]) for i, p in enumerate(photos)
    }
    print(json.dumps(report, indent=2, default=lambda a: a.tolist(), allow_nan=False))


if __name__ == "__main__":
    main()
