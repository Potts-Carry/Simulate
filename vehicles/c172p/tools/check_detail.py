# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = ["numpy==2.5.5", "usd-core==26.11"]
# ///
"""Check both composed 172P tails (D-ECJB, N53295) and optionally stage neutral clay."""

import argparse
import hashlib
import json
import shutil
from pathlib import Path

import numpy as np
from pxr import Gf, Usd, UsdGeom, UsdShade

# Pilot eye in the shared C172-family contract, expressed in USD model metres.
EYE = np.array([-0.26, 0.10, 0.53])
TAILS = (("d_ecjb", "D-ECJB"), ("n53295", "N53295"))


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
    triangles, labels, opaque_tris, opaque_labels, panels, tires = [], [], [], [], {}, {}
    for prim in stage.Traverse():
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

    # Confirm 65.0 in POH wheelbase is preserved across both tails.
    nose_y = 0.5 * (tires["NoseWheel"][:, 1].max() + tires["NoseWheel"][:, 1].min())
    main_y = 0.5 * (tires["WheelLeft"][:, 1].max() + tires["WheelLeft"][:, 1].min())
    wheelbase_in = (nose_y - main_y) / 0.0254
    check(abs(wheelbase_in - 65.0) < 0.1, f"wheelbase {wheelbase_in:.2f} in != 65.0 in")

    check(len(panels) == 14, f"{path.name}: expected 14 instrument surfaces, found {len(panels)}")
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
        f"{path.name}: {len(triangles):,} mesh triangles, 65.0 in wheelbase ({wheelbase_in:.2f} in), "
        f"14 dial centres and forward ray clear"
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
