"""Padded cushions of both Skyhawk cabins, bulging between their sunken seams."""

import numpy as np
from surfaces import X, Y, Z, triangles, weighted_normals

# Depth of a seam and how far the leather takes to rise out of it, in metres. The section
# follows the glancing highlights beside the seams of 172S8060's rear seats.
SEAM_DEPTH = 0.016
SEAM_REACH = 0.0065
# Half the dark gap where two panels meet, in metres.
SEAM_GAP = 0.0011
# Fullness of a panel's middle over its seams.
PANEL_CROWN = 0.013
PANEL_REACH = 0.040
# Width and drop of the roll from the padded face into the side of the cushion.
ROLL_WIDTH = 0.048
ROLL_DROP = 0.040


def stations(half, radius, marks):
    """Grid lines across a cushion, crowded at its rims, round its corners and by its seams."""
    fixed = {-half, half}
    for mark in marks:
        fixed |= {mark - SEAM_GAP, mark, mark + SEAM_GAP}
    wanted = set()
    for angle in np.radians((0.0, 9.0, 18.0, 27.0, 36.0)):
        wanted.add(half - radius + radius * np.tan(angle))
    for step in (0.0015, 0.006, 0.010, 0.014, 0.019, 0.026, 0.034, 0.044):
        wanted.add(half - step)
    wanted |= {-v for v in wanted}
    for mark in marks:
        for step in (0.003, 0.0055, 0.010, 0.018, 0.030):
            wanted |= {mark - step, mark + step}
    lines = sorted(v for v in fixed if abs(v) <= half)
    for v in sorted(wanted):
        if abs(v) < half and min(abs(v - line) for line in lines) >= 0.0015:
            lines.append(v)
    lines.sort()
    kept = [lines[0]]
    for v in lines[1:]:
        gap = v - kept[-1]
        fill = int(np.ceil(gap / 0.034))
        kept += [kept[-1] + gap * i / fill for i in range(1, fill)]
        kept.append(v)
    return np.array(kept)


def round_corners(points, half, radius):
    """Bend the corners of a rectangular grid into arcs without folding it."""
    inner = half - radius
    over = np.maximum(np.abs(points) - inner, 0.0)
    length = np.linalg.norm(over, axis=-1, keepdims=True)
    scale = np.divide(over.max(axis=-1, keepdims=True), length, out=np.ones_like(length), where=length > 1e-12)
    return np.sign(points) * (np.minimum(np.abs(points), inner) + over * scale)


def rim_distance(points, half, radius):
    q = np.abs(points) - (half - radius)
    outside = np.linalg.norm(np.maximum(q, 0.0), axis=-1)
    return radius - outside - np.minimum(q.max(axis=-1), 0.0)


def seam_distance(points, seams):
    """Distance to the nearest seam, each a pair of end points."""
    nearest = np.full(points.shape[:-1], np.inf)
    for start, end in seams:
        a, along = np.array(start), np.subtract(end, start)
        t = np.clip(((points - a) @ along) / (along @ along), 0.0, 1.0)
        nearest = np.minimum(nearest, np.linalg.norm(points - a - t[..., None] * along, axis=-1))
    return nearest


def shoulder_belt(side, centre, seat_y, back, height, ahead, upright):
    """Stowed belt from its anchor beside the backrest, over the outer bolster to the hip."""

    def on_back(x, up, proud):
        point = np.array(back) + up * np.array(upright) + proud * np.array(ahead)
        return (side * (centre + x), point[1], point[2])

    return [
        on_back(0.206, height / 2 + 0.032, 0.040),
        on_back(0.194, height / 2 - 0.030, 0.074),
        on_back(0.180, height / 2 - 0.110, 0.087),
        on_back(0.170, 0.008, 0.088),
        on_back(0.182, -0.152, 0.082),
        (side * (centre + 0.198), seat_y - 0.101, -0.362),
    ]


def padded(mesh, center, width, depth, height, axes=(X, Y, Z), seams=(), bolster=None, cloth=None, gap=None):
    """One cushion, its padded face toward the last axis.

    `seams` are in metres from the middle of the face. The leather outside `bolster` metres
    of the centreline stands a little proud, as beside a seated hip or shoulder. `cloth` is
    another mesh and the low and high corners of the panels that belong to it. `gap` is the mesh
    that takes the bottom of the seams.
    """
    x, y, z = axes
    half = np.array([width, depth]) / 2
    radius = min(width, depth) * 0.19
    other, panels = cloth if cloth is not None else (None, ())
    marks = [
        {p[k] for s in seams for p in s if s[0][k] == s[1][k]} | {p[k] for c in panels for p in c}
        for k in range(2)
    ]
    us, vs = (stations(half[k], radius, sorted(marks[k])) for k in range(2))
    grid = np.stack(np.meshgrid(us, vs, indexing="ij"), axis=-1)
    face = round_corners(grid, half, radius)
    rim = np.maximum(rim_distance(face, half, radius), 0.0)
    roll = np.clip(1.0 - rim / ROLL_WIDTH, 0.0, 1.0)
    rise = height / 2 - ROLL_DROP * (1.0 - np.sqrt(1.0 - roll**2))
    inside = np.clip(rim / 0.022, 0.0, 1.0)
    inside = inside * inside * (3.0 - 2.0 * inside)
    away = seam_distance(face, seams) if seams else np.minimum(rim, 1.0)
    pad = PANEL_CROWN * (1.0 - np.exp(-away / PANEL_REACH))
    if seams:
        pad -= SEAM_DEPTH * np.exp(-away / SEAM_REACH)
    if bolster is not None:
        t = np.clip((np.abs(face[..., 0]) - bolster) / (half[0] - bolster), 0.0, 1.0)
        pad += 0.011 * np.sin(np.pi * t**0.8)
    rise = rise + inside * pad
    count_u, count_v = len(us), len(vs)
    ids = np.arange(count_u * count_v).reshape(count_u, count_v)
    faces = [triangles(ids[:-1, :-1], ids[1:, :-1], ids[1:, 1:], ids[:-1, 1:])]
    # Walk the rim counter-clockwise and hang the sides of the cushion from it.
    edge = np.concatenate((ids[:-1, 0], ids[-1, :-1], ids[:0:-1, -1], ids[0, :0:-1]))
    outline = face.reshape(-1, 2)[edge]
    tangent = np.roll(outline, -1, axis=0) - np.roll(outline, 1, axis=0)
    outward = np.stack((tangent[:, 1], -tangent[:, 0]), 1)
    outward /= np.linalg.norm(outward, axis=1, keepdims=True)
    low = -height / 2
    top = height / 2 - ROLL_DROP
    flat = [face.reshape(-1, 2)]
    levels = [rise.reshape(-1)]
    ring, total = edge, ids.size
    for out, level in (
        (0.0025, top - 0.3 * (top - low)),
        (0.0015, low + 0.30 * (top - low)),
        (-0.003, low + 0.012),
        (-0.016, low),
    ):
        flat.append(outline + out * outward)
        levels.append(np.full(len(edge), level))
        lower = np.arange(total, total + len(edge))
        total += len(edge)
        faces.append(triangles(lower, np.roll(lower, -1), np.roll(ring, -1), ring))
        ring = lower
    flat, levels = np.vstack(flat), np.concatenate(levels)
    points = center + np.outer(flat[:, 0], x) + np.outer(flat[:, 1], y) + np.outer(levels, z)
    faces = np.vstack(faces)
    normals = weighted_normals(points, faces)
    if seams:
        middle = flat[faces].mean(axis=1)
        # The sides hang outside the face's outline, so only the face can lie in a panel.
        woven = np.zeros(len(faces), dtype=bool)
        for low_corner, high_corner in panels:
            woven |= ((middle > low_corner) & (middle < high_corner)).all(axis=1)
        on_face = (faces < ids.size).all(axis=1)
        meeting = on_face & (seam_distance(flat[faces], seams) < SEAM_GAP * 1.01).all(axis=1)
        woven &= ~meeting
        for target, chosen in (
            (gap, faces[meeting]),
            (other, faces[woven]),
            (mesh, faces[~(woven | meeting)]),
        ):
            if len(chosen) == 0:
                continue
            used, renumbered = np.unique(chosen, return_inverse=True)
            target.add(points[used], renumbered.reshape(-1, 3), normals[used])
    else:
        mesh.add(points, faces, normals)
    mesh.cap(points[ring][::-1])
