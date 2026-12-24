# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = ["numpy==2.5.5", "usd-core==26.11"]
# ///
"""Check both composed 172P tails (D-ECJB, N53295), POH stations, BOGEY contacts, and stage clay."""

import argparse
import hashlib
import json
import shutil
import xml.etree.ElementTree as ET
from pathlib import Path

import numpy as np
from pxr import Gf, Usd, UsdGeom, UsdShade

# Pilot eye in the shared C172-family contract, expressed in USD model metres.
EYE = np.array([-0.26, 0.10, 0.53])
TAILS = (("d_ecjb", "D-ECJB"), ("n53295", "N53295"))
PRIMITIVE_TYPES = (UsdGeom.Cube, UsdGeom.Cylinder, UsdGeom.Cone, UsdGeom.Sphere)


def check(ok, description):
    if not ok:
        raise ValueError(description)


def first_hit(triangles, labels, direction):
    """Two-sided Möller–Trumbore ray test against the assembled neutral USD meshes."""
    direction = direction / np.linalg.norm(direction)
    a, b, c = triangles.transpose(1, 0, 2)
    e1, e2 = b - a, c - a
    p = np.cross(direction, e2)
    det = np.sum(p * e1, axis=1)
    valid = np.abs(det) > 1e-11
    inv = 1.0 / np.where(valid, det, 1.0)
    t = EYE - a
    q = np.cross(t, e1)
    u = np.sum(t * p, axis=1) * inv
    v = (q @ direction) * inv
    depth = np.sum(e2 * q, axis=1) * inv
    hit = valid & (u >= 0) & (v >= 0) & (u + v <= 1) & (depth > 0)
    check(hit.any(), f"empty ray from pilot eye along {direction}")
    return labels[int(np.argmin(np.where(hit, depth, np.inf)))]


def verify_stations(package, tires, wing, disc):
    """Independent check against packed POH D1220-13PH landmarks and JSBSim BOGEY contacts."""
    geometry = json.loads((package / "geometry/landmarks.json").read_text())
    stations = {item["name"]: item["station_in"] for item in geometry["landmarks"]}
    model = ET.parse(package / "fdm/c172p.xml")
    x = np.abs(wing[:, 0])
    edges = []
    for n in range(6, 25):
        band = wing[(x >= n * 0.1) & (x < (n + 1) * 0.1), 1]
        if len(band):
            edges.append(float(band.max()))
    datum = sorted(edges)[len(edges) // 2] + stations["wing leading edge"] * 0.0254
    centre = (disc.max(axis=0) + disc.min(axis=0)) * 0.5
    check(
        abs(centre[1] - datum + stations["propeller disc"] * 0.0254) < 1e-5,
        "propeller disc off POH station",
    )
    # 75-inch McCauley 1C160/DTM7557 radius = 37.5 in.
    check(
        abs(np.linalg.norm(disc - centre, axis=1).max() - 37.5 * 0.0254) < 1e-5,
        "wrong 75-in propeller disc radius",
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
        check(
            np.linalg.norm(np.subtract(actual, target)) < 0.000127,
            f"{wheel} contact {actual} off FDM target {target}",
        )


def verify_mesh(prim):
    mesh = UsdGeom.Mesh(prim)
    path = prim.GetPath()
    points = np.asarray(mesh.GetPointsAttr().Get())
    normals = np.asarray(mesh.GetNormalsAttr().Get())
    check(np.isfinite(points).all(), f"{path} non-finite point")
    check(
        points.shape == normals.shape
        and np.allclose(np.linalg.norm(normals, axis=1), 1.0, atol=0.01),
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


def verify_stage(path, expected_reg):
    stage = Usd.Stage.Open(str(path))
    check(stage.GetDefaultPrim().GetAttribute("sim:enclosedCabin").Get(), "missing enclosedCabin")
    registration = stage.GetPrimAtPath("/C172/Cabin/InstrumentPanel/Placards/Registration")
    check(
        registration and registration.GetAttribute("sim:placard").Get() == expected_reg,
        f"wrong registration placard on {path.name}",
    )
    triangles, labels, opaque_tris, opaque_labels, panels, tires, wing = [], [], [], [], {}, {}, []
    disc = None
    for prim in stage.Traverse():
        for prim_type in PRIMITIVE_TYPES:
            check(not prim.IsA(prim_type), f"raw primitive remains in composed stage: {prim.GetPath()}")
        if not prim.IsA(UsdGeom.Mesh):
            continue
        points, faces = verify_mesh(prim)
        name = str(prim.GetPath())
        role = prim.GetAttribute("sim:partRole").Get()
        tris = points[faces]
        triangles.append(tris)
        labels.extend([name] * len(faces))
        if role != "cabin_glass":
            opaque_tris.append(tris)
            opaque_labels.extend([name] * len(faces))
        if "/Instruments/" in name and role == "display_surface":
            panels[name] = points.mean(axis=0)
        if prim.GetName() == "Tire":
            tires[prim.GetParent().GetName()] = points
        if role == "wing_structure":
            wing.append(points)
        if prim.GetName() == "PropellerDisc":
            disc = points

    check(disc is not None, "missing propeller disc")
    verify_stations(path.parents[1], tires, np.vstack(wing), disc)
    check(len(panels) == 15, f"{path.name}: expected 15 instrument surfaces, found {len(panels)}")
    triangles = np.vstack(triangles)
    opaque_tris = np.vstack(opaque_tris)
    check(
        first_hit(triangles, labels, np.array([0.0, 1.0, 0.0])) == "/C172/Airframe/CabinGlass",
        "pilot forward horizon obstructed",
    )
    for target, center in panels.items():
        hit = first_hit(opaque_tris, opaque_labels, center - EYE)
        visible = (
            hit.startswith(target + "/Well/") if target.endswith("/attitude") else hit == target
        )
        check(visible, f"{hit} masks {target}")
    print(
        f"{path.name}: {len(triangles):,} mesh triangles, 0 raw primitives, "
        f"3 POH axle/contact + 75-in prop checks, 15 dial centres & forward ray clear"
    )


def stage_clay(source, dest, manifest):
    """Write neutral matte-clay material overrides to a fresh disposable package directory."""
    dest.mkdir(parents=True)
    for asset in manifest["assets"]:
        target = dest / asset
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source / asset, target)
    for stem, _ in TAILS:
        stage = Usd.Stage.Open(str(dest / f"usd/{stem}.usda"))
        for prim in stage.Traverse():
            grain = prim.GetAttribute("sim:grainPitchM")
            if grain:
                grain.Set(0.0)
            relief = prim.GetAttribute("sim:relief")
            if relief:
                relief.Set("plain")
            if not prim.IsA(UsdShade.Shader):
                continue
            opacity = prim.GetAttribute("inputs:opacity").Get()
            if opacity is not None and opacity < 1.0:
                continue
            for key, value in (
                ("diffuseColor", Gf.Vec3f(0.42)),
                ("roughness", 0.67),
                ("metallic", 0.0),
                ("emissiveColor", Gf.Vec3f(0.0)),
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
    parser.add_argument("--clay", type=Path, help="new disposable clay package directory")
    args = parser.parse_args()
    source = args.package.resolve()
    manifest = json.loads((source / "syspack.json").read_text())
    check(manifest["id"] == "c172p", "select the c172p package")
    for name, record in manifest["assets"].items():
        asset = (source / name).resolve()
        check(asset.is_relative_to(source), f"{name} escapes the package")
        data = asset.read_bytes()
        check(
            record["sha256"] == hashlib.sha256(data).hexdigest()
            and record["size_bytes"] == len(data),
            f"{name} package digest mismatch",
        )
    for stem, reg in TAILS:
        verify_stage(source / f"usd/{stem}.usda", reg)
    if args.clay:
        stage_clay(source, args.clay.resolve(), manifest)


if __name__ == "__main__":
    main()
