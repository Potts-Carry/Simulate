# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = ["numpy==2.5.5", "usd-core==26.11"]
# ///
"""Independent watertightness, apron clearance, and glare-shield smoothness checks for C172P."""

import argparse
from pathlib import Path

import numpy as np
from check_detail import EYE, TAILS, check, verify_mesh
from pxr import Usd, UsdGeom

AIRFRAME = "/C172/Airframe/"
CABIN = "/C172/Cabin/"


def geometry(stage, path):
    prim = stage.GetPrimAtPath(path)
    check(prim and prim.IsA(UsdGeom.Mesh), f"missing {path} mesh")
    return verify_mesh(prim)


def combine(stage, *paths):
    triangles = []
    for path in paths:
        points, faces = geometry(stage, path)
        triangles.append(points[faces])
    return np.vstack(triangles)


def intersections(origin, ray, triangles):
    """Two-sided ray/triangle intersection; segment endpoint sits at t = 1."""
    a, b, c = triangles.transpose(1, 0, 2)
    e, f = b - a, c - a
    p = np.cross(ray, f)
    q = np.cross(origin - a, e)
    det = (e * p).sum(axis=1)
    valid = np.abs(det) > 1e-12
    inv = 1.0 / np.where(valid, det, 1.0)
    u = ((origin - a) * p).sum(axis=1) * inv
    v = (q @ ray) * inv
    inside = valid & (u >= -1e-7) & (v >= -1e-7) & (u + v <= 1.0000001)
    return ((q * f).sum(axis=1) * inv)[inside]


def check_sill(stage, border):
    """Cast rays just beneath the windscreen lower edge from both seats along its full span."""
    rim = border[(border[:, 1] > 0.395) & (border[:, 2] < 0.36)]
    check(len(rim) >= 3, "missing windscreen base")
    rim = rim[np.argsort(rim[:, 0])]
    check(rim[0, 0] < -0.53 and rim[-1, 0] > 0.53, "screen stops short of a door post")
    chord = np.diff(rim, axis=0)
    lengths = np.linalg.norm(chord, axis=1)
    check(lengths.min() > 0.001 and lengths.max() < 0.08, "discontinuous sill")
    direction = chord / lengths[:, None]
    angle = np.rad2deg(np.arccos(np.clip((direction[:-1] * direction[1:]).sum(1), -1, 1)))
    check(angle.max() < 12.0, f"faceted windscreen base, maximum bend {angle.max():.2f} deg")
    seals = combine(
        stage,
        AIRFRAME + "WindowSurrounds/WhitePaint",
        AIRFRAME + "WindowSurrounds/DoorSeal",
        CABIN + "WindowReveals/HardRubber",
        CABIN + "WindowReveals/Shroud",
        CABIN + "WindowReveals/DoorTrim",
    )
    seals = seals[(seals[:, :, 1].max(1) > 0.36) & (seals[:, :, 2].min(1) < 0.38)]
    samples = np.vstack((rim, (rim[:-1] + rim[1:]) * 0.5))
    for eye in (EYE, EYE * [-1, 1, 1]):
        for below in (0.004, 0.022):
            for target in samples - [0, 0, below]:
                hits = intersections(eye, target - eye, seals)
                check(
                    ((hits > 0) & (hits < 1.012)).any(), f"visible gap from {eye} toward {target}"
                )
    return f"{4 * len(samples)} blocked sill rays, {angle.max():.2f} deg max sill bend"


def check_glazing(stage):
    """Probe the exterior metal retaining strip on both sides of every pane boundary edge."""
    points, faces = geometry(stage, AIRFRAME + "CabinGlass")
    glass = UsdGeom.Mesh.Get(stage, AIRFRAME + "CabinGlass")
    check(glass.GetDoubleSidedAttr().Get(), "one-sided glazing")
    edges = np.stack((faces, np.roll(faces, 1, axis=1)), axis=-1).reshape(-1, 2)
    pairs, counts = np.unique(np.sort(edges, axis=1), return_counts=True, axis=0)
    check(counts.max() <= 2, "overlapping glazing")
    check(len(points) - len(pairs) + len(faces) == 7, "unexpected pane topology")
    rim = pairs[counts == 1]
    nodes = np.unique(rim)
    sill = check_sill(stage, points[nodes])
    a, b, c = points[faces].transpose(1, 0, 2)
    normals = np.zeros_like(points)
    np.add.at(normals, faces, np.cross(b - a, c - a)[:, None])
    locations = np.vstack((points[nodes], points[rim].mean(axis=1)))
    normals /= np.linalg.norm(normals, axis=1, keepdims=True)
    rays = np.vstack((normals[nodes], normals[rim].mean(axis=1)))
    metal = combine(stage, AIRFRAME + "WindowSurrounds/WhitePaint")
    low, high = metal.min(axis=1), metal.max(axis=1)
    for origin, ray in zip(locations, rays):
        local = ((high > origin - 0.013) & (low < origin + 0.013)).all(axis=1)
        hits = intersections(origin, ray / np.linalg.norm(ray), metal[local])
        near = hits[np.abs(hits) < 0.013]
        check(
            near.size and near.min() < -0.0005 and near.max() > 0.0005,
            f"unseated glass rim at {origin}",
        )
    return f"{sill}, {len(locations)} captured edge samples"


def check_apron(stage):
    """Ensure the glare shield never pierces the exterior cowl apron."""
    skin = combine(stage, AIRFRAME + "WindowSurrounds/WhitePaint", AIRFRAME + "NoseCowlingWhite")
    brow = combine(stage, CABIN + "InstrumentPanel/Shroud")
    skin = skin[(skin[:, :, 1].min(1) < 0.97) & (skin[:, :, 1].max(1) > 0.90)]
    vertical = np.array([0.0, 0.0, 1.0])
    count = 0
    for x in np.linspace(-0.36, 0.36, 37):
        for y in np.linspace(0.918, 0.94, 9):
            origin = np.array([x, y, 0.0])
            outside = intersections(origin, vertical, skin)
            inside = intersections(origin, vertical, brow)
            check(outside.size and outside.max() > 0.26, f"open apron at {origin}")
            check(not inside.size or inside.max() < outside.max(), f"exposed panel at {origin}")
            count += 1
    return f"{count} exterior apron rays"


def check_glare_smoothness(stage):
    """Verify the glare-shield arch uses >= 48 spanwise segments with smooth curvature."""
    pts, _ = geometry(stage, CABIN + "InstrumentPanel/Shroud")
    # Sample the front upper brow arch vertices near Y = 0.552 m.
    front = pts[(np.abs(pts[:, 1] - 0.552) < 0.001) & (pts[:, 2] > 0.16)]
    # Retain upper edge by keeping the highest Z within each X bucket.
    xs = np.round(front[:, 0], 4)
    upper = []
    for ux in np.unique(xs):
        band = front[xs == ux]
        upper.append(band[np.argmax(band[:, 2])])
    upper = np.array(upper)
    upper = upper[np.argsort(upper[:, 0])]
    segments = len(upper) - 1
    check(segments >= 48, f"coarse glare shield arch: only {segments} spanwise segments")
    chord = np.diff(upper[:, [0, 2]], axis=0)
    dirs = chord / np.linalg.norm(chord, axis=1, keepdims=True)
    bends = np.rad2deg(np.arccos(np.clip((dirs[:-1] * dirs[1:]).sum(axis=1), -1.0, 1.0)))
    check(bends.max() < 8.0, f"faceted glare shield arch: max bend {bends.max():.2f} deg")
    return f"brow {segments} spanwise segs, max bend {bends.max():.2f} deg"


def check_roof_clearance(stage):
    """Ensure the interior headliner stays strictly beneath the exterior cabin roof skin."""
    roof_skin = combine(stage, AIRFRAME + "CabinTrim", AIRFRAME + "HighWingTrim")
    liner = combine(stage, CABIN + "Lining/DoorTrim")
    vertical = np.array([0.0, 0.0, 1.0])
    count = 0
    for x in np.linspace(-0.42, 0.42, 15):
        for y in np.linspace(-0.70, 0.30, 11):
            origin = np.array([x, y, 0.50])
            outside = intersections(origin, vertical, roof_skin)
            inside = intersections(origin, vertical, liner)
            if outside.size and inside.size:
                check(
                    inside.max() < outside.max(),
                    f"headliner pierces exterior roof at x={x:.3f}, y={y:.3f} "
                    f"(liner z={0.50 + inside.max():.4f} >= roof z={0.50 + outside.max():.4f})",
                )
            count += 1
    return f"{count} roof clearance rays"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    args = parser.parse_args()
    for stem, _ in TAILS:
        stage = Usd.Stage.Open(str(args.package.resolve() / f"usd/{stem}.usda"))
        print(
            f"{stem}: {check_glazing(stage)}, {check_apron(stage)}, "
            f"{check_roof_clearance(stage)}, {check_glare_smoothness(stage)}"
        )


if __name__ == "__main__":
    main()
