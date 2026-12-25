# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = ["numpy==2.5.5", "usd-core==26.11"]
# ///
"""Check both composed 172S tails. Optionally stage neutral clay for the GPU audit."""

import argparse
import hashlib
import json
import shutil
import xml.etree.ElementTree as ET
from pathlib import Path

import numpy as np
from pxr import Gf, Usd, UsdGeom, UsdShade

# The eye in sim-scenario's C172S contract, expressed in the USD frame.
EYE = np.array([-0.26, 0.10, 0.53])
TAILS = ("n642sp", "n172sp")


def check(ok, description):
    if not ok:
        raise ValueError(description)


def first_hit(triangles, labels, direction):
    """Two-sided Möller–Trumbore test against the assembled, neutral USD meshes."""
    direction = direction / np.linalg.norm(direction)
    a, b, c = triangles.transpose(1, 0, 2)
    e1, e2 = b - a, c - a
    p = np.cross(direction, e2)
    det = np.sum(p * e1, axis=1)
    valid = abs(det) > 1e-11
    inv = 1 / np.where(valid, det, 1.0)
    t = EYE - a
    q = np.cross(t, e1)
    u = np.sum(t * p, axis=1) * inv
    v = (q @ direction) * inv
    depth = np.sum(e2 * q, axis=1) * inv
    hit = valid & (u >= 0) & (v >= 0) & (u + v <= 1) & (depth > 0)
    check(hit.any(), f"empty ray from pilot eye along {direction}")
    return labels[np.argmin(np.where(hit, depth, np.inf))]


def verify_stations(package, tires, wing, disc):
    """Independent check against the packed POH stations and JSBSim contacts."""
    geometry = json.loads((package / "geometry/landmarks.json").read_text())
    stations = {item["name"]: item["station_in"] for item in geometry["landmarks"]}
    model = ET.parse(package / "fdm/c172s.xml")
    # Same 100 mm wing bins as the renderer. Exclude fittings and the moving skins.
    x = np.abs(wing[:, 0])
    edges = []
    for n in range(6, 25):
        band = wing[(x >= n * 0.1) & (x < (n + 1) * 0.1), 1]
        if len(band):
            edges.append(float(band.max()))
    datum = sorted(edges)[len(edges) // 2] + stations["wing leading edge"] * 0.0254
    centre = (disc.max(axis=0) + disc.min(axis=0)) * 0.5
    check(
        abs(centre[1] - datum + stations["propeller disc"] * 0.0254) < 1e-5, "disc off POH station"
    )
    check(
        abs(np.linalg.norm(disc - centre, axis=1).max() - 38 * 0.0254) < 1e-5, "wrong disc radius"
    )
    for wheel, contact in (
        ("NoseWheel", "NOSE"),
        ("WheelLeft", "LEFT_MAIN"),
        ("WheelRight", "RIGHT_MAIN"),
    ):
        points = tires[wheel]
        axle = (points.max(axis=0) + points.min(axis=0)) * 0.5
        arm = stations["nose axle" if contact == "NOSE" else "main axles"]
        check(abs(axle[1] - datum + arm * 0.0254) < 1e-5, f"{wheel} off POH station")
        node = model.find(f'.//contact[@name="{contact}"]/location')
        check(node is not None and node.get("unit") == "IN", f"invalid FDM contact {contact}")
        aft, lateral, up = [float(node.findtext(axis)) * 0.0254 for axis in "xyz"]
        y = datum + geometry["source_station_offset_in"] * 0.0254 - aft
        actual = (axle[0], axle[1], points[:, 2].min())
        target = (lateral, y, centre[2] + up)
        # Contact X is rounded to the nearest 0.01 inch in fdm/c172s.xml.
        check(
            np.linalg.norm(np.subtract(actual, target)) < 0.000127, f"{wheel} contact off {target}"
        )


def verify_mesh(prim):
    mesh = UsdGeom.Mesh(prim)
    path = prim.GetPath()
    points = np.asarray(mesh.GetPointsAttr().Get())
    normals = np.asarray(mesh.GetNormalsAttr().Get())
    check(np.isfinite(points).all(), f"{path} non-finite point")
    check(
        points.shape == normals.shape
        and np.allclose(np.linalg.norm(normals, axis=1), 1, atol=0.01),
        f"{path} invalid vertex normal",
    )
    counts = np.asarray(mesh.GetFaceVertexCountsAttr().Get())
    faces = np.asarray(mesh.GetFaceVertexIndicesAttr().Get()).reshape(-1, 3)
    check(len(faces) == len(counts) and (counts == 3).all(), f"{path} non-triangular")
    check(faces.min() >= 0 and faces.max() < len(points), f"{path} invalid index")
    check(UsdShade.MaterialBindingAPI(prim).ComputeBoundMaterial()[0], f"{path} missing material")
    transform = np.asarray(mesh.ComputeLocalToWorldTransform(0))
    world = points @ transform[:3, :3] + transform[3, :3]
    a, b, c = world[faces].transpose(1, 0, 2)
    check((np.linalg.norm(np.cross(b - a, c - a), axis=1) > 1e-10).all(), f"{path} degenerate face")
    return world, faces


def verify_stage(path):
    stage = Usd.Stage.Open(str(path))
    check(stage.GetDefaultPrim().GetAttribute("sim:enclosedCabin").Get(), "missing cabin")
    registration = stage.GetPrimAtPath("/C172/Cabin/InstrumentPanel/Placards/Registration")
    check(registration.GetAttribute("sim:placard").Get() == path.stem.upper(), "wrong registration")
    triangles, labels, dial_triangles, dial_labels, panels, tires, wing = [], [], [], [], {}, {}, []
    disc = None
    for prim in stage.Traverse():
        if not prim.IsA(UsdGeom.Mesh):
            continue
        points, faces = verify_mesh(prim)
        name = str(prim.GetPath())
        tri = points[faces]
        triangles.append(tri)
        labels.extend([name] * len(faces))
        if prim.GetName() == "CoverGlass":
            mat = UsdShade.MaterialBindingAPI(prim).ComputeBoundMaterial()[0]
            shader = mat.GetPrim().GetChild("PreviewSurface")
            opacity = shader.GetAttribute("inputs:opacity").Get() if shader else None
            check(opacity is not None and 0 < opacity < 0.25, f"{name} must be transparent glass")
        else:
            dial_triangles.append(tri)
            dial_labels.extend([name] * len(faces))
        if "/Instruments/" in name and prim.GetAttribute("sim:partRole").Get() == "display_surface":
            panels[name] = points.mean(axis=0)
        if prim.GetName() == "Tire":
            tires[prim.GetParent().GetName()] = points
        if prim.GetAttribute("sim:partRole").Get() == "wing_structure":
            wing.append(points)
        if prim.GetName() == "PropellerDisc":
            disc = points
    check(disc is not None, "missing propeller disc")
    verify_stations(path.parents[1], tires, np.vstack(wing), disc)
    check(len(panels) == 15, f"{path} wrong count of instrument surfaces")
    triangles = np.vstack(triangles)
    dial_triangles = np.vstack(dial_triangles)
    check(
        first_hit(triangles, labels, np.array([0, 1, 0])) == "/C172/Airframe/CabinGlass",
        "pilot horizon obstructed",
    )
    for target, center in panels.items():
        hit = first_hit(dial_triangles, dial_labels, center - EYE)
        visible = (
            hit.startswith(target + "/Well/") if target.endswith("/attitude") else hit == target
        )
        check(visible, f"{hit} masks {target}")
    print(
        f"{path.name}: {len(triangles):,} mesh triangles, 3 axle and contact checks, "
        f"15 dial centres and forward ray clear"
    )


def stage_clay(source, dest, manifest):
    """Write neutral material overrides to a fresh, disposable package only."""
    dest.mkdir(parents=True)
    for asset in manifest["assets"]:
        target = dest / asset
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source / asset, target)
    for tail in TAILS:
        stage = Usd.Stage.Open(str(dest / f"usd/{tail}.usda"))
        for prim in stage.Traverse():
            # Stipple is a geometry attribute, independent of the USD material.
            grain = prim.GetAttribute("sim:grainPitchM")
            if grain:
                grain.Set(0.0)
            relief = prim.GetAttribute("sim:relief")
            if relief:
                relief.Set("plain")
            if not prim.IsA(UsdShade.Shader):
                continue
            opacity = prim.GetAttribute("inputs:opacity").Get()
            if opacity is not None and opacity < 1:
                continue
            for key, value in (
                ("diffuseColor", Gf.Vec3f(0.42)),
                ("roughness", 0.67),
                ("metallic", 0.0),
                ("emissiveColor", Gf.Vec3f(0)),
            ):
                attr = prim.GetAttribute("inputs:" + key)
                if attr:
                    attr.Set(value)
        stage.GetRootLayer().Save()
    for asset, record in manifest["assets"].items():
        data = (dest / asset).read_bytes()
        record.update(sha256=hashlib.sha256(data).hexdigest(), size_bytes=len(data))
    (dest / "syspack.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"staged clay at {dest}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    parser.add_argument("--clay", type=Path, help="new disposable package directory")
    args = parser.parse_args()
    source = args.package.resolve()
    manifest = json.loads((source / "syspack.json").read_text())
    check(manifest["id"] == "c172s", "select the S model")
    for name, record in manifest["assets"].items():
        asset = (source / name).resolve()
        check(asset.is_relative_to(source), f"{name} escapes the package")
        data = asset.read_bytes()
        check(
            record["sha256"] == hashlib.sha256(data).hexdigest()
            and record["size_bytes"] == len(data),
            f"{name} package mismatch",
        )
    for tail in TAILS:
        verify_stage(source / f"usd/{tail}.usda")
    if args.clay:
        stage_clay(source, args.clay.resolve(), manifest)


if __name__ == "__main__":
    main()
