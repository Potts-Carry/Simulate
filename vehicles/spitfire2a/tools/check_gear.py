"""Checks that the stowed gear fits its well, that the cover closes flush, and that the well meets the skin.

Run: uv run --no-project --python 3.12 python check_gear.py
"""
import collections
import math
import sys

import gear
import shape
import wells


def main():
    """Prints clearances in millimetres; exits 1 on a clash or a gap."""
    pivot, axis, angle = gear.swing()
    parts = {p.name.split("/")[1]: p for p in gear.main_gear(1)}
    rim, failed = wells.outline(), False
    print(f"swing {math.degrees(angle):.1f} deg about ({axis[0]:.3f}, {axis[1]:.3f}, {axis[2]:.3f})")

    def wall(x, s):
        """Distance to the outline, negative outside it."""
        near, inside = 9.0, False
        for (a, b), (c, d) in zip(rim, rim[1:]):
            t = min(1.0, max(0.0, ((x - a) * (c - a) + (s - b) * (d - b)) / ((c - a) ** 2 + (d - b) ** 2)))
            near = min(near, math.hypot(x - a - t * (c - a), s - b - t * (d - b)))
            if (b > s) != (d > s) and x < a + (c - a) * (s - b) / (d - b):
                inside = not inside
        return near if inside else -near

    for name in ("RightTyre", "RightWheel", "RightOleo", "RightLeg", "RightCover"):
        points = [gear.turn(p, pivot, axis, angle) for p in parts[name].v]
        points = [(x, shape.ORIGIN_S - y, z) for x, y, z in points if x > 0.88]  # nearer the pivot the leg stays under the root
        under = min(z - wells.skin(x, s) for x, s, z in points)
        over = min(wells.skin(x, s, 1) - 0.012 - z for x, s, z in points)
        around = min(wall(x, s) for x, s, _ in points)
        want = -0.002 if name == "RightCover" else (gear.SHEET if name != "RightWheel" else 0.0)
        bad = under < want or over < 0 or around < 0
        failed |= bad
        print(f"{'FAIL' if bad else 'ok  '} {name:11s} over the skin line {under * 1000:5.0f}, under the roof {over * 1000:4.0f}, from the wall {around * 1000:4.0f} mm")
    panel = next(p for p in shape.build() if p.name == "Wing/RightPanel")
    ids = [tuple(round(c, 5) for c in p) for p in panel.v]
    count = collections.Counter(e for t in panel.t if len({ids[k] for k in t}) == 3 for e in ((ids[t[0]], ids[t[1]]), (ids[t[1]], ids[t[2]]), (ids[t[2]], ids[t[0]])))
    edges = [e for e in count if count[e] != count[e[::-1]]]
    stray = [p for e in edges for p in e if abs(wall(p[0], shape.ORIGIN_S - p[1])) > 0.002]
    failed |= bool(stray) or not edges
    print(f"{'FAIL' if stray or not edges else 'ok  '} the skin is open on {len(edges)} edges, {len(stray)} of their ends off the well outline")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
