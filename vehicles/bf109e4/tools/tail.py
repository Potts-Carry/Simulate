"""Fin, rudder, tailplane, elevator and struts of the Bf 109 E-4; frame and source names as in shape.py."""
import math

from shape import ORIGIN_S, Part, lerp
from wing import half_thick

HINGE_S = 8.10  # PHOTO RHORN, RBOTF
FIN_LEAD = [(0.655, 7.05), (0.70, 7.155), (0.78, 7.24), (0.95, 7.355), (1.25, 7.55), (1.50, 7.70), (1.545, 7.728)]  # PHOTO stbd_side
NOTCH = [(1.258, HINGE_S), (1.540, 7.765)]  # PHOTO RHORN, FPOST: the slanted joint of the rudder's horn
RUDDER_TOP = [(7.775, 1.533), (7.84, 1.546), (7.95, 1.555), (8.08, 1.553), (8.22, 1.533), (8.36, 1.484), (8.485, 1.390), (8.59, 1.250), (8.67, 1.085),
              (8.73, 0.915), (8.757, 0.785), (8.760, 0.690), (8.752, 0.590), (8.715, 0.495), (8.63, 0.425), (8.45, 0.375), (8.25, 0.312), (8.105, 0.262)]  # PHOTO stbd_side, manston


def through(points, count):
    """Smooth curve through measured points that never swings past them, so the rearmost and highest stay where they were measured."""
    def slope(before, after):
        return 0.0 if before * after <= 0 else math.copysign(min(abs(before + after) / 2, 3 * abs(before), 3 * abs(after)), before)
    steps = [tuple(b - a for a, b in zip(p, q)) for p, q in zip(points, points[1:])]
    lean = [steps[0]] + [tuple(slope(a, b) for a, b in zip(p, q)) for p, q in zip(steps, steps[1:])] + [steps[-1]]
    out = []
    for p, q, m, n in zip(points, points[1:], lean, lean[1:]):
        for t in (k / count for k in range(count)):
            out.append(tuple(a + (b - a) * t * t * (3 - 2 * t) + t * (1 - t) * (u * (1 - t) - v * t) for a, b, u, v in zip(p, q, m, n)))
    return out + [points[-1]]


RUDDER_LINE = through(RUDDER_TOP, 6)
TAIL_SHIFT = -0.09  # the whole tailplane against PLAN: PHOTO stbd_side, manston and flight; RAE Fig 11 also has its hinge ahead of the rudder's
TAIL_Z = 0.845  # PHOTO HTIP; FIG5
# Tailplane outline: span station, leading edge, elevator hinge, trailing edge. PLAN, tips RAE Fig 11
TAILPLANE = [(0.05, 7.462, 8.110, 8.45), (0.15, 7.478, 8.110, 8.45), (0.60, 7.555, 8.110, 8.437), (1.15, 7.648, 8.110, 8.420),
             (1.25, 7.675, 8.110, 8.410), (1.36, 7.725, 8.050, 8.372), (1.44, 7.785, 7.990, 8.310), (1.49, 7.850, 7.965, 8.225), (1.52, 7.930, 7.960, 8.110)]
CUTOUT = [(0.05, 8.20), (0.10, 8.24), (0.25, 8.45), (0.30, 8.447)]  # elevator root cut for the rudder
PIVOT_S = 7.777  # the tailplane trims about its spar, where the struts hold it: parts list p. 74, five eighths of the fixed chord
STRUT = ((0.150, 7.50, 0.235), (0.70, 7.66, 0.815))  # lower and upper end: PHOTO STRL, front_gear; FIG5


def blade(place, front, back, thick, low, high, count=12):
    """Closed symmetric section between two stations; `place` maps (s, offset) to a point."""
    c = back - front
    half = lambda s: c * thick * half_thick(min(1.0, max(0.0, (s - front) / c)))
    steps = [low + (high - low) * (1 - math.cos(math.pi * i / count)) / 2 for i in range(count + 1)]
    ring = [place(s, half(s)) for s in reversed(steps)] + [place(s, -half(s)) for s in (steps[1:] if abs(low - front) < 1e-9 else steps)]
    return ring + [ring[0]]


def rounded_nose(place, front, back, thick, low, high, lead, count=12):
    """Section of a movable surface whose nose is a half round of depth `lead` ahead of `low`."""
    c = back - front
    half = lambda s: max(c * thick * half_thick(min(1.0, max(0.0, (s - front) / c))), 0.0015)
    steps = [low + (high - low) * i / count for i in range(count + 1)]
    ring = [place(s, half(s)) for s in reversed(steps)]
    ring += [place(low - lead * math.sin(math.pi * k / 8), 0.94 * half(low) * math.cos(math.pi * k / 8)) for k in range(1, 8)]
    ring += [place(s, -half(s)) for s in steps]
    return ring + [ring[0]]


def back_at(z):
    """Rudder trailing edge at a height."""
    rows = sorted((h, s) for s, h in RUDDER_LINE if s >= 8.08)
    return lerp(rows, z)


def fin():
    """Fixed fin above the hull."""
    part, rows = Part("Tail/Fin", "cabin_exterior", "Skin"), []
    for i in range(33):
        z = 0.60 + (1.538 - 0.60) * i / 32
        front, end = lerp(FIN_LEAD, z), min(HINGE_S - 0.004, lerp(NOTCH, z) - 0.004)
        rows.append(blade(lambda s, d: (d, ORIGIN_S - s, z), front, max(back_at(z), end + 0.05), 0.085, front, end))
    part.solid(rows)
    stub = Part("Tail/AerialStub", "cabin_exterior", "Skin")
    stub.tube([(0, ORIGIN_S - 7.735, 1.54), (0, ORIGIN_S - 7.742, 1.625)], [0.012, 0.006], 8)
    return [part, stub]


def rudder():
    """Rudder with its horn balance ahead of the hinge."""
    part, rows = Part("Tail/Rudder", "rudder", "Rudder"), []
    zs = [0.264 + (0.470 - 0.264) * i / 16 for i in range(16)] + [0.470 + 0.2213 * i / 7 for i in range(7)] + [0.6913 + 0.5587 * i / 17 for i in range(18)] + [1.262 + (1.552 - 1.262) * math.sin(math.pi / 2 * i / 16) for i in range(17)]
    low_edge = sorted((s, h) for s, h in RUDDER_LINE if s >= 8.08 and h < 0.55)
    crown = [(s, h) for s, h in RUDDER_LINE if s <= 8.60 and h > 1.0]
    for z in zs:
        end = back_at(z)
        if z < 0.425:  # the lower edge slopes up towards the rear
            end = max(HINGE_S + 0.03, lerp(sorted((h, s) for s, h in low_edge if h <= 0.43), z))
        begin = HINGE_S if z < 1.255 else lerp(NOTCH, z) + 0.006
        if z > 1.532:
            begin = next((s for s, h in crown if h >= z), 8.05)
            end = max([s for s, h in crown if h >= z] + [begin + 0.02])
        front = lerp(FIN_LEAD, z)
        rows.append(rounded_nose(lambda s, d: (d, ORIGIN_S - s, z), front, end, 0.085 if z < 1.5 else 0.06, begin, end, 0.018 if z < 1.255 else 0.010))
    part.solid(rows)
    part.hinge = ((0.0, ORIGIN_S - HINGE_S, 0.262), (0.0, ORIGIN_S - HINGE_S, 1.553))
    return part


def tailplane():
    """Trimming tailplane halves, elevator halves and struts."""
    parts, column = [], lambda k: [(r[0], r[k]) for r in TAILPLANE]
    stations = [0.05 + (1.25 - 0.05) * i / 16 for i in range(17)] + [1.25 + 0.27 * math.sin(math.pi / 2 * i / 12) for i in range(1, 13)]
    for side, word in ((1, "Right"), (-1, "Left")):
        fixed, moving, a, b = Part(f"Tail/{word}Tailplane", "cabin_exterior", "Skin"), Part(f"Tail/{word}Elevator", "elevator", "Skin"), [], []
        for x in stations:
            front, hinge, back = (lerp(column(k), x) + TAIL_SHIFT for k in (1, 2, 3))
            thick = 0.085 if x < 1.2 else 0.085 - 0.045 * (x - 1.2) / 0.32
            place = lambda s, d: (side * x, ORIGIN_S - s, TAIL_Z + d)
            a.append(blade(place, front, back, thick, front, max(front + 0.01, hinge - 0.004)))
            end = min(back, lerp(CUTOUT, x) + TAIL_SHIFT) if x < 0.30 else back
            b.append(rounded_nose(place, front, back, thick, hinge, max(end, hinge + 0.01), 0.018 if x <= 1.25 else 0.004))
        zone = lambda i, j: "SkinLower" if j >= 12 else None
        fixed.solid(a, side < 0, zone)
        moving.solid(b, side < 0, lambda i, j: "SkinLower" if j >= 16 else None)
        trim = [("tailplane", (0.0, ORIGIN_S - PIVOT_S, TAIL_Z), (1.0, 0.0, 0.0), 1.0, 0.0, False)]
        fixed.joints, moving.joints = trim, trim
        moving.hinge = ((side * 0.05, ORIGIN_S - 8.110 - TAIL_SHIFT, TAIL_Z), (side * 1.25, ORIGIN_S - 8.110 - TAIL_SHIFT, TAIL_Z))
        strut, (p, q) = Part(f"Tail/{word}Strut", "cabin_exterior", "Skin"), STRUT
        rows = []
        for k in range(7):
            t = k / 6
            m = [u + (v - u) * t for u, v in zip(p, q)]
            wide = 0.036 + 0.010 * math.sin(math.pi * t)
            rows.append([(side * m[0] + 0.30 * wide * math.sin(g) * side * 0.8, ORIGIN_S - m[1] + wide * math.cos(g), m[2] - 0.30 * wide * math.sin(g) * 0.6) for g in (2 * math.pi * (n % 16) / 16 for n in range(17))])
        strut.solid(rows, side < 0)
        parts += [fixed, moving, strut]
    return parts


def tails():
    """Every part of the tail."""
    return [*fin(), rudder(), *tailplane()]
