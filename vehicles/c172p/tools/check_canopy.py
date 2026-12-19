# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = ["numpy==2.5.5", "usd-core==26.11"]
# ///
"""Independent watertightness, apron/roof clearance, handle, antenna, and smoothness checks for C172P."""

import argparse
from pathlib import Path

import numpy as np
from check_detail import EYE, TAILS, check, verify_mesh
from pxr import Usd, UsdGeom

AIRFRAME = "/C172/Airframe/"
CABIN = "/C172/Cabin/"
FIREWALL = 0.44942 + 25.90 * 0.0254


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


def check_handles(stage):
    """Verify both feet of both cowl grab handles penetrate into the reshaped cowling skin."""
    shell = combine(stage, AIRFRAME + "NoseCowlingWhite")
    handles = combine(stage, AIRFRAME + "CowlHardware/WhitePaint")
    up = np.array([0.0, 0.0, 1.0])
    for x in (-0.429, 0.429):
        for y in (0.950, 1.062):
            foot = np.array([x, y, 0.0])
            skin = intersections(foot, up, shell)
            grip = intersections(foot, up, handles)
            check(
                skin.size and grip.size and grip.min() < skin.max() < grip.max(),
                f"grab handle detached at {foot}",
            )


def under_foot(surface, gasket, fairing, foot, normal, mount):
    """Verify substrate, rubber gasket, and antenna fairing overlap continuously at `foot`."""
    substrate = intersections(foot, normal, surface)
    check(substrate.size, f"{mount} misses supporting skin at {foot}")
    skin = substrate.max()
    pad = intersections(foot, normal, gasket)
    pad = pad[np.abs(pad - skin) < 0.008]
    body = intersections(foot, normal, fairing)
    check(len(pad) >= 2 and pad.min() < skin < pad.max(), f"floating gasket on {mount}")
    check(
        len(body) >= 2 and body.min() <= pad.max() and body.max() > pad.max(),
        f"{mount} misses gasket",
    )
    return foot + normal * skin


def check_mount(stage, surface, foot, normal, mount, dx, dy):
    """Check centre and four quadrants of a seated antenna base."""
    gasket = combine(stage, AIRFRAME + "AntennaHardware/DoorSeal")
    fairing = combine(stage, AIRFRAME + mount)
    for u in (-1, 1):
        for v in (-1, 1):
            offset = np.multiply(dx, u) + np.multiply(dy, v)
            under_foot(surface, gasket, fairing, foot + offset, normal, mount)
    return under_foot(surface, gasket, fairing, foot, normal, mount)


def check_joint(stage, rod, path):
    """Test antenna rod overlap into its boot or ferrule along the shaft's SVD principal axis."""
    centre = rod.mean(axis=0)
    _, _, axes = np.linalg.svd(rod - centre, full_matrices=False)
    axis = axes[0]
    distance = (rod - centre) @ axis
    stops = intersections(centre, axis, combine(stage, AIRFRAME + path))
    check(len(stops) >= 2, f"rod misses {path}")
    overlap = min(stops.max(), distance.max()) - max(stops.min(), distance.min())
    check(overlap > 0.001, f"rod detached from {path}")
    ends = centre + np.outer([distance.min(), distance.max()], axis)
    return ends[np.argsort(ends[:, 2])]


def check_antennas(stage):
    """Verify all 7 sculpted 1980s C172P antennas seat flush with continuous joints."""
    roof = combine(stage, AIRFRAME + "CabinTrim", AIRFRAME + "HighWingTrim")
    fin = combine(stage, AIRFRAME + "CabinWhite", AIRFRAME + "CabinTrim")
    fuselage = combine(
        stage,
        AIRFRAME + "CabinWhite",
        AIRFRAME + "CabinStripe",
        AIRFRAME + "CabinTrim",
        AIRFRAME + "GearStruts",
    )

    for side, comm, label in ((1, "Com1Whip", "Right"), (-1, "Com2Whip", "Left")):
        base = np.array([0.440 * side, FIREWALL - 61.2 * 0.0254, 0.0])
        root = check_mount(
            stage, roof, base, np.array([0.0, 0.0, 1.0]), comm + "Base", [0.015, 0, 0], [0, 0.027, 0]
        )
        rod, _ = geometry(stage, AIRFRAME + comm)
        _, tip = check_joint(stage, rod, comm + "Base")
        check(tip[1] < root[1] - 0.35 and tip[2] > root[2] + 0.25, f"bad rake on {comm}")

        foot = np.array([0.0, FIREWALL - 253.4 * 0.0254, 1.315])
        anchor = check_mount(
            stage, fin, foot, np.array([side, 0.0, 0.0]), "VorMount" + label, [0, 0.024, 0], [0, 0, 0.008]
        )
        whisker, _ = geometry(stage, AIRFRAME + "VorElement" + label)
        check_joint(stage, whisker, "AntennaHardware/Fasteners")
        spread = (whisker - anchor) * np.array([side, -1.0, 1.0])
        check(
            spread[:, 0].max() > 0.46 and spread[:, 1].max() > 0.26, f"reversed NAV element {label}"
        )
        check(np.abs(spread[:, 2]).max() < 0.005, f"sagging NAV element {label}")

    # Dorsal ELT whip base + chrome ferrule overlap.
    check_mount(
        stage, fuselage, np.array([0.0, -1.92, 0.0]), np.array([0.0, 0.0, 1.0]), "EltWhipBase",
        [0.008, 0, 0], [0, 0.018, 0],
    )
    elt_rod, _ = geometry(stage, AIRFRAME + "EltWhip")
    check_joint(stage, elt_rod, "AntennaHardware/Chrome")

    # Belly transponder blade and marker-beacon canoe mounts.
    check_mount(
        stage, fuselage, np.array([0.0, 0.55, 0.0]), np.array([0.0, 0.0, -1.0]),
        "TransponderAntenna", [0.006, 0, 0], [0, 0.014, 0],
    )
    check_mount(
        stage, fuselage, np.array([0.0, -1.60, 0.0]), np.array([0.0, 0.0, -1.0]),
        "MarkerBeaconAntenna", [0.016, 0, 0], [0, 0.055, 0],
    )
    return "7 seated antenna mounts + 5 whip/rod joints"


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


def check_glare_smoothness(stage):
    """Verify the glare-shield arch uses >= 48 spanwise segments with smooth curvature."""
    pts, _ = geometry(stage, CABIN + "InstrumentPanel/Shroud")
    front = pts[(np.abs(pts[:, 1] - 0.552) < 0.001) & (pts[:, 2] > 0.16)]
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    args = parser.parse_args()
    for stem, _ in TAILS:
        stage = Usd.Stage.Open(str(args.package.resolve() / f"usd/{stem}.usda"))
        check_handles(stage)
        print(
            f"{stem}: {check_glazing(stage)}, {check_apron(stage)}, "
            f"{check_roof_clearance(stage)}, {check_antennas(stage)}, "
            f"{check_glare_smoothness(stage)}"
        )


if __name__ == "__main__":
    main()
