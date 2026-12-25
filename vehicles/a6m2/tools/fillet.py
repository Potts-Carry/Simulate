"""Wing root fillet of the A6M2: a narrow concave fairing that runs aft of the wing as a low ridge on the hull.

Upper joint and ridge are pixels of langley and gpn on the hull surface; the two views agree within 20 mm.
The hollow between them and the inboard width are ESTIMATES.
The trailing corner is triangulated from langley, gpn, sep2 and sep4 with 2 px left over: x 0.693, s 4.212. It lies 75 mm
above the drawn wing edge there, like the whole inboard wing edge, so the fillet ends on the wing and keeps x and s only.
"""
from shape import LENGTH, ORIGIN_S, Part, hull_ring, lerp, section

UPPER = ((1.690, 133.0), (1.73, 124.0), (1.80, 115.0), (1.86, 109.0), (1.93, 106.0), (2.49, 102.0), (2.82, 99.6), (3.17, 99.3), (3.62, 101.0), (4.20, 102.0), (4.52, 108.0), (4.83, 114.0), (5.15, 117.0), (5.40, 118.5))
OUTER = ((1.690, 0.565), (1.80, 0.595), (1.95, 0.625), (3.00, 0.680), (3.90, 0.720), (4.10, 0.705), (4.212, 0.693), (4.27, 0.622), (4.33, 0.545), (4.39, 0.474), (4.45, 0.412), (4.50, 0.374), (4.56, 0.356), (4.83, 0.353), (5.15, 0.349), (5.40, 0.338))
RIDGE = ((4.00, -0.455), (4.12, -0.444), (4.25, -0.442), (4.36, -0.434), (4.52, -0.408), (4.83, -0.339), (5.15, -0.279), (5.40, -0.241))


def on_hull(s, degrees):
    """A point of the hull skin at an angle from the top."""
    ring, at = hull_ring(s / LENGTH, well=False), degrees / 7.5
    i, t = int(at), at - int(at)
    return tuple(a + (b - a) * t for a, b in zip(ring[i], ring[i + 1]))


def wing_top(x, s):
    """Height of the upper wing surface."""
    ring, y = section(x, 1, count=40)[:41], ORIGIN_S - s
    for a, b in zip(ring, ring[1:]):  # trailing to leading edge
        if a[1] <= y <= b[1]:
            return a[2] + (b[2] - a[2]) * (y - a[1]) / max(b[1] - a[1], 1e-9)
    return ring[-1][2] if y > ring[-1][1] else ring[0][2]


def build(side):
    """The fillet of one side as a closed loft."""
    part, rows = Part(f"Wing/{'Right' if side > 0 else 'Left'}Fillet", "wing_structure", "Skin"), []
    stations = [1.690, 1.70, 1.715, 1.735, 1.765, 1.80, 1.83, 1.86, 1.89, 1.93] + [2.0 + 0.1 * i for i in range(20)] + [3.95 + 0.05 * i for i in range(5)] + [4.19 + 0.011 * i for i in range(37)] + [4.6 + 0.08 * i for i in range(11)]
    for s in stations:
        x, y, z = on_hull(s, lerp(UPPER, s))
        out = lerp(OUTER, s)
        blend = min(1.0, max(0.0, (s - 4.20) / 0.25))  # from the wing's trailing edge to the free ridge
        blend *= blend * (3 - 2 * blend)
        low = wing_top(out, s) * (1 - blend) + lerp(RIDGE, s) * blend
        low = min(low + 0.001, z - 0.004)
        below = on_hull(s, lerp(UPPER, s) + 6)
        slope = (below[0] - x) / min(below[2] - z, -1e-6)
        knee = (min(max(x + slope * (low - z) * 0.8, 0.30), out - 0.004), low + 0.12 * (z - low))
        curve = [tuple((1 - t) ** 2 * a + 2 * t * (1 - t) * b + t * t * c for a, b, c in zip((x, z), knee, (out, low))) for t in (i / 12 for i in range(13))]
        depth = 0.03 if s < 3.9 else 0.006
        inner = min(0.36 if s < 3.85 else 0.20, out - 0.1)  # clear of the cockpit
        floor = low - depth
        if 1.75 < s < 2.50:  # stay above the roof of the wheel well, 25 mm under the wing skin
            depth = 0.012
            floor = wing_top(max(inner, 0.30), s) - depth
        ring = curve + [(out - 0.004, low - depth), (inner, floor), (inner, z)]
        rows.append([(side * a, y, b) for a, b in ring + ring[:1]])
    part.solid(rows, side < 0, lambda i, j: "SkinLower" if 12 <= j <= 14 and stations[i] < 4.3 else None)
    return part
