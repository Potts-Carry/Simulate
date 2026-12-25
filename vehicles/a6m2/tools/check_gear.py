#!/usr/bin/env python3
"""Checks that the stowed main gear fits its well, that its covers close on the skin and that the tail wheel boot folds into the hull."""
import sys

import details
import shape


def main():
    """Prints clearances in millimetres; exits 1 if the wheel leaves the wing."""
    axis, angle, centre = details.stowage()
    pivot = details.world(*details.PIVOT)
    parts = {p.name.split("/")[1]: p for p in details.main_gear(1)}
    print(f"swing {angle * 57.2958:.1f} deg, stowed wheel centre x {centre[0]:.3f} s {centre[1]:.3f} z {centre[2]:.3f}; well x {shape.WHEEL[0]}")
    failed = abs(centre[0] - shape.WHEEL[0]) > 0.005
    for name in ("RightTyre", "RightHub", "RightLeg"):
        below, above, around = 9.0, 9.0, 9.0
        for point in parts[name].v:
            x, y, z = details.turn(point, pivot, axis, angle)
            s = shape.ORIGIN_S - y
            below = min(below, z - details.under(x, s))
            ring = shape.section(x, 1, count=60)[60::-1]
            for a, b in zip(ring, ring[1:]):
                if b[1] <= y <= a[1]:
                    above = min(above, a[2] + (b[2] - a[2]) * (a[1] - y) / max(a[1] - b[1], 1e-9) - 0.025 - z)
            around = min(around, shape.well_half(x) - abs(s - shape.WHEEL[1]) if x < shape.TROUGH[1] else shape.TROUGH[1] - x)
        ok = min(below, above, around) > 0
        failed |= not ok
        print(f"{'ok  ' if ok else 'FAIL'} {name:10} clearance to skin {below * 1000:.0f}, to roof {above * 1000:.0f}, to well wall {around * 1000:.0f} mm")
    boot = next(p for p in details.tail_gear() if p.name == "Gear/TailBoot")
    _, pivot, axis, angle, _, _ = boot.joints[0]
    stowed = [details.turn(point, pivot, axis, -angle) for point in boot.v]
    inside = min(z - shape.lerp(shape.BOTTOM, (shape.ORIGIN_S - y) / shape.LENGTH) for _, y, z in stowed)
    failed |= inside < 0
    print(f"{'ok  ' if inside >= 0 else 'FAIL'} TailBoot   clearance to the keel line {inside * 1000:.0f} mm")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
