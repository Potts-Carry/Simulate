#!/usr/bin/env python3
"""Lays a solved photograph flat on a plane of the airframe, with a ruler in metres, so that outlines can be read.

Surfaces: side (x = X0), wing (z = Z0 + SLOPE * |x|) and level (z = Z0). A point off the surface shows displaced.
Run: rectify_photos.py REFS PHOTO SURFACE OUT.png x0 x1 y0 y1 mm_per_px [key=value ...]
"""
import json
import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw

DESIGN = pathlib.Path(__file__).resolve().parent.parent / "design"


def main():
    refs, photo, surface, out = sys.argv[1:5]
    a0, a1, b0, b1, step = map(float, sys.argv[5:10])
    option = {"x": 0.0, "z": 0.0, "slope": 0.0, "grid": 0.1, "gain": 1.0} | {k: float(v) for k, v in (s.split("=") for s in sys.argv[10:])}
    cam = json.loads((DESIGN / "photo_solution.json").read_text(encoding="utf-8"))["photos"][photo]
    image = np.asarray(Image.open(pathlib.Path(refs) / cam["file"]).convert("RGB")).astype(np.float32)
    step /= 1000
    a, b = np.meshgrid(np.arange(a0, a1, step), np.arange(b1, b0, -step))
    if surface == "side":  # across: station aft of the spinner tip, up: height
        p = np.stack([np.full_like(a, option["x"]), -a, b], -1)
    else:  # across: x, up: y
        p = np.stack([a, b, option["z"] + option["slope"] * np.abs(a)], -1)
    c = (p - np.array(cam["eye_m"])) @ np.array(cam["world_to_camera"]).T
    u, v = (c[..., i] / c[..., 2] * cam["focal_px"] + cam["size"][i] / 2 for i in (0, 1))
    scale = image.shape[1] / cam["size"][0]
    iu, iv = np.clip(u * scale, 0, image.shape[1] - 2), np.clip(v * scale, 0, image.shape[0] - 2)
    x0, y0 = iu.astype(int), iv.astype(int)
    fx, fy = (iu - x0)[..., None], (iv - y0)[..., None]
    flat = (image[y0, x0] * (1 - fx) + image[y0, x0 + 1] * fx) * (1 - fy) + (image[y0 + 1, x0] * (1 - fx) + image[y0 + 1, x0 + 1] * fx) * fy
    picture = Image.fromarray(np.clip(flat * option["gain"], 0, 255).astype(np.uint8))
    draw, g = ImageDraw.Draw(picture), option["grid"]
    for k in range(int(np.ceil(a0 / g)), int(a1 / g) + 1):
        x = (k * g - a0) / step
        draw.line([(x, 0), (x, picture.height)], fill=(255, 0, 255) if k % 5 == 0 else (0, 200, 200))
        draw.text((x + 2, 1), f"{k * g:.2f}", fill=(255, 0, 0))
    for k in range(int(np.ceil(b0 / g)), int(b1 / g) + 1):
        y = (b1 - k * g) / step
        draw.line([(0, y), (picture.width, y)], fill=(255, 0, 255) if k % 5 == 0 else (0, 200, 200))
        draw.text((1, y + 1), f"{k * g:.2f}", fill=(255, 0, 0))
    picture.save(out)
    print(picture.size)


if __name__ == "__main__":
    main()
