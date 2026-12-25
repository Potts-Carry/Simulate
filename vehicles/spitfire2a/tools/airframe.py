#!/usr/bin/env python3
"""Writes usd/spitfire2a_airframe.usda from the parametric shape.

The model is original: every vertex comes from shape.py and details.py. No mesh or texture from
another product or photograph is copied.
"""
import math
import os
import sys

import gear
import shape

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "usd", "spitfire2a_airframe.usda")
CREASE = math.cos(math.radians(32))
# Dark Green, Dark Earth and Sky: named British standards with approximate linear RGB, not measurements
GREEN, EARTH, SKY = (0.058, 0.070, 0.042), (0.135, 0.088, 0.045), (0.300, 0.340, 0.235)
# diffuse linear RGB, metallic, roughness, opacity, emissive
MATERIALS = {
    "Skin": (GREEN, 0.0, 0.8, 1, 0), "SkinBrown": (EARTH, 0.0, 0.8, 1, 0), "SkinLower": (SKY, 0.0, 0.75, 1, 0), "SkinPort": (SKY, 0.0, 0.75, 1, 0),
    "Interior": ((0.05, 0.055, 0.05), 0.0, 0.8, 1, 0),
    "Spinner": ((0.012, 0.012, 0.013), 0.0, 0.35, 1, 0),
    "Blade": ((0.014, 0.014, 0.015), 0.0, 0.45, 1, 0), "Dark": ((0.012, 0.012, 0.013), 0.0, 0.7, 1, 0),
    "Disc": ((0.55, 0.56, 0.56), 0.3, 0.45, 1, 0),  # bright wheel discs, w02
    "Metal": ((0.42, 0.43, 0.44), 0.8, 0.4, 1, 0), "Rubber": ((0.018, 0.018, 0.019), 0, 0.85, 1, 0),
    "Line": ((0.045, 0.05, 0.055), 0.0, 0.8, 1, 0), "Canvas": ((0.055, 0.055, 0.05), 0.0, 0.95, 1, 0),
    "Cockpit": ((0.13, 0.17, 0.06), 0.0, 0.6, 1, 0), "Panel": ((0.030, 0.028, 0.026), 0.0, 0.7, 1, 0), "Bare": ((0.30, 0.30, 0.29), 0.0, 0.75, 1, 0), "PanelBlack": ((0.016, 0.016, 0.017), 0.0, 0.6, 1, 0),
    "Lume": ((0.62, 0.58, 0.40), 0.0, 0.7, 1, 0), "GaugeFrame": ((0.45, 0.42, 0.30), 0.1, 0.5, 1, 0), "WindowRed": ((0.09, 0.008, 0.006), 0.0, 0.25, 1, 0), "WindowGreen": ((0.008, 0.06, 0.02), 0.0, 0.25, 1, 0),
    "Brass": ((0.40, 0.27, 0.10), 0.7, 0.4, 1, 0), "SeatBrown": ((0.115, 0.030, 0.012), 0.0, 0.45, 1, 0), "Webbing": ((0.36, 0.31, 0.22), 0.0, 0.9, 1, 0),
    "Red": ((0.45, 0.02, 0.02), 0.0, 0.4, 1, 0), "Leather": ((0.30, 0.11, 0.04), 0.0, 0.7, 1, 0), "Card": ((0.55, 0.38, 0.05), 0.0, 0.7, 1, 0),
    "Well": (SKY, 0.0, 0.7, 1, 0),  # lining taken as the underside paint, ASSUMED
    "Engine": ((0.10, 0.10, 0.105), 0.5, 0.55, 1, 0), "Frame": (GREEN, 0.0, 0.8, 1, 0), "Exhaust": ((0.16, 0.11, 0.08), 0.6, 0.55, 1, 0), "NavRed": ((0.5, 0.01, 0.01), 0.0, 0.2, 1, 0), "NavGreen": ((0.01, 0.3, 0.08), 0.0, 0.2, 1, 0), "Glass": ((0.75, 0.80, 0.80), 0, 0.05, 0.16, 0),
}


def cross(a, b):
    """Vector product."""
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    """The vector at length one, or None for a vanishing one."""
    n = math.sqrt(sum(c * c for c in a))
    return tuple(c / n for c in a) if n > 1e-12 else None


def smooth(part):
    """Vertices split where faces meet at a crease: positions, normals, triangles."""
    keep, faces, around = [], [], {}
    drawn = set(part.t)
    for t in getattr(part, "whole", part.t):  # paint zones share the normals of the uncut skin
        a, b, c = (part.v[i] for i in t)
        area = cross([b[k] - a[k] for k in range(3)], [c[k] - a[k] for k in range(3)])
        n = unit(area)
        if n is None or math.sqrt(sum(k * k for k in area)) < 1e-9:
            continue
        for p in (a, b, c):
            around.setdefault(tuple(round(k, 5) for k in p), []).append(len(faces))
        keep.append(t)
        faces.append((area, n))
    where, points, normals, tris = {}, [], [], []
    for t, (_, n) in zip(keep, faces):
        if t not in drawn:
            continue
        tri = []
        for i in t:
            p = part.v[i]
            total = [0.0] * 3
            for f in around[tuple(round(k, 5) for k in p)]:
                area, other = faces[f]
                if sum(x * y for x, y in zip(n, other)) > CREASE:
                    total = [x + y for x, y in zip(total, area)]
            m = unit(total) or n
            uv = part.uv[i] if getattr(part, "uv", None) else None
            key = (tuple(round(k, 4) for k in p), tuple(round(k, 2) for k in m), uv)
            if key not in where:
                where[key] = len(points)
                points.append(p)
                normals.append(m)
            tri.append(where[key])
        if len(set(tri)) == 3:
            tris.append(tri)
    uvs = [k[2] for k in where] if getattr(part, "uv", None) else None
    return points, normals, tris, uvs


def hinge_frame(part):
    """Rows of the part's rest matrix: local X lies on the hinge line, pointing right or up."""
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
    points, normals, tris, uvs = smooth(part)
    lines = []
    if hasattr(part, "hinge"):
        x, y, z, o = hinge_frame(part)
        into = lambda v: tuple(sum(a * b for a, b in zip(v, axis)) for axis in (x, y, z))
        points = [into([a - b for a, b in zip(p, o)]) for p in points]
        normals = [into(n) for n in normals]
        rows = ", ".join("(" + ", ".join(f"{c:.7f}" for c in r) + f", {w})" for r, w in ((x, 0), (y, 0), (z, 0), (o, 1)))
        lines += [f"matrix4d xformOp:transform = ( {rows} )", 'uniform token[] xformOpOrder = ["xformOp:transform"]']
        if part.role == "rudder":
            axis = unit([q - p for p, q in zip(*part.hinge)])
            lines.append(f"custom double3 sim:hingeAxis = {triple(axis, 6)}")
    joints = part.joints
    if hasattr(part, "at"):
        shift = lambda p: tuple(a - b for a, b in zip(p, part.at))
        points, joints = [shift(p) for p in points], [(c, shift(o), *rest) for c, o, *rest in joints]
        lines += [f"double3 xformOp:translate = {triple(part.at, 5)}", 'uniform token[] xformOpOrder = ["xformOp:translate"]']
    material = part.mat
    lines += [f'custom token sim:partRole = "{part.role}"', f"rel material:binding = </Spitfire2a/Materials/Mat{material}>"]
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
        path = f"/Spitfire2a/Materials/Mat{name}"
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


def split_paint(parts):
    """Gives each paint zone its own mesh, because a mesh carries one material."""
    out = []
    for part in parts:
        for material in [part.mat] + sorted(set(part.zone.values())):
            piece = shape.Part(part.name + ("" if material == part.mat else material), part.role, material)
            piece.v, piece.joints, piece.whole = part.v, part.joints, part.t
            piece.t = [t for i, t in enumerate(part.t) if part.zone.get(i, part.mat) == material]
            if hasattr(part, "hinge"):
                piece.hinge = part.hinge
            if hasattr(part, "at"):
                piece.at = part.at
            if hasattr(part, "uv"):
                piece.uv = part.uv
            out.append(piece)
    return out


def main():
    """Builds and writes the layer."""
    out = sys.argv[1] if len(sys.argv) > 1 else OUT  # another path gets the P7350 spinner, for photo comparison only
    count = [0]
    parts = shape.build("spinner_wartime" if out == OUT or "wartime" in sys.argv else "spinner_p7350")
    if "stowed" in sys.argv:
        parts = [gear.stow(p) for p in parts]
    body = write_tree(tree(p for p in split_paint(parts) if p.t), 1, count)
    text = f"""#usda 1.0
(
    defaultPrim = "Spitfire2a"
    doc = "Generated by vehicles/spitfire2a/tools/airframe.py; do not edit."
    metersPerUnit = 1
    upAxis = "Z"
)

def Xform "Spitfire2a"
{{
    custom bool sim:enclosedCabin = 0

{materials()}{body}}}
"""
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    print(f"{count[0]} triangles, {len(text) // 1024} KiB")


if __name__ == "__main__":
    main()
