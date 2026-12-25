"""Check that the cockpit is enclosed. Exit 1 if a ray leaves it, meets outside skin or sees the back of a face.

The hull closes round the tub, but that does not show what the pilot sees
through the gaps between parts. This looks from the seat and from the pilot's eye instead.
"""
import math
import sys

import numpy as np

import airframe
import cockpit
import shape

SEAT = (0.0, 3.3, 0.15)
OUTSIDE = ("Skin", "SkinTwo", "SkinLower", "Tone1", "Tone2", "Tone3", "Cowl", "Line")
VIEWS = (("seat, level and below", SEAT, 0), ("eye, 60 degrees down and below", cockpit.EYE, -60))


def rays(highest, step=3):
    """Unit directions every `step` degrees from straight down up to `highest` degrees of elevation."""
    out = []
    for elevation in range(-89, highest + 1, step):
        c = math.cos(math.radians(elevation))
        for k in range(max(1, round(360 * c / step))):
            turn = 2 * math.pi * k / max(1, round(360 * c / step)) + 0.003
            out.append((c * math.sin(turn), c * math.cos(turn), math.sin(math.radians(elevation))))
    return np.array(out)


def mesh():
    """Every opaque triangle with its part and paint."""
    corners, labels = [], []
    for part in airframe.build():
        if part.mat == "Glass":
            continue
        for i, t in enumerate(part.t):
            corners.append([part.v[k] for k in t])
            labels.append((part.name, part.zone.get(i, part.mat)))
    return np.array(corners, float), labels


def main():
    corners, labels = mesh()
    a, u, v = corners[:, 0], corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]
    normal, failed = np.cross(u, v), False
    for title, (x, s, z), highest in VIEWS:
        start = np.array([x, shape.ORIGIN_S - s, z])
        to = start - a
        q, faults, total = np.cross(to, u), {}, 0
        for d in rays(highest):
            total += 1
            det = -(normal @ d)  # above zero when the ray meets the face from its front
            with np.errstate(divide="ignore", invalid="ignore"):
                p = np.cross(d, v)
                b, c, far = (to * p).sum(1) / det, (q @ d) / det, (q * v).sum(1) / det
                far = np.where((abs(det) > 1e-14) & (b >= -1e-7) & (c >= -1e-7) & (b + c <= 1 + 1e-7) & (far > 1e-4), far, np.inf)
            n = int(far.argmin())
            fault = "leaves the aircraft" if far[n] == np.inf else f"back of {labels[n][0]}" if det[n] < 0 else f"outside skin of {labels[n][0]}" if labels[n][1] in OUTSIDE else None
            if fault:
                faults[fault] = faults.get(fault, 0) + 1
        failed |= bool(faults)
        print(f"{'FAIL' if faults else 'ok  '} {title}: {total} rays {faults or ''}")
    sys.exit(failed)


if __name__ == "__main__":
    main()
