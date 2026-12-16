# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy", "scipy", "usd-core"]
# ///
"""Estimate bow sections and sill height independently of the cockpit photographs."""

import argparse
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


def glazing(stage, name):
    """Use the lofted glass, independent of the frame whose path is sought."""
    from pxr import UsdGeom

    cache = UsdGeom.XformCache()
    for part in stage.Traverse():
        if part.GetAttribute("sim:primPath").Get() == f"/P38g/Canopy/Glazing/{name}":
            m = np.array(cache.GetLocalToWorldTransform(part))
            vertices = np.array(UsdGeom.Mesh(part).GetPointsAttr().Get())
            xyz = vertices @ m[:3, :3] + m[3, :3]
            rows = [xyz[xyz[:, 1] == y] for y in np.unique(xyz[:, 1])]
            return np.array([row[np.argsort(row[:, 0])] for row in rows])
    raise ValueError(f"missing P-38G glazing {name}")


def windscreen(stage):
    rows = glazing(stage, "Windscreen")
    return rows[0, rows.shape[1] // 2:], rows[:, -1]


def exterior_projection(reference, photo):
    """Fit a local similarity on independent frame corners, never the inclined bar."""
    cam = photo["camera"]
    direction = np.sign(cam["eye_mesh_m"][0])
    rotation = Rotation.from_quat(cam["mesh_to_optical_xyzw"])

    def project(points):
        pos = points * [direction, 1, 1] - cam["eye_mesh_m"]
        optical = rotation.apply(pos)
        return cam["focal_px"] * optical[:, :2] / optical[:, 2:]

    anchors = np.array([
        [0.322, 0.3445, 0.714], [0.2845, -0.369, 0.7],
        [0.454, 0.3445, 0.326], [0.4153, -0.369, 0.326],
        [0., 0.3445, 0.929], [0., 1.01, 0.561],
    ])
    pixels = np.array(photo["pixels"] + reference["crown_and_nose"])
    stations = project(anchors)
    scale = np.linalg.norm(pixels[0] - pixels[1]) / np.linalg.norm(stations[0] - stations[1])

    def transform(raw, params):
        a, b, u, v = params
        return (raw - stations[0]) @ [[a, b], [-b, a]] * scale + pixels[0] + [u, v]

    def error(params):
        xy = transform(stations, params) - pixels
        # Assume a small residual roll and magnification error in the
        # whole-airframe fit. This refinement is for measurement only.
        return np.r_[xy.ravel() / reference["anchor_sigma_px"],
                     (params[0] - 1) / 0.06, params[1] / 0.04]

    fit = least_squares(error, [1, 0, 0, 0], loss="soft_l1")
    if not fit.success:
        raise ValueError(fit.message)
    return lambda xyz: transform(project(xyz), fit.x)


def exterior_cameras(source):
    refs = source["quarter_posts"]
    photos = {p["id"]: p for p in source["exteriors"] + [refs["port"]]}
    return {p["id"]: exterior_projection(p, photos[p["id"]]) for p in refs["observations"]}


def quarter_posts(source, stage, views):
    upper, lower = windscreen(stage)
    observations = source["quarter_posts"]["observations"]
    cameras = [views[p["id"]] for p in observations]

    def pair(params):
        angle, station = params
        t = np.linspace(0., 1., len(upper))
        head = [np.interp(angle, t, v) for v in upper.T]
        foot = [np.interp(3.55 - 0.0254 * station, lower[:, 1], v) for v in lower.T]
        return np.array([head, foot])

    def error(params, skip):
        endpoints = pair(params)
        return np.hstack([
            (camera(endpoints) - p["post"]).ravel() / p["sigma_px"]
            for i, (p, camera) in enumerate(zip(observations, cameras)) if i != skip
        ])

    def solve(skip=None):
        fit = least_squares(error, [0.45, 104.], args=(skip,), loss="soft_l1",
                            bounds=([0., 100.], [1., 116.]))
        if not fit.success:
            raise ValueError(fit.message)
        return fit.x

    x = solve()
    return {
        "upper_fraction_of_quadrant_and_lower_fs_in": x,
        "endpoints_m": pair(x),
        "errors_px": {p["id"]: camera(pair(x)) - p["post"]
                      for p, camera in zip(observations, cameras)},
        "lower_arc_delta_px": {
            p["id"]: polyline_offsets(camera(lower), np.array(p["lower_arc"]))
            for p, camera in zip(observations, cameras)
        },
        "leave_one_out": {p["id"]: solve(i) for i, p in enumerate(observations)},
    }



def polyline_offsets(curve, marks):
    """Closest point on a projected polyline, including its ends."""
    starts = curve[:-1]
    d = curve[1:] - starts
    residual = np.array(marks)[:, None, :] - starts
    dot = np.sum(residual * d, axis=2)
    t = np.clip(dot / np.maximum(np.sum(d * d, axis=1), 1e-9), 0, 1)
    delta = residual - d * t[:, :, None]
    indices = np.argmin(np.sum(delta ** 2, axis=2), axis=1)
    return delta[np.arange(len(marks)), indices]


def aft_closure(source, stage, cameras):
    """The plan outline and the photographed rim end are separate observations."""
    measures = source["rear_glazing"]["outline"]

    def point(pair):
        fs, h = pair
        return np.array([[0., 3.55 - 0.0254 * fs, 0.04 + 0.0254 * (h - 5.078)]])

    def solve(skip=None):
        def residual(x):
            return np.hstack([
                (cameras[r["id"]](point(x))[0] - r["tip"]) / r["sigma_px"]
                for r in measures if r["id"] != skip
            ])

        fit = least_squares(residual, [184.5, 29.])
        if not fit.success:
            raise ValueError(fit.message)
        return fit.x

    rows = glazing(stage, "Rear")
    edge = rows[:, -1]
    return {
        "fit_fs_and_height_above_frl_in": solve(),
        "leave_one_out": {r["id"]: solve(r["id"]) for r in measures},
        "rim_errors_px": {
            r["id"]: polyline_offsets(cameras[r["id"]](edge), r["sill"]) for r in measures
        },
        "end_errors_px": {
            r["id"]: cameras[r["id"]](edge[:1])[0] - r["tip"] for r in measures
        },
    }


def arc_stations(source, stage, cameras):
    """Solve each bow along the as-built mesh without fitting its projected width."""
    from scipy.interpolate import interp1d

    def fit_arc(strip):
        points = glazing(stage, strip["part"])
        half = points[:, points.shape[1] // 2:]
        fs = (3.55 - points[:, 0, 1]) / 0.0254
        shape = interp1d(fs, half, axis=0)
        samples = strip["samples"]

        def residuals(x):
            return {p["id"]: polyline_offsets(cameras[p["id"]](shape(x)), p["xy"])
                    for p in samples}

        def solve(views):
            def errors(x):
                values = residuals(x[0])
                return np.hstack([values[p["id"]].ravel() / p["sigma_px"] for p in views])

            fit = least_squares(errors, [np.mean(fs)], bounds=(min(fs), max(fs)), loss="soft_l1")
            if not fit.success:
                raise ValueError(fit.message)
            return fit.x[0]

        station = solve(samples)
        return {"station_in": station, "errors_px": residuals(station),
                "single_view_in": {p["id"]: solve([p]) for p in samples}}

    return {row["name"]: fit_arc(row) for row in source["rear_glazing"]["arcs"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", nargs="?", type=Path,
                        help="Static P-38G USD to project the windscreen, hatch and rear glazing")
    args = parser.parse_args()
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
    if args.stage is not None:
        from pxr import Usd

        stage = Usd.Stage.Open(str(args.stage))
        views = exterior_cameras(source)
        report["quarter_posts"] = quarter_posts(source, stage, views)
        report["aft_closure"] = aft_closure(source, stage, views)
        report["arc_stations"] = arc_stations(source, stage, views)
    print(json.dumps(report, indent=2, default=lambda a: a.tolist(), allow_nan=False))


if __name__ == "__main__":
    main()
