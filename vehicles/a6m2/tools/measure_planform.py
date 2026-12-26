#!/usr/bin/env python3
"""Measures the wing edges in the overhead photograph sep13 and writes design/wing_planform.json.

Usage: measure_planform.py PHOTO OVERLAY. The printed 12.0 m span sets the scale at the wing tips. The camera
height is not recorded: it is solved from the two printed chords at the wing root, which lie lower than the tips.
"""
import json
import pathlib
import sys

import numpy as np
from numpy.lib.stride_tricks import sliding_window_view
from PIL import Image, ImageDraw

OUT = pathlib.Path(__file__).resolve().parent.parent / "design" / "wing_planform.json"
TIPS, NOSE, MIDDLE = (20.5, 969.5), 4.0, 365.5  # pixels, picked by eye
SCALE = (TIPS[1] - TIPS[0]) / 12.0
START = ((1.72, 0.055), (4.27, -0.165))  # first guess of leading and trailing edge: s at the axis, slope
BLIND = (3.1, 4.8)  # left leading edge here lies against dark buildings
KNEE = 4.7  # the straight panel ends and the rounded tip begins
TIP_ROW = 215.0  # pixel row of both tips
ROOT_CHORDS = ((0.0, 2.61754), (0.5, 2.5))  # jawiki-zero, note on the centre chord: y and chord, metres
RIB_CHORDS = ((0.125, 2.58816), (2.475, 2.03571))  # printed ribs 1 and 12, a check that takes no part


def samples(image):
    """Edge steps per column as (y, side, leading s, trailing s, pixels)."""
    grey = np.asarray(image.convert("L"), float)
    grey = np.median(sliding_window_view(np.pad(grey, ((0, 0), (3, 3)), "edge"), 7, axis=1), axis=2)
    out, centre = [], sum(TIPS) / 2
    for column in range(24, 967, 2):
        y = abs(column - centre) / SCALE
        if y < 0.95 or y > 5.93:
            continue
        step, found = np.convolve(grey[:, column], np.r_[np.ones(4), -np.ones(4)] / 4, "same"), []
        for (base, slope), sign, depth in zip(START, (-1, 1), (0.27, 0.33)):
            bend = depth * max(0.0, (y - KNEE) / (6 - KNEE)) ** 3 * -sign
            row = int((base + slope * y + bend) * SCALE + NOSE)
            window = sign * step[row - 14 : row + 15]
            found.append(int(np.argmax(window)) + row - 14)
        out.append((y, 1 if column > centre else -1, *((p - NOSE) / SCALE for p in found), column, *found))
    return out


def fit(points, distance):
    """Smooth edges: a parabola inboard, then the same curve bent to one shared tip by a superellipse."""
    height = lambda y: -0.45 + 0.1236 * (y - 0.55)
    factor = lambda z: (distance - z) / (distance - height(6.0))
    axis = (MIDDLE - NOSE) / SCALE
    fixed = lambda y, s: (y * factor(height(y)), (s - axis) * factor(height(y)) + axis * factor(0.0))
    edges = []
    for k in (0, 1):
        use = [fixed(r[0], r[2 + k]) for r in points if not (k == 0 and r[1] < 0 and BLIND[0] < r[0] < BLIND[1])]
        edges.append(np.array(use))
    end, curves, spread, tails = fixed(6.0, (TIP_ROW - NOSE) / SCALE)[1], [], [], []
    for e in edges:
        body = e[e[:, 0] < KNEE + 0.1]
        for _ in range(3):  # drop background edges
            curve = np.polyfit(body[:, 0], body[:, 1], 2)
            body = body[np.abs(np.polyval(curve, body[:, 0]) - body[:, 1]) < 0.04]
        spread.append(float(np.std(np.polyval(curve, body[:, 0]) - body[:, 1])))
        outer, best = e[(e[:, 0] > KNEE - 0.3) & (e[:, 0] < 5.98)], None
        for knee in np.arange(4.4, 5.5, 0.05):
            for power in np.arange(1.6, 4.1, 0.1):
                error = float(np.sqrt(np.mean((bent(outer[:, 0], curve, end, knee, power) - outer[:, 1]) ** 2)))
                if best is None or error < best[0]:
                    best = (error, knee, power)
        tails.append(best[0])
        curves.append((curve, end, best[1], best[2]))
    return (lambda k, y: float(bent(np.array(y), *curves[k]))), spread + tails


def bent(y, curve, end, knee, power):
    """An edge that leaves its parabola at `knee` and reaches the tip station at 6 m."""
    x = np.clip((y - knee) / (6 - knee), 0, 1)
    return np.polyval(curve, y) + (end - np.polyval(curve, 6.0)) * (1 - (1 - x**power) ** (1 / power))


def camera_distance(points):
    """Camera distance in metres at which the photographed root chords agree best with the printed ones."""
    def miss(distance):
        edge, _ = fit(points, distance)
        return sum((edge(1, y) - edge(0, y) - chord) ** 2 for y, chord in ROOT_CHORDS)
    return min((float(d) for d in range(15, 301, 5)), key=miss)


def main():
    """Measures, reports the effect of the camera distance, and writes the table."""
    image = Image.open(sys.argv[1]).convert("RGB")
    points, areas = samples(image), {}
    solved = camera_distance(points)
    for distance in sorted({25.0, 60.0, solved, 200.0}):
        edge, spread = fit(points, distance)
        areas[distance] = round(2 * sum((edge(1, y) - edge(0, y)) * 0.01 for y in np.arange(0.005, 6, 0.01)), 2)
        print(f"camera {distance:.0f} m: area {areas[distance]} m2, root edges {edge(0, 0.0):.3f} {edge(1, 0.0):.3f}, scatter lead, trail, lead at tip, trail at tip {[round(v * 1000) for v in spread]} mm")
    edge, spread = fit(points, solved)
    miss = lambda chords: [round((edge(1, y) - edge(0, y) - chord) * 1000) for y, chord in chords]
    print(f"camera solved at {solved:.0f} m; photo less printed chord: root {miss(ROOT_CHORDS)} mm, ribs 1 and 12 {miss(RIB_CHORDS)} mm")
    stations = [round(0.25 * i, 3) for i in range(19)] + [KNEE + (6 - KNEE) * float(np.sin(np.pi / 2 * i / 14)) for i in range(15)]
    draw = ImageDraw.Draw(image)
    for r in points:
        for p in r[5:7]:
            draw.point((r[4], p), (255, 0, 0))
    image.save(sys.argv[2])
    out = {"basis": "fitted", "note": "Leading and trailing edge in metres aft of the spinner tip, both wings averaged. Scale: printed 12.0 m span. Camera distance solved from the printed chords at the wing root; the printed area and ribs took no part.",
           "camera_distance_m": solved, "photo_less_printed_chord_mm": {"root, fitted": miss(ROOT_CHORDS), "ribs 1 and 12, not fitted": miss(RIB_CHORDS)},
           "photo": "sep13", "identity": "12 m Zero in later US markings; construction number not verified. Span to length in pixels is 1.32, so not an 11 m A6M5.",
           "scatter_mm": [round(s * 1000) for s in spread], "area_m2_by_camera_distance_m": areas,
           "rows": [[round(y, 4), round(edge(0, y), 4), round(edge(1, y), 4)] for y in stations]}
    with open(OUT, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
