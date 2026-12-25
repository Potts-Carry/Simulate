#!/usr/bin/env python3
"""Writes usd/bf109e4_airframe.usda from the parametric shape.

The model is original: every vertex comes from the shape modules beside this file. No mesh or texture from
another product or photograph is copied.
"""
import copy
import os

import cockpit
import details
import hood
import openings
import paint
import shape
import skin
import tail
import wing
from skin import cross, unit

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "usd", "bf109e4_airframe.usda")
# diffuse linear RGB, metallic, roughness, opacity, emissive
MATERIALS = {  
    # RLM 71 and 02 above, 65 below, 04 on cowling and rudder, 70 on spinner and blades: ASSUMED names, approximate RGB
    "Skin": ((0.050, 0.062, 0.040), 0.0, 0.62, 1, 0), "SkinTwo": ((0.150, 0.165, 0.120), 0.0, 0.62, 1, 0), "SkinLower": ((0.300, 0.400, 0.420), 0.0, 0.6, 1, 0),
    "Tone1": ((0.238, 0.310, 0.310), 0.0, 0.6, 1, 0), "Tone2": ((0.172, 0.220, 0.205), 0.0, 0.6, 1, 0), "Tone3": ((0.108, 0.138, 0.115), 0.0, 0.62, 1, 0),
    "Cowl": ((0.700, 0.420, 0.012), 0.0, 0.5, 1, 0), "Rudder": ((0.700, 0.420, 0.012), 0.0, 0.5, 1, 0),
    "Spinner": ((0.028, 0.042, 0.030), 0.0, 0.4, 1, 0), "SpinnerWhite": ((0.72, 0.72, 0.70), 0.0, 0.45, 1, 0), "Blade": ((0.022, 0.03, 0.024), 0.0, 0.45, 1, 0),
    "Dark": ((0.012, 0.012, 0.013), 0.0, 0.8, 1, 0), "Core": ((0.05, 0.045, 0.035), 0.4, 0.7, 1, 0),
    "Metal": ((0.42, 0.43, 0.44), 0.8, 0.4, 1, 0), "Exhaust": ((0.05, 0.035, 0.028), 0.4, 0.75, 1, 0),
    "Rubber": ((0.018, 0.018, 0.019), 0.0, 0.85, 1, 0), "Gear": ((0.30, 0.34, 0.32), 0.0, 0.5, 1, 0),
    "Line": ((0.05, 0.05, 0.048), 0.0, 0.7, 1, 0),
    "Interior": ((0.16, 0.18, 0.15), 0.0, 0.8, 1, 0), "Cockpit": ((0.10, 0.11, 0.10), 0.0, 0.8, 1, 0),
    "Panel": ((0.022, 0.024, 0.026), 0.0, 0.75, 1, 0), "Card": ((0.55, 0.53, 0.45), 0.0, 0.8, 1, 0), "Leather": ((0.055, 0.032, 0.020), 0.0, 0.8, 1, 0),
    "Webbing": ((0.36, 0.31, 0.22), 0.0, 0.9, 1, 0), "Lamp": ((0.05, 0.16, 0.06), 0.0, 0.3, 1, 0), "Yellow": ((0.60, 0.40, 0.02), 0.0, 0.5, 1, 0),
    "Red": ((0.40, 0.02, 0.02), 0.0, 0.5, 1, 0),
    "Frame": ((0.16, 0.18, 0.17), 0.0, 0.55, 1, 0), "Glass": ((0.75, 0.80, 0.80), 0.0, 0.05, 0.16, 0),
}


def weld(found, uv=None):
    """Indexed vertices of some faces: positions, normals, triangles, texture coordinates."""
    where, points, normals, tris = {}, [], [], []
    for corners, _ in found:
        tri = []
        for c in corners:
            m = unit(c[3:]) or (0.0, 0.0, 1.0)
            key = (tuple(round(k, 4) for k in c[:3]), tuple(round(k, 2) for k in m))
            if key not in where:
                where[key] = len(points)
                points.append(tuple(c[:3]))
                normals.append(m)
            tri.append(where[key])
        if len(set(tri)) == 3:
            tris.append(tri)
    return points, normals, tris, [uv(p) for p in points] if uv else None


def hinge_frame(part):
    """Rows of the part's rest matrix: local X lies on the hinge line, pointing right or up."""
    if hasattr(part, "frame"):
        return part.frame
    a, b = part.hinge
    if part.role == "rudder":
        return (1, 0, 0), (0, 1, 0), (0, 0, 1), a
    if b[0] < a[0]:
        a, b = b, a
    x = unit([q - p for p, q in zip(a, b)])
    y = unit(cross((0, 0, 1), x))
    return x, y, cross(x, y), a


def number(v, places=4):
    """A short decimal without a negative zero."""
    text = f"{v:.{places}f}".rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


def triple(v, places=4):
    """A USD tuple."""
    return "(" + ", ".join(number(c, places) for c in v) + ")"


def mesh(part, name, pad):
    """One Mesh prim."""
    points, normals, tris, uvs = weld(part.faces, getattr(part, "uv", None))
    lines, joints = [], part.joints
    if hasattr(part, "hinge") or hasattr(part, "frame"):
        x, y, z, o = hinge_frame(part)
        into = lambda v: tuple(sum(a * b for a, b in zip(v, axis)) for axis in (x, y, z))
        points = [into([a - b for a, b in zip(p, o)]) for p in points]
        normals = [into(n) for n in normals]
        joints = [(c, into([a - b for a, b in zip(p, o)]), into(axis), *rest) for c, p, axis, *rest in joints]
        rows = ", ".join("(" + ", ".join(f"{c:.7f}" for c in r) + f", {w})" for r, w in ((x, 0), (y, 0), (z, 0), (o, 1)))
        lines += [f"matrix4d xformOp:transform = ( {rows} )", 'uniform token[] xformOpOrder = ["xformOp:transform"]']
        if part.role == "rudder":
            axis = unit([q - p for p, q in zip(*part.hinge)])
            lines.append(f"custom double3 sim:hingeAxis = {triple(axis, 6)}")
        if hasattr(part, "turns"):
            lines.append(f"custom double3 sim:hingeAxis = {triple(part.turns)}")
    if hasattr(part, "at"):
        shift = lambda p: tuple(a - b for a, b in zip(p, part.at))
        points, joints = [shift(p) for p in points], [(c, shift(o), *rest) for c, o, *rest in joints]
        lines += [f"double3 xformOp:translate = {triple(part.at, 5)}", 'uniform token[] xformOpOrder = ["xformOp:translate"]']
    material = part.mat
    lines += [f'custom token sim:partRole = "{part.role}"', f"rel material:binding = </BF109E4/Materials/Mat{material}>"]
    if getattr(part, "pixels", None):
        lines.append("custom int2 sim:liveScreen = ({}, {})".format(*part.pixels))
    for i, (channel, origin, axis, per_unit, *rest) in enumerate(joints):
        at_rest, slides = (rest + [1.0, False])[:2] if not rest else (rest[0], rest[1])
        c = f"sim:control{i}"
        lines += [f'custom token {c}:channel = "{channel}"', f"custom double3 {c}:origin = {triple(origin, 5)}",
                  f"custom double3 {c}:axis = {triple(axis, 5)}", f"custom double {c}:perUnit = {number(per_unit, 6)}",
                  f"custom double {c}:rest = {number(at_rest)}", f"custom bool {c}:slides = {int(slides)}"]
    lines += ["uniform bool doubleSided = 1", 'uniform token subdivisionScheme = "none"',
              f"int[] faceVertexCounts = [{', '.join(['3'] * len(tris))}]",
              f"int[] faceVertexIndices = [{', '.join(str(i) for t in tris for i in t)}]",
              f"point3f[] points = [{', '.join(triple(p) for p in points)}]",
              f"normal3f[] normals = [{', '.join(triple(n, 3) for n in normals)}] (", '    interpolation = "vertex"', ")"]
    if uvs:
        lines += [f"texCoord2f[] primvars:st = [{', '.join(triple(u) for u in uvs)}] (", '    interpolation = "vertex"', ")"]
    head = [f'def Mesh "{name}" (', '    prepend apiSchemas = ["MaterialBindingAPI"]', ")", "{"]
    return "\n".join(pad + s for s in head + ["    " + s for s in lines] + ["}"]) + "\n", len(tris)


def materials():
    """The package's own surface finishes."""
    out = ""
    for name, (rgb, metallic, rough, opacity, glow) in MATERIALS.items():
        path = f"/BF109E4/Materials/Mat{name}"
        lit = f"                color3f inputs:emissiveColor = {triple(glow)}\n" if glow else ""
        out += f"""        def Material "Mat{name}"
        {{
            token outputs:surface.connect = <{path}/PreviewSurface.outputs:surface>

            def Shader "PreviewSurface"
            {{
                uniform token info:id = "UsdPreviewSurface"
                color3f inputs:diffuseColor = {triple(rgb)}
{lit}                float inputs:metallic = {metallic}
                float inputs:roughness = {rough}
                float inputs:opacity = {opacity}
                token outputs:surface
            }}
        }}
"""
    return f'    def Scope "Materials"\n    {{\n{out}    }}\n'


def tree(parts):
    """Parts nested by the slashes of their names."""
    root = {}
    for part in parts:
        node = root
        *folders, leaf = part.name.split("/")
        for folder in folders:
            node = node.setdefault(folder, {})
        node[leaf] = part
    return root


def write_tree(node, depth, count):
    """The prims under one node."""
    pad, out = "    " * depth, ""
    for name, child in node.items():
        if isinstance(child, dict):
            out += f'{pad}def Xform "{name}"\n{pad}{{\n{write_tree(child, depth + 1, count)}{pad}}}\n'
        else:
            text, tris = mesh(child, name, pad)
            count[0] += tris
            out += text
    return out


def finished(parts):
    """Cuts the openings and joints, then gives each paint its own mesh, because a mesh carries one material."""
    cutters, extra = openings.cut(parts)
    paint.apply(parts, cutters)
    out = []
    for part in parts + extra:
        found = cutters[part.name].close() if part.name in cutters else skin.faces(part)
        for material in sorted({paint for _, paint in found}, key=lambda m: (m != part.mat, m)):
            piece = copy.copy(part)
            piece.name, piece.mat = part.name + ("" if material == part.mat else material), material
            piece.faces = [f for f in found if f[1] == material]
            out.append(piece)
    return out


def build():
    """Every part of the aircraft."""
    return shape.fuselage() + wing.wings() + tail.tails() + hood.hood() + details.details() + cockpit.build()


def main():
    """Builds and writes the layer."""
    count = [0]
    body = write_tree(tree(finished(build())), 1, count)
    text = f"""#usda 1.0
(
    defaultPrim = "BF109E4"
    doc = "Generated by vehicles/bf109e4/tools/airframe.py; do not edit."
    metersPerUnit = 1
    upAxis = "Z"
)

def Xform "BF109E4"
{{
    custom bool sim:enclosedCabin = 0

{materials()}{body}}}
"""
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    print(f"{count[0]} triangles, {len(text) // 1024} KiB")


if __name__ == "__main__":
    main()
