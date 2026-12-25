"""Panel joints cut into the skins. Only joints seen in m11, m16, w01 or w02 are drawn; positions about 10 mm."""
import inlay
import wells
from shape import BOTTOM, TOP, HINGE_TAIL, hull_side, hull_x, lerp, spread, wing_point, LEAD, TRAIL, world

# Straight runs on the hull as (s, z) corner lists, both sides.
RUNS = (
    ((0.685, 0.185), (2.42, 0.200)),  # upper cowling joint
    ((0.68, -0.155), (1.00, -0.250), (1.35, -0.390), (1.62, -0.500), (1.83, -0.600)),  # lower cowling joint
    ((2.42, 0.010), (3.31, 0.018)),  # lower edge of the tank panel
)
DOOR = ((3.81, 0.355), (3.83, 0.018), (4.265, 0.018), (4.27, 0.355))  # port side only, m11
HOOPS = ((0.676, 0.0, 180.0), (2.42, 0.0, 128.0), (3.315, 0.0, 95.0), (7.56, 0.0, 180.0))  # station and angle range


def hull_normal(s, z, side):
    """Outward direction of the hull side."""
    d = 0.004
    slope = (hull_x(s, z + d) - hull_x(s, z - d)) / (2 * d)
    return (side, 0.0, -side * slope * side)


def along(corners, side):
    """Bands along a run on the hull side."""
    out = []
    for (s0, z0), (s1, z1) in zip(corners, corners[1:]):
        n = max(1, int(max(abs(s1 - s0), abs(z1 - z0)) / 0.05))
        pts = [(s0 + (s1 - s0) * i / n, z0 + (z1 - z0) * i / n) for i in range(n + 1)]
        for (a, za), (b, zb) in zip(pts, pts[1:]):
            out.append((world(side * hull_x(a, za), a, za), world(side * hull_x(b, zb), b, zb), hull_normal((a + b) / 2, (za + zb) / 2, side), 0.004, "Line"))
    return out


def hoop(s, first, last):
    """Bands round a frame station."""
    side, out = hull_side(s), []
    mid, low, high = 0.0, BOTTOM(s), TOP(s)
    cut = lambda z: high - (high - low) * (last / 180.0)
    keep = [p for p in side if p[1] >= cut(0) - 1e-6]
    for (x0, z0), (x1, z1) in zip(keep, keep[1:]):
        if abs(x1 - x0) + abs(z1 - z0) < 1e-4:
            continue
        for k in (1, -1):
            out.append((world(k * x0, s, z0), world(k * x1, s, z1), (k * (z0 - z1), 0.0, x1 - x0), 0.004, "Line"))
    return [b for b in out if sum(c * c for c in b[2]) > 1e-10]


def scaled(band):
    """Band with a unit normal."""
    a, b, n, *rest = band
    size = sum(c * c for c in n) ** 0.5
    return (a, b, tuple(c / size for c in n), *rest)


def engrave(parts):
    """Cuts the joints into the hull."""
    hull = parts[0]
    bands = [b for run in RUNS for side in (1, -1) for b in along(run, side)] + along(DOOR, -1)
    for s, first, last in HOOPS:
        bands += hoop(s, first, last)
    inlay.cut(hull, [scaled(b) for b in bands])
    for part in parts:
        if part.name.endswith("Panel"):
            inlay.cut(part, wells.slots(1 if "Right" in part.name else -1))
    return parts
