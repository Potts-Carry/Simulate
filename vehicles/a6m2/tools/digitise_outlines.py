"""Digitise the ONI 232 side and plan silhouettes into length and span fractions.

Run: uv run --no-project --python 3.12 --with numpy --with pillow python -I digitise_outlines.py ONI_FOLDER OVERLAY_FOLDER
"""
import hashlib
import json
import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

DESIGN = pathlib.Path(__file__).resolve().parent.parent / "design"
SIDE = {"file": "zeke1.jpg", "tail": 155.0, "nose": 1040.0, "axis_row": 602.0, "rows": (410, 700)}
PLAN = {"file": "zeke2.jpg", "tail": 20.0, "nose": 735.0, "centre_row": 474.0, "tips": (17.0, 932.0)}


def mask(path, level):
    """Dark silhouette after a median filter that removes the halftone and thin grid lines."""
    image = Image.open(path).convert("L").filter(ImageFilter.MedianFilter(7))
    return np.asarray(image) < level


def run_through(column, seed):
    """First and last index of the unbroken dark run containing the seed, or None."""
    if not column[seed]:
        return None
    gaps = np.flatnonzero(~column)
    before, after = gaps[gaps < seed], gaps[gaps > seed]
    return (int(before[-1]) + 1 if len(before) else 0), (int(after[0]) - 1 if len(after) else len(column) - 1)


def main():
    source, overlays = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
    side, plan = mask(source / SIDE["file"], 225), mask(source / PLAN["file"], 215)
    length = SIDE["nose"] - SIDE["tail"]
    side_rows = []
    for x in range(int(SIDE["tail"]) + 4, int(SIDE["nose"]) - 2, 6):
        fraction = (x - SIDE["tail"]) / length
        # The line from tail cone to spinner tip stays inside the fuselage at every station.
        run = run_through(side[:, x], int(SIDE["axis_row"]))
        if run and SIDE["rows"][0] < run[0] and run[1] < SIDE["rows"][1]:
            top, bottom = ((SIDE["axis_row"] - r) / length for r in (run[0], run[1] + 1))
            side_rows.append([round(1 - fraction, 4), round(top, 4), round(bottom, 4)])
    plan_length, half = PLAN["nose"] - PLAN["tail"], (PLAN["tips"][1] - PLAN["tips"][0]) / 2
    centre = sum(PLAN["tips"]) / 2
    wing = []
    for eta in np.round(np.r_[np.arange(0.12, 0.96, 0.04), 0.97, 0.985], 3):
        for name, sign in (("port", -1), ("starboard", 1)):
            run = run_through(plan[int(round(centre + sign * eta * half))], 535)
            if run:
                le, te = ((PLAN["nose"] - c) / plan_length for c in (run[1] + 1, run[0]))
                wing.append([name, float(eta), round(le, 4), round(te, 4)])
    result = {
        "basis": "derived",
        "method": "threshold silhouettes; stations are fractions, so no overall length is assumed",
        "uncertainty": "about 2 px, or 0.0025 of length. The views appear to show a scale model or retouched image",
        "side": {"sha256": hashlib.sha256((source / SIDE["file"]).read_bytes()).hexdigest(), "frame_px": SIDE,
                 "columns": ["aft_of_spinner_tip/length", "top/length", "bottom/length"], "rows": side_rows},
        "wing_plan": {"sha256": hashlib.sha256((source / PLAN["file"]).read_bytes()).hexdigest(), "frame_px": PLAN,
                      "columns": ["side", "y/half_span", "leading_edge/length", "trailing_edge/length"], "rows": wing},
    }
    with open(DESIGN / "oni232_outlines.json", "w", encoding="utf-8", newline="\n") as handle:
        json.dump(result, handle, indent=1)
        handle.write("\n")
    for spec, name in ((SIDE, "outline_side.png"), (PLAN, "outline_plan.png")):
        image = Image.open(source / spec["file"]).convert("RGB")
        draw = ImageDraw.Draw(image)
        if spec is SIDE:
            dots = [(SIDE["nose"] - a * length, SIDE["axis_row"] - z * length) for a, t, b in side_rows for z in (t, b)]
        else:
            dots = [(PLAN["nose"] - e * plan_length, centre + (-1 if s == "port" else 1) * y * half) for s, y, a, b in wing for e in (a, b)]
        for x, y in dots:
            draw.ellipse([x - 2, y - 2, x + 2, y + 2], fill=(255, 0, 0))
        image.save(overlays / name)
    print(len(side_rows), "side stations;", len(wing), "wing rows")


if __name__ == "__main__":
    main()
