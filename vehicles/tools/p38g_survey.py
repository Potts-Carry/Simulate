# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy", "scipy", "usd-core"]
# ///
"""Register a P-38G USD export to the Lockheed scans and a detached board.

Run with uv run vehicles/tools/p38g_survey.py p38g.usda. The ignored
render_p38_cockpit_references test writes the stage to SIMULATE_VERIFY_OUT.
The dealer image determines plate coordinates, never the three camera poses.
Images are indexed from the top left, with the caption included on Z-4986.
"""

import argparse
import json
from pathlib import Path

import numpy as np
from pxr import Usd, UsdGeom
from scipy.optimize import least_squares

SURVEY = Path(__file__).resolve().parents[1] / "p38g/design/cockpit_survey.json"
VIEWS = ("left", "right", "front")
CORNERS = np.array([[-0.5, -0.5], [0.5, -0.5], [-0.5, 0.5], [0.5, 0.5]])
CABIN = "/P38g/CockpitInterior/"


def rms(x):
    return float(np.sqrt(np.mean(np.square(x))))


def rectify(board):
    """A single homography with shared small and large square patterns.

    Subtract a separate translation for each case. A withheld pattern checks
    the relative corner offsets, without prescribing that case's position.
    """
    slots = tuple(board["patterns"])
    large = [key in board["large"] for key in slots]
    pitch = board["large_pitch_in"] * 25.4
    pixels = np.array([[p or [np.nan, np.nan] for p in row] for row in board["patterns"].values()])
    visible = np.isfinite(pixels[..., 0])

    def metric(h, xy):
        q = (np.array(xy) - board["datum"]) / 1000
        return (q @ h[:4].reshape(2, 2).T) / (1 + q @ h[4:6])[..., None]

    def origins(h):
        delta = np.where(large, pitch, h[6])[:, None, None] * CORNERS
        return metric(h, pixels) - delta

    def errors(h):
        q = origins(h)
        return q - np.nanmean(q, axis=1, keepdims=True)

    def fit(mask):
        start = [420, 0, 0, 420, 0, 0, 47]
        return least_squares(lambda h: errors(h)[mask].ravel(), start, loss="soft_l1", f_scale=0.6).x

    omitted = []
    for i in range(4):
        train = visible.copy()
        train[i::4] = False
        omitted.append(rms(errors(fit(train))[visible & ~train]))
    h = fit(visible)
    edges = metric(h, board["bounds"])
    mid = np.array([edges[:2, 0].mean(), edges[2:, 1].mean()])

    def plate(p):
        return (metric(h, p) - mid) * [1, -1]

    centres = dict(zip(slots, (np.nanmean(origins(h), axis=1) - mid) * [1, -1]))
    centres.update({k: plate(p) for k, p in board["centres"].items()})
    studs = {k: plate(p) for k, p in board["studs"].items()}
    for slot, wide in zip(slots, large):
        for i, v in enumerate(CORNERS):
            studs[f"{slot}_{i}"] = centres[slot] + v * [1, -1] * (pitch if wide else h[6])
    return {
        "corner_count": int(visible.sum()), "corner_rms_per_axis_mm": rms(errors(h)[visible]),
        "omitted_pattern_rms_per_axis_mm": omitted, "small_pitch_mm": h[6],
        "centres_mm": centres, "studs_mm": studs, "outline_mm": plate(board["outline"]),
        "lamps_mm": {k: plate(p) for k, p in board["warning_lamps"].items()},
    }


def stage_marks(path, board):
    """Check that surveyed fasteners, apertures and the projected bow exist in the export."""
    stage = Usd.Stage.Open(str(path))
    cache = UsdGeom.XformCache()
    meshes = {p.GetAttribute("sim:primPath").Get(): p for p in stage.Traverse() if p.IsA(UsdGeom.Mesh)}

    def transform(p):
        return np.asarray(cache.GetLocalToWorldTransform(p))

    def vertices(p):
        m = transform(p)
        return np.asarray(UsdGeom.Mesh(p).GetPointsAttr().Get()) @ m[:3, :3] + m[3, :3]

    plane = transform(meshes[CABIN + "InstrumentPanel/Board"])
    screws = vertices(meshes[CABIN + "InstrumentPanel/Screws"])
    local = (screws - plane[3, :3]) @ np.linalg.inv(plane[:3, :3]) * 1000
    heads = {}
    for key, xy in board["studs_mm"].items():
        # Read the shank ring. Its centre is independent of screw slot rotation.
        if key == "flight_altimeter_2":
            continue  # occupied by the adjustment stem
        delta = local[:, [0, 2]] - xy
        ring = local[(np.linalg.norm(delta, axis=1) < 4.1) & (abs(local[:, 1] + 6.25) < 0.11)]
        if len(ring) < 12:
            raise ValueError(f"Missing mounting screw at {key} {xy}")
        centre = (ring.min(axis=0) + ring.max(axis=0)) * 0.5
        if np.linalg.norm(centre[[0, 2]] - xy) > 0.16:
            raise ValueError(f"Off-centre screw at {key}")
        centre[1] = -7.1
        heads[key] = (centre / 1000) @ plane[:3, :3] + plane[3, :3]

    dials = {}
    for slot, xy in board["centres_mm"].items():
        prefix = CABIN + f"Instruments/{slot}/"
        face, = [p for key, p in meshes.items() if key.startswith(prefix) and "/" not in key[len(prefix):]]
        pts = vertices(face)
        p = (pts.max(axis=0) + pts.min(axis=0)) * 0.5
        relative = (p - plane[3, :3]) @ np.linalg.inv(plane[:3, :3])
        if slot == "magnetic_compass":
            # The compass is clear of the plate. Locate its feet in the plane
            # and measure the stand-off on the actual installed fasteners.
            root = CABIN + "InstrumentPanel/Compass/"
            base = vertices(meshes[root + "Bracket"])
            local = (base - plane[3, :3]) @ np.linalg.inv(plane[:3, :3]) * 1000
            rim = local[(abs(local[:, 1] + 6.) < 0.02) & (local[:, 2] > xy[1] - 35.)]
            if len(rim) < 32 or relative[1] > -0.1:
                raise ValueError("Missing compass stand")
            if abs(0.5 * (rim[:, 0].min() + rim[:, 0].max()) - xy[0]) > 0.16:
                raise ValueError("Off-centre compass bracket")
            screws = meshes[root + "Screws"]
            q = np.asarray(UsdGeom.Mesh(screws).GetPointsAttr().Get())
            for side in (-1, 1):
                ring = q[(q[:, 0] * side > 0.028) & (q[:, 2] < -0.028) & (abs(q[:, 1]) < 0.002)]
                if len(ring) < 14:
                    raise ValueError("Missing compass mounting head")
                centre = 0.5 * (ring.min(axis=0) + ring.max(axis=0))
                m = transform(screws)
                heads[f"compass_{side}"] = centre @ m[:3, :3] + m[3, :3]
        elif np.linalg.norm(relative[[0, 2]] * 1000 - xy) > 0.16:
            raise ValueError(f"Dial {slot} misses its pattern")
        dials[slot] = p
    # Lamp centres refer to the seats on the board. Read the lens centres
    # from the exported domes, preserving the stand-off along the normal.
    lenses = vertices(meshes[CABIN + "InstrumentPanel/WarningLenses"])
    offsets = (lenses - plane[3, :3]) @ np.linalg.inv(plane[:3, :3]) * 1000
    lamps = {}
    for key, xy in board["lamps_mm"].items():
        mask = np.linalg.norm(offsets[:, [0, 2]] - xy, axis=1) < 9.
        if mask.sum() < 24:
            raise ValueError(f"Missing warning lens at {key}")
        centre = (lenses[mask].max(axis=0) + lenses[mask].min(axis=0)) * 0.5
        lamps[key] = centre
    framing = []
    for part in ["Frames", "InteriorFrames", "Receivers", "BowSeals"]:
        mesh = meshes["/P38g/Canopy/" + part]
        indices = np.asarray(UsdGeom.Mesh(mesh).GetFaceVertexIndicesAttr().Get())
        framing.append(vertices(mesh)[indices.reshape(-1, 3)])
    return heads, dials, np.concatenate(framing), lamps


def rotation(camera):
    yaw, pitch, roll = np.deg2rad(camera[3:6])
    s, c = np.sin(yaw), np.cos(yaw)
    forward = np.array([s * np.cos(pitch), c * np.cos(pitch), np.sin(pitch)])
    right = np.array([c, -s, 0])
    down = np.cross(forward, right)
    a, b = np.sin(roll), np.cos(roll)
    return np.array([b * right + a * down, b * down - a * right, forward])


def project(camera, size, points):
    view = (points - camera[:3]) @ rotation(camera).T
    return np.array(size) * 0.5 + camera[7:] + camera[6] * view[:, :2] / view[:, 2:]


def bow_edges(triangles, side=0):
    """Actual mesh edges. The flanges extend beyond the central strap."""
    y = triangles[:, :, 1]
    if side:
        near = np.min(triangles[:, :, 0] * side, axis=1) > 0.15
        mask = (y.max(axis=1) < -0.31) & (y.min(axis=1) > -0.42) & near
    else:
        mask = (y.max(axis=1) > 0.28) & (y.min(axis=1) < 0.405)
    faces = triangles[mask]
    edges = np.stack([faces, np.roll(faces, 1, axis=1)], axis=2)
    points, indices = np.unique(edges.reshape(-1, 3), axis=0, return_inverse=True)
    pairs = np.sort(indices.reshape(-1, 2), axis=1)
    return points, np.unique(pairs, axis=0).T


class Outline:
    """Intersect projected edges with normals to the observed silhouette.

    Each observation selects the outermost intersection. A nearer trim
    strip cannot be scored as the outer edge through an intervening guide.
    """

    def __init__(self, mesh, pixels, sides):
        self.points, self.ends = mesh
        tangent = np.empty_like(pixels, dtype=float)
        # Keep alternate samples completely separate, including slopes.
        for group in np.unique(sides):
            for parity in (0, 1):
                indices = np.flatnonzero(sides == group)
                indices = indices[indices % 2 == parity]
                if len(indices) > 1:
                    tangent[indices] = np.gradient(pixels[indices], axis=0)
                else:
                    tangent[indices] = [0., 1.]
        tangent /= np.linalg.norm(tangent, axis=1)[:, None]
        self.tangent = tangent
        self.normal = np.column_stack([tangent[:, 1], -tangent[:, 0]]) * sides[:, None]
        self.base = np.sum(pixels * tangent, axis=1)
        self.origin = np.sum(pixels * self.normal, axis=1)

    def residual(self, camera, size):
        xy = project(camera, size, self.points)
        station = self.tangent @ xy.T - self.base[:, None]
        offset = self.normal @ xy.T - self.origin[:, None]
        i, j = self.ends
        positive = station >= 0
        row, edge = np.where(positive[:, i] != positive[:, j])
        a, b = i[edge], j[edge]
        t = station[row, a] / (station[row, a] - station[row, b])
        height = (1 - t) * offset[row, a] + t * offset[row, b]
        result = np.full(len(self.base), -1000.)
        np.maximum.at(result, row, height)
        return result


def epipolar(cams, sizes, points):
    """Symmetric image-plane error for fixed parts of unknown 3D position."""
    r = [rotation(c) for c in cams[:2]]
    rays = [np.column_stack(((pix - size / 2 - c[7:]) / c[6], np.ones(len(pix)))) @ rot
            for pix, c, size, rot in zip(points.transpose(1, 0, 2), cams, sizes, r)]
    delta = cams[0, :3] - cams[1, :3]
    e, f = (np.cross(delta, a) for a in rays)
    grad = [np.linalg.norm(p @ a[:2].T, axis=1) / c[6] for p, a, c in zip([f, e], r, cams)]
    return np.sum(e * rays[1], axis=1) / np.hypot(*grad)


def triangulate(cams, sizes, pixels):
    """Intersect corresponding rays without assuming the location of the fitting.

    Distances from a ray are in metres. Weight each by pixels per
    metre at the estimated depth, so no single view sets the range.
    """
    views = np.array([rotation(c) for c in cams])
    uv = (pixels - sizes / 2 - cams[:, 7:]) / cams[:, 6, None]
    rays = np.einsum("nvi,vij->nvj", np.concatenate([uv, np.ones_like(uv[..., :1])], axis=2), views)
    rays /= np.linalg.norm(rays, axis=2, keepdims=True)
    normal = np.eye(3) - rays[..., None] * rays[..., None, :]
    origins = cams[:, :3]

    def intersect(a):
        rhs = np.einsum("nvij,vj->ni", a, origins)
        return np.linalg.solve(a.sum(axis=1), rhs[..., None])[..., 0]

    depth = np.einsum("nvi,vi->nv", intersect(normal)[:, None] - origins, views[:, 2, :])
    xyz = intersect(normal * ((cams[:, 6] / depth) ** 2)[..., None, None])
    observed = np.stack([project(c, size, xyz) for c, size in zip(cams, sizes)], axis=1)
    return xyz, observed - pixels


def solve(source, heads, dials, framing):
    sizes = np.array([source[k]["size"] for k in VIEWS])
    ties = np.array(list(source["wing_ties"].values()))
    frame = np.array(list(source["frame_ties"].values()))
    bow = bow_edges(framing)
    fore, aft = [], []
    for i, k in enumerate(VIEWS):
        p = np.asarray(source[k]["bow"])
        fore.append(Outline(bow, p, np.sign(p[:, 0] - sizes[i, 0] / 2)))
        if i < 2:
            side = 2 * i - 1
            p = np.asarray(source["aft_observations"][k])
            aft.append(Outline(bow_edges(framing, side), p, np.full(len(p), side)))
    marks = []
    for k in VIEWS:
        seen = {}
        for name, points in source[k]["fixings"].items():
            if name in heads:
                seen[name] = points
            else:
                seen.update({f"{name}_{i}": p for i, p in enumerate(points) if p is not None})
        marks.append((np.array([heads[key] for key in seen]), np.array(list(seen.values())), list(seen)))

    def offsets(i, c):
        xyz, pix, _ = marks[i]
        return project(c, sizes[i], xyz) - pix, fore[i].residual(c, sizes[i])

    def residual(values):
        cams = values.reshape(3, 9)
        blocks = []
        for i, c in enumerate(cams):
            studs, bow = offsets(i, c)
            blocks.extend([studs.ravel() / 1.35, bow[::2] / 2.25, c[7:] / 24])
        blocks.append(triangulate(cams, sizes, frame)[1].ravel() / 2.8)
        blocks.append(epipolar(cams, sizes, ties) / 3)
        blocks.append(aft[0].residual(cams[0], sizes[0])[::2] / 7)
        blocks.append(np.maximum(0., aft[1].residual(cams[1], sizes[1])) / 3.5)
        return np.hstack(blocks)

    # Scans can be cropped. A weak centre prior regularises the optical
    # axis. Square pixels, no lens distortion or independent image warp.
    seed = np.array([[-0.60, -0.55, 1.08, 35, -34, -4, 1000, 0, 0],
                     [0.60, -0.52, 1.04, -35, -28, 3, 1000, 0, 0],
                     [0, -0.42, 1.17, 0, -37, 1, 980, 0, 0]])
    starts = [seed, seed * [0.94, 0.88, 0.98, 1.02, 1.08, 0, 0.91, 1, 1],
              seed * [1.17, 1.25, 1.04, 0.95, 0.92, 1.5, 1.12, 1, 1]]
    runs = [least_squares(residual, start.ravel(), loss="soft_l1", f_scale=2, max_nfev=120)
            for start in starts]
    fit = min(runs, key=lambda m: m.cost)
    if not fit.success:
        raise ValueError(fit.message)
    # An integer cut on a two-times-size sensor represents half-pixel
    # shifts exactly. Refit the extrinsics at that realizable crop.
    coarse = fit.x.reshape(3, 9)
    shift = np.round(coarse[:, 7:] * 2) / 2

    def with_crop(x):
        return np.column_stack([x.reshape(3, 7), shift])

    final = least_squares(lambda x: residual(with_crop(x)), coarse[:, :7].ravel(),
                          loss="soft_l1", f_scale=2)
    if not final.success:
        raise ValueError(final.message)
    cams = with_crop(final.x)
    output = {"start_costs": [m.cost for m in runs],
              "wing_ties_px": dict(zip(source["wing_ties"], epipolar(cams, sizes, ties))),
              "aft_left_px": aft[0].residual(cams[0], sizes[0]),
              "aft_right_border_px": aft[1].residual(cams[1], sizes[1])}
    # Calibrate first. Reconstruct the equipment in the frozen cameras.
    # The tie residuals contributed to the fit. Checks never do.
    for name, n in (("wing_ties", 2), ("wing_checks", 2), ("frame_ties", 3), ("frame_checks", 3)):
        points, errors = triangulate(cams[:n], sizes[:n], np.array(list(source[name].values())))
        output[name] = {key: {"metres": p, "offsets_px": e}
                        for key, p, e in zip(source[name], points, errors)}
    # Two views see the lower heads beneath the windshield frame. These
    # points do not contribute to the camera fit.
    sel = [0, 2]
    pixels = np.asarray(source["compass"]["lower_heads"])
    xyz, err = triangulate(cams[sel], sizes[sel], pixels)
    mount = np.array([heads[f"compass_{side}"] for side in (-1, 1)])
    hits = np.stack([project(cams[i], sizes[i], mount) for i in sel], axis=1)
    output["compass"] = {"rays_m": xyz, "ray_delta_px": err, "installed_m": mount,
                         "pitch_mm": np.linalg.norm(xyz[0] - xyz[1]) * 1000,
                         "installed_delta_px": hits - pixels}
    for i, (k, c) in enumerate(zip(VIEWS, cams)):
        studs, bow = offsets(i, c)
        seen = source[k]["dials"]
        checks = project(c, sizes[i], np.array([dials[key] for key in seen])) - list(seen.values())
        output[k] = {
            "eye_m": c[:3], "yaw_pitch_roll_deg": c[3:6], "focal_px": c[6],
            "principal_shift_px": c[7:],
            "fov_y_deg": np.rad2deg(2 * np.arctan(sizes[i, 1] / (2 * c[6]))),
            "fixing_rms_px": rms(np.linalg.norm(studs, axis=1)),
            "bow_train_rms_px": rms(bow[::2]), "bow_check_rms_px": rms(bow[1::2]),
            "dial_check_rms_px": rms(np.linalg.norm(checks, axis=1)),
            "fixings_px": dict(zip(marks[i][2], studs)), "bow_px": bow,
            "dials_px": dict(zip(seen, checks)),
        }
    return output


def detached_board(source, heads, lamps):
    """Independent pinhole view of 43-2285 for inspection off the aircraft.

    A plane constrains image registration much better than range. Penalize
    large crop offsets and start at different focal lengths. All corners
    participated in rectification, so the residuals measure agreement with
    the board pattern and must not count as independent cockpit checks.
    """
    observed = {f"{name}_{i}": p for name, row in source["patterns"].items()
                for i, p in enumerate(row) if p and f"{name}_{i}" in heads}
    pixels = np.asarray(list(observed.values()))
    points = np.asarray([heads[key] for key in observed])
    size = np.asarray(source["size"])

    def residual(c):
        offsets = project(c, size, points) - pixels
        return np.r_[offsets.ravel(), c[7:] / 20.]

    runs = []
    for focal in [1250., 3000., 5800., 12000.]:
        distance = focal / 2380.
        seed = [0., 0.8516 - distance, 0.3644 + distance * 0.10, 0., -5.75, 0., focal, 0., 0.]
        runs.append(least_squares(residual, seed, loss="soft_l1", max_nfev=300))
    fit = min(runs, key=lambda m: m.cost)
    c = fit.x
    if not fit.success or c[6] <= 0 or np.any((points - c[:3]) @ rotation(c)[2] <= 0):
        raise ValueError(f"Unusable board camera: {fit.message}")
    delta = project(c, size, points) - pixels
    return {
        "size": size, "eye_m": c[:3], "yaw_pitch_roll_deg": c[3:6],
        "focal_px": c[6], "principal_shift_px": c[7:],
        "fixing_rms_px": rms(np.linalg.norm(delta, axis=1)),
        "fixings_px": dict(zip(observed, delta)),
        "lamp_rim_delta_px": {key: project(c, size, np.array([p]))[0] - source["lamp_rims"][key]
                              for key, p in lamps.items()},
    }


def reflected_centres(path, source, fit, dials):
    """Check tangent direction after pose fitting. The local specular
    solution is a model of the first interface, independent of lighting.
    Occlusion, double reflections and the shape of the rim need image review.
    """
    stage = Usd.Stage.Open(str(path))
    pane, = [p for p in stage.Traverse()
             if p.GetAttribute("sim:primPath").Get() == "/P38g/Canopy/Glazing/Windscreen"]
    mesh = UsdGeom.Mesh(pane)
    matrix = np.array(UsdGeom.XformCache().GetLocalToWorldTransform(pane))
    faces = np.asarray(mesh.GetFaceVertexIndicesAttr().Get()).reshape(-1, 3)
    pts = np.asarray(mesh.GetPointsAttr().Get()) @ matrix[:3, :3] + matrix[3, :3]
    normals = np.asarray(mesh.GetNormalsAttr().Get()) @ np.linalg.inv(matrix[:3, :3]).T
    camera = np.r_[fit["eye_m"], fit["yaw_pitch_roll_deg"], fit["focal_px"], fit["principal_shift_px"]]
    eye, size = camera[:3], np.array(source["size"])
    screen = project(camera, size, pts)[faces]

    def unit(x):
        return x / np.linalg.norm(x)

    def check(key, pixel):
        use = ((screen.min(axis=1) <= pixel + 10) & (screen.max(axis=1) >= pixel - 10)).all(axis=1)
        indices = faces[use]
        a, b, c = (pts[indices] - eye).transpose(1, 0, 2)
        basis = np.linalg.inv(np.stack((a, b, c), axis=-1))

        def miss(xy):
            ray = unit(np.r_[(xy - 0.5 * size - camera[7:]) / camera[6], 1.] @ rotation(camera))
            weights = basis @ ray
            hit = (weights >= -1e-7).all(axis=1)
            if not hit.any():
                raise ValueError(f"{key} misses the windscreen at {xy}")
            index = np.argmax(np.where(hit, weights.sum(axis=1), -np.inf))
            origin = eye + ray / weights[index].sum()
            n = unit(weights[index] @ normals[indices[index]])
            bounce = ray - 2 * (ray @ n) * n
            target = dials[key] - origin
            return 1000 * (bounce * np.linalg.norm(target) - target)

        fit = least_squares(miss, pixel, bounds=(pixel - 9, pixel + 9))
        return {"ray_miss_mm": np.linalg.norm(miss(pixel)), "local_delta_px": fit.x - pixel,
                "residual_mm": np.linalg.norm(fit.fun)}

    return {key: check(key, np.array(xy)) for key, xy in source["quarter_light"]["centres"].items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path)
    parser.add_argument("--survey", type=Path, default=SURVEY)
    args = parser.parse_args()
    source = json.loads(args.survey.read_text())
    board = rectify(source["board"])
    heads, dials, framing, lamps = stage_marks(args.stage, board)
    report = solve(source, heads, dials, framing)
    if "quarter_light" in source["front"]:
        report["reflections"] = reflected_centres(args.stage, source["front"], report["front"], dials)
    report["detached"] = detached_board(source["board"], heads, lamps)
    table = report["detached"]
    c = np.r_[table["eye_m"], table["yaw_pitch_roll_deg"], table["focal_px"], table["principal_shift_px"]]
    centre = project(c, np.asarray(table["size"]), np.array([dials["magnetic_compass"]]))[0]
    table["installed_compass_delta_px"] = centre - source["board"]["centres"]["magnetic_compass"]
    print(json.dumps({"board": board, **report}, indent=2, default=lambda a: a.tolist(), allow_nan=False))


if __name__ == "__main__":
    main()
