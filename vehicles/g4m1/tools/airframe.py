#!/usr/bin/env python3
"""Writes the G4M1 Model 11 airframe and its K-324 livery as OpenUSD text.

Usage: python airframe.py [--flight OUT.usda]
Without arguments it writes usd/g4m1_airframe.usda and usd/g4m1_k324.usda. `--flight` writes
one flat file with the gear up and its doors shut, for comparison with in-flight photographs.
Needs numpy only. Output depends on design/*.json alone.
"""
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import canopy  # noqa: E402
import details  # noqa: E402
import powerplant  # noqa: E402
import shape  # noqa: E402
import stations  # noqa: E402
import undercarriage  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
# name: (diffuse RGB, metallic, roughness, opacity). RGB is approximate everywhere: no colour standard
# was measured. The livery layer overrides Upper, Lower and Cowl.
MATERIALS = {
    "Upper": ((0.42, 0.43, 0.42), 0.0, 0.55, 1), "Lower": ((0.42, 0.43, 0.42), 0.0, 0.55, 1), "Cowl": ((0.42, 0.43, 0.42), 0.0, 0.55, 1),
    "Glass": ((0.55, 0.60, 0.60), 0.0, 0.06, 0.28), "Metal": ((0.50, 0.51, 0.52), 0.85, 0.40, 1), "Primer": ((0.30, 0.36, 0.34), 0.1, 0.6, 1),
    "Interior": ((0.24, 0.29, 0.20), 0.0, 0.7, 1), "Seat": ((0.22, 0.24, 0.20), 0.1, 0.7, 1), "PanelBlack": ((0.03, 0.03, 0.03), 0.0, 0.6, 1),
    "DialMark": ((0.75, 0.75, 0.68), 0.0, 0.5, 1), "DialFace": ((0.09, 0.09, 0.09), 0.0, 0.35, 1), "Rubber": ((0.03, 0.03, 0.03), 0.0, 0.85, 1), "Engine": ((0.12, 0.12, 0.12), 0.5, 0.55, 1),
    "EngineCase": ((0.30, 0.31, 0.32), 0.6, 0.5, 1), "Chrome": ((0.62, 0.63, 0.64), 0.95, 0.18, 1), "PanelLine": ((0.05, 0.055, 0.05), 0.0, 0.8, 1),
    "Exhaust": ((0.17, 0.12, 0.10), 0.5, 0.7, 1), "Dark": ((0.04, 0.04, 0.04), 0.0, 0.8, 1), "Gunmetal": ((0.06, 0.06, 0.07), 0.7, 0.45, 1),
    "PropBlade": ((0.45, 0.46, 0.47), 0.8, 0.35, 1), "PropHub": ((0.38, 0.39, 0.40), 0.8, 0.45, 1), "MarkingWhite": ((0.78, 0.77, 0.73), 0.0, 0.6, 1),
    "MarkingRed": ((0.42, 0.035, 0.03), 0.0, 0.6, 1),
}
LIVERY = {"Upper": (0.085, 0.115, 0.075), "Lower": (0.085, 0.115, 0.075), "Cowl": (0.035, 0.037, 0.038)}


def num(x):
    """Shortest text of a value rounded to 0.1 mm."""
    s = f"{x:.4f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def tup(row):
    return "(" + ", ".join(num(x) for x in row) + ")"


def mesh(part, up=False):
    """A Mesh prim in the part's local frame."""
    p, n, t = part.merged()
    if up and part.joints and part.joints[0][0].startswith("gear_position"):
        _, _, axis, per, rest = part.joints[0]
        a, ang = np.array(axis), per * (0 - rest)
        k = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
        r = np.eye(3) + np.sin(ang) * k + (1 - np.cos(ang)) * k @ k
        p, n = (p - part.origin) @ r.T + part.origin, n @ r.T
    p, n = (p - part.origin) @ part.axes.T, n @ part.axes.T
    key = np.round(np.c_[p, n], 4)
    key, back = np.unique(key, axis=0, return_inverse=True)
    t = back.reshape(-1)[t]
    t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]
    p, n = key[:, :3], key[:, 3:]
    name = part.path.split("/")[-1]
    out = [f'def Mesh "{name}" (', '    prepend apiSchemas = ["MaterialBindingAPI"]', ")", "{",
           f"    float3[] extent = [{tup(p.min(0))}, {tup(p.max(0))}]", "    uniform bool doubleSided = 1",
           f"    int[] faceVertexCounts = [{', '.join(['3'] * len(t))}]", f"    int[] faceVertexIndices = [{', '.join(map(str, t.ravel()))}]",
           f"    rel material:binding = </G4m1/Looks/{part.material}>",
           f"    normal3f[] normals = [{', '.join(map(tup, n))}] (", '        interpolation = "vertex"', "    )",
           f"    point3f[] points = [{', '.join(map(tup, p))}]", '    uniform token subdivisionScheme = "none"']
    if part.uv:
        out += [f"    texCoord2f[] primvars:st = [{', '.join(map(tup, part.uv(p)))}] (", '        interpolation = "vertex"', "    )"]
    if part.role:
        out.append(f'    custom token sim:partRole = "{part.role}"')
    if "hinge" in part.attrs:
        out.append(f"    custom double3 sim:hingeAxis = {tup(part.attrs['hinge'])}")
    for i, (channel, origin, axis, per, rest) in enumerate(part.joints):
        out += [f'    custom token sim:control{i}:channel = "{channel}"', f"    custom double3 sim:control{i}:origin = {tup(origin)}",
                f"    custom double3 sim:control{i}:axis = {tup(axis)}", f"    custom double sim:control{i}:perUnit = {num(per)}",
                f"    custom double sim:control{i}:rest = {num(rest)}", f"    custom bool sim:control{i}:slides = 0"]
    if np.abs(part.origin).sum() or not np.allclose(part.axes, np.eye(3)):
        m = np.eye(4)
        m[:3, :3], m[3, :3] = part.axes, part.origin
        rows = ", ".join("(" + ", ".join(f"{x:.7f}".rstrip("0").rstrip(".").replace("-0", "-0") for x in r) + ")" for r in m)
        out += [f"    matrix4d xformOp:transform = ( {rows} )", '    uniform token[] xformOpOrder = ["xformOp:transform"]']
    return out + ["}"], len(t)


def tree(parts, up=False):
    """Nests parts by folder in Xform prims, folders in order of first use."""
    root, count = {}, 0
    for p in parts:
        *folders, name = p.path.split("/")
        at = root
        for folder in folders:
            at = at.setdefault(folder, {})
        at[name] = p

    def emit(name, node):
        nonlocal count
        if not isinstance(node, dict):
            lines, n = mesh(node, up)
            count += n
            return lines
        inner = [f"    {line}" for key, child in node.items() for line in emit(key, child)]
        return [f'def Xform "{name}"', "{", *inner, "}"]

    return [line for name, node in root.items() for line in emit(name, node)], count


def looks(which, over=False):
    """Material definitions, or livery overrides of their colours."""
    out = ['over "Looks"' if over else 'def Scope "Looks"', "{"]
    for name in which:
        rgb, metal, rough, opacity = (*[LIVERY[name]], 0.0, 0.62, 1) if over else MATERIALS[name]
        kind = "over" if over else "def Material"
        out += [f'    {kind} "{name}"', "    {"]
        if not over:
            out.append(f"        token outputs:surface.connect = </G4m1/Looks/{name}/Surface.outputs:surface>")
        out += [f'        {"over" if over else "def Shader"} "Surface"', "        {"]
        if not over:
            out.append('            uniform token info:id = "UsdPreviewSurface"')
        out += [f"            color3f inputs:diffuseColor = {tup(rgb)}", f"            float inputs:metallic = {num(metal)}",
                f"            float inputs:opacity = {num(opacity)}", f"            float inputs:roughness = {num(rough)}"]
        if not over:
            out.append("            token outputs:surface")
        out += ["        }", "    }"]
    return out + ["}"]


def stage(doc, body, sub=None, over=False):
    """A complete layer."""
    head = ["#usda 1.0", "(", '    defaultPrim = "G4m1"', f'    doc = "{doc}"', "    metersPerUnit = 1"]
    if sub:
        head.append(f"    subLayers = [@{sub}@]")
    return "\n".join(head + ['    upAxis = "Z"', ")", "", 'over "G4m1"' if over else 'def Xform "G4m1"', "{"] + ["    " + b for b in body] + ["}", ""])


def build():
    """Every airframe part, without markings."""
    parts = shape.fuselage() + canopy.canopy() + shape.wings() + shape.tailplane() + shape.fin() + shape.nacelles()
    for hand, name in ((1, "Right"), (-1, "Left")):
        c = np.array([hand * shape.NX, shape.S0, shape.NZ])
        for make in (powerplant.cowling, powerplant.exhaust, powerplant.engine, powerplant.propeller):
            parts += make(name, hand, c)
    return parts + undercarriage.main_gear() + undercarriage.tail_wheel() + details.fittings() + [stations.guns()] + stations.cockpit()


def main():
    flight = len(sys.argv) > 2 and sys.argv[1] == "--flight"
    shape.BEND[0] = shape.DIM["wing_flight_bend"] if flight else 0.0
    livery = json.loads((ROOT / "design/livery-k324.json").read_text(encoding="utf-8"))
    parts, marks = build(), details.markings(livery)
    if flight:
        body, _ = tree(parts + marks, up=True)
        Path(sys.argv[2]).write_text(stage("Gear up and wings bent, for photograph comparison only.", looks(MATERIALS) + body), encoding="utf-8", newline="\n")
        return
    body, n = tree(parts)
    (ROOT / "usd").mkdir(exist_ok=True)
    (ROOT / "usd/g4m1_airframe.usda").write_text(
        stage("Mitsubishi G4M1 Model 11, early production. Generated by tools/airframe.py; do not edit.", looks(MATERIALS) + body), encoding="utf-8", newline="\n")
    body, m = tree(marks)
    tail = ['custom string sim:tail = "K-324"']
    (ROOT / "usd/g4m1_k324.usda").write_text(
        stage("K-324, Kanoya Kokutai, over g4m1_airframe.usda. RGB values are approximate.", tail + looks(LIVERY, True) + body, "g4m1_airframe.usda", True), encoding="utf-8", newline="\n")
    print(f"{len(parts)} airframe parts, {n} triangles; {len(marks)} markings, {m} triangles")


if __name__ == "__main__":
    main()
