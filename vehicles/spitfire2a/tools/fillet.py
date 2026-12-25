"""Wing root fairing: a concave loft from the hull to the wing, run aft of the trailing edge as a narrowing ledge.

The joints on the hull are read from m16 and the plan outline aft of the wing from m08 and NACA Fig. 4;
the hollow between them is an ESTIMATE checked against m04 and m07.
"""
from shape import Part, curve, hull_x, lerp, orient, spread, wing_point, LEAD, TRAIL, world

UPPER = curve(((1.80, -0.590), (1.90, -0.510), (2.05, -0.430), (2.3, -0.365), (2.7, -0.315), (3.2, -0.265), (3.8, -0.215), (4.3, -0.195), (4.7, -0.195), (5.0, -0.215), (5.25, -0.275), (5.45, -0.3835)))
OUTER = curve(((1.80, 0.360), (1.83, 0.455), (1.88, 0.530), (1.96, 0.585), (2.08, 0.615), (2.6, 0.640), (3.2, 0.680), (3.8, 0.760), (4.15, 0.860), (4.27, 0.905), (4.32, 0.800), (4.38, 0.700), (4.45, 0.632), (4.56, 0.555), (4.70, 0.495), (4.85, 0.455), (5.1, 0.404), (5.45, 0.350)))
LEDGE = ((4.27, -0.672), (4.45, -0.645), (4.8, -0.555), (5.1, -0.470), (5.45, -0.385))  # lower edge aft of the wing, m16
AFT = 4.27


def wing_at(x, s, surface=1):
    """Height of the upper (1) or lower (-1) wing surface."""
    u = (s - LEAD(x)) / (TRAIL(x) - LEAD(x))
    return wing_point(x, min(1.0, max(0.0, u)), surface)[1]


def build(side):
    """The fairing of one side as a closed loft."""
    part, rows = Part(f"Wing/{'Right' if side > 0 else 'Left'}Fillet", "wing_structure", "Skin"), []
    stations = [1.815, 1.822, 1.83, 1.845, 1.865, 1.89, 1.92, 1.96, 2.0] + spread(2.06, 4.2, 0.08) + spread(4.22, 4.46, 0.02) + spread(4.5, 5.45, 0.06)
    for s in stations:
        z = UPPER(s)
        x, out = hull_x(s, z) - 0.002, max(OUTER(s), hull_x(s, z) + 0.012 * min(1.0, (5.47 - s) / 0.4))
        low = wing_at(out, s) + 0.0015 if s <= AFT else lerp(LEDGE, s)
        low = min(low, z - 0.004)
        if s <= AFT:
            under = low - min(0.02, 0.5 * (low - wing_at(out, s, -1)))
        else:
            under = low - 0.012 * min(1.0, (5.47 - s) / 0.4)
        foot = hull_x(s, under - 0.02)
        slope = (hull_x(s, z - 0.04) - x) / 0.04  # leaves the hull along its own skin
        knee_x = min(max(x + slope * (z - low) * 0.75, 0.30), out - 0.004)
        knee = (knee_x, low + 0.10 * (z - low))
        arc = [tuple((1 - t) ** 2 * a + 2 * t * (1 - t) * b + t * t * c for a, b, c in zip((x, z), knee, (out, low))) for t in (i / 14 for i in range(15))]
        inner = min(x, foot) - 0.05
        if s <= AFT:
            floor = (inner, max(under - 0.01, wing_at(max(inner, 0.0), s, -1) + 0.006))
        else:
            floor = (min(inner, out - 0.03), under - 0.03 * min(1.0, (5.451 - s) / 0.4))
        # the hidden back follows the hull, because the cockpit is just inside it
        back = [(hull_x(s, h) - 0.018, h) for h in (floor[1] + (z - floor[1]) * k / 8 for k in range(1, 8))]
        ring = arc + [(out - 0.004, under), floor] + back + [(x - 0.018, z)]
        rows.append([world(side * a, s, b) for a, b in ring + ring[:1]])
    part.solid(rows, side > 0, lambda i, j: "SkinLower" if j == 15 and stations[i] >= AFT else None)
    return orient(part)
