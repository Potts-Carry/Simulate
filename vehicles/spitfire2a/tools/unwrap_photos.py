#!/usr/bin/env python3
"""Lays a solved photograph on the model's own skin, so that paint and markings can be read in airframe metres.

Surfaces: hull (station across, height up), fin (the same, on the tail) and wing, under and tail (span across, station down).
The skin is the design's; a reading is as good as the camera and the shape, about 15 mm.
Run: unwrap_photos.py REFS PHOTO SURFACE left|right OUT.png a0 a1 b0 b1 mm_per_px [grid metres]
"""
import json
import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw

import shape

SOLVED = pathlib.Path(__file__).resolve().parent.parent / "design" / "photo_solution.json"


def skin(surface, side, a, b):
    """Airframe point in the solver's frame (x, minus station, z)."""
    if surface == "hull":
        return side * shape.hull_x(a, b), -a, b
    if surface == "fin":
        lead, trail = shape.FIN_LEAD(b), shape.RUDDER_TRAIL(b)
        u = min(1.0, max(0.0, (a - lead) / (trail - lead)))
        return side * shape.lerp(shape.FIN_HALF, b) / 0.5 * shape.half_thick(u), -a, b
    if surface == "tail":
        return side * a, -b, shape.TAIL_Z + 0.03
    lead, trail = shape.LEAD(a), shape.TRAIL(a)
    return side * a, -b, shape.wing_point(a, min(1.0, max(0.0, (b - lead) / (trail - lead))), -1 if surface == "under" else 1)[1]


def main():
    refs, photo, surface, word, out = sys.argv[1:6]
    a0, a1, b0, b1, step = map(float, sys.argv[6:11])
    grid = float(sys.argv[11]) if len(sys.argv) > 11 else 0.1
    side = 1 if word == "right" else -1
    cam = json.loads(SOLVED.read_text(encoding="utf-8"))["photos"][photo]
    image = np.asarray(Image.open(pathlib.Path(refs) / cam["file"]).convert("RGB")).astype(np.float32)
    coarse = 0.01  # the skin is evaluated every centimetre and filled in between
    na, nb = int(round((a1 - a0) / coarse)) + 1, int(round((b1 - b0) / coarse)) + 1
    points = np.array([[skin(surface, side, a0 + i * coarse, b0 + j * coarse) for i in range(na)] for j in range(nb)])
    c = (points - np.array(cam["eye_m"])) @ np.array(cam["world_to_camera"]).T
    uv = np.stack([c[..., i] / c[..., 2] * cam["focal_px"] + cam["size"][i] / 2 for i in (0, 1)], -1) * image.shape[1] / cam["size"][0]
    wide, high = int((a1 - a0) * 1000 / step), int((b1 - b0) * 1000 / step)
    lift = surface in ("hull", "fin")
    grow = lambda k: np.asarray(Image.fromarray(uv[..., k].astype(np.float32), "F").resize((wide, high), Image.BICUBIC))
    u, v = np.clip(grow(0), 0, image.shape[1] - 2), np.clip(grow(1), 0, image.shape[0] - 2)
    x, y = u.astype(int), v.astype(int)
    fx, fy = (u - x)[..., None], (v - y)[..., None]
    flat = (image[y, x] * (1 - fx) + image[y, x + 1] * fx) * (1 - fy) + (image[y + 1, x] * (1 - fx) + image[y + 1, x + 1] * fx) * fy
    picture = Image.fromarray(np.clip(flat[::-1] if lift else flat, 0, 255).astype(np.uint8))
    draw = ImageDraw.Draw(picture)
    for k in range(int(np.ceil(a0 / grid - 1e-9)), int(a1 / grid + 1e-9) + 1):
        p = (k * grid - a0) * 1000 / step
        draw.line([(p, 0), (p, high)], fill=(255, 0, 255) if k % 5 == 0 else (0, 190, 190))
        draw.text((p + 2, 1), f"{k * grid:.2f}", fill=(255, 255, 0))
    for k in range(int(np.ceil(b0 / grid - 1e-9)), int(b1 / grid + 1e-9) + 1):
        p = (k * grid - b0) * 1000 / step
        p = high - p if lift else p
        draw.line([(0, p), (wide, p)], fill=(255, 0, 255) if k % 5 == 0 else (0, 190, 190))
        draw.text((1, p + 1), f"{k * grid:.2f}", fill=(255, 255, 0))
    picture.save(out)
    print(picture.size)


if __name__ == "__main__":
    main()
