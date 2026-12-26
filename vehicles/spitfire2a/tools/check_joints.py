#!/usr/bin/env python3
"""Finds steps in shade: points that two meshes share but shade with different normals.

Run: uv run --no-project --python 3.12 --with usd-core --with numpy python check_joints.py [layer.usda]
Paint zones of one skin must agree, except across a true crease of more than CREASE degrees such as a trailing edge. Between parts the angle is printed, because an edge there may be real.
"""
import collections
import pathlib
import sys

import numpy as np
from pxr import Usd, UsdGeom

CREASE = 32.0  # as in airframe.py
ZONES = ("SkinBrown", "SkinLower", "SkinPort", "Line", "Dark", "Cockpit", "Metal")


def base(name):
    """The part a paint zone was cut from."""
    return next((name[: -len(z)] for z in ZONES if name.endswith(z)), name)


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else str(pathlib.Path(__file__).resolve().parent.parent / "usd" / "spitfire2a_airframe.usda")
    where = collections.defaultdict(list)
    stage = Usd.Stage.Open(path)  # the stage must outlive the walk
    for prim in stage.Traverse():
        if prim.IsA(UsdGeom.Mesh):
            mesh = UsdGeom.Mesh(prim)
            m = np.array(mesh.ComputeLocalToWorldTransform(0))
            points = np.array(mesh.GetPointsAttr().Get()) @ m[:3, :3] + m[3, :3]
            normals = np.array(mesh.GetNormalsAttr().Get()) @ m[:3, :3]
            for q, n in zip(points, normals):
                where[tuple(np.round(q, 3))].append((prim.GetName(), n / np.linalg.norm(n)))
    worst, between = 0.0, collections.defaultdict(list)
    zone_steps = collections.Counter()
    for shared in where.values():
        for i, (a, n) in enumerate(shared):
            by_other = collections.defaultdict(list)
            for b, k in shared[i + 1:]:
                if b != a:
                    by_other[b].append(np.degrees(np.arccos(np.clip(n @ k, -1, 1))))
            for b, angles in by_other.items():
                if base(a) != base(b):
                    between[tuple(sorted((base(a), base(b))))].append(min(angles))
    # A crease inside one skin repeats a point with several normals, so each zone's nearest normal counts.
    for shared in where.values():
        names = {}
        for a, n in shared:
            names.setdefault(a, []).append(n)
        for a in names:
            for b in names:
                if a < b and base(a) == base(b):
                    step = min(np.degrees(np.arccos(np.clip(n @ k, -1, 1))) for n in names[a] for k in names[b])
                    if step < CREASE - 1:
                        worst = max(worst, step)
                        zone_steps[(a, b)] += step > 1.5
    # Up to five single points per pair sit where a crease runs out; a joint in the skin would give dozens.
    bad = {'/'.join(k): c for k, c in zone_steps.items() if c > 5}
    print(f"{'FAIL' if bad else 'ok  '} paint zones of one skin: {sum(zone_steps.values())} single points differ, largest {worst:.1f} deg {bad or ''}")
    for pair, angles in sorted(between.items()):
        if len(angles) > 5:
            print(f"     {pair[0]:18s} {pair[1]:18s} {len(angles):4d} shared points, median {np.median(angles):5.1f}, largest {max(angles):5.1f} deg")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
