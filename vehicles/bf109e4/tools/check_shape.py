"""Check closed, outward meshes and the sourced dimensions. Exit 1 on any failure."""
import collections
import math
import sys

import airframe
import details
import openings
import tail as tail_module
import wing
from shape import ORIGIN_S

FOOT = 0.3048
# Sources that contradict each other: the row still prints FAIL, with the reason, but does not fail the run.
CONFLICTS = {
    "wing area m2, maker": "the maker's 16.40 m2 against RAE's 174 sq ft; RAE's chords and span give the drawn wing, and what the maker counts is not stated",
    "rudder area m2": "RAE's 7.31 sq ft against the outline in two side photographs; whether RAE counts the horn is not stated",
}


def mesh_faults(part):
    """Open edges and signed volume of one part."""
    ids, edges, volume = {}, collections.Counter(), 0.0
    for tri in part.t:
        a, b, c = (part.v[i] for i in tri)
        volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6
        i, j, k = (ids.setdefault(tuple(round(q, 6) for q in p), len(ids)) for p in (a, b, c))
        if len({i, j, k}) == 3:
            edges.update(((i, j), (j, k), (k, i)))
    return sum(count != edges[(b, a)] for (a, b), count in edges.items()), volume


def outline_area(points):
    """Area of a closed outline."""
    return abs(sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(points, points[1:] + points[:1]))) / 2


def movable(part, plan, cut=None):
    """Projected area of a thin surface aft of its hinge line, from its triangles."""
    total = 0.0
    for tri in part.t:
        p = [[part.v[i][k] for k in plan] for i in tri]
        if cut is None or all(q[1] <= cut + 0.001 for q in p):
            total += outline_area(p) / 2
    return total


def tail_rows(part):
    """Height and depth of each section of the fin."""
    rows = {}
    for p in part.v:
        rows.setdefault(round(p[2], 4), []).append(p[1])
    return [(z, max(v) - min(v)) for z, v in sorted(rows.items()) if len(v) > 2]


def stowage(parts):
    """The right-hand gear drawn up: rows of name, worst value, wanted value and slack in metres."""
    named = {p.name: p for p in parts}
    station = lambda p: (p[0], ORIGIN_S - p[1], p[2])
    tyre = [station(details.stow(p)) for p in named["Gear/RightWheel"].v]
    cover = [station(details.stow(p)) for p in named["Gear/RightCover"].v]
    x0, s0, radius, _ = openings.WELL
    roof = min(wing.skin_z(x, s, 1) - z for x, s, z in tyre if wing.lead(x) < s)
    return [
        ("tyre edge inside the well", radius - max(math.hypot(x - x0, s - s0) for x, s, z in tyre), 0.02, 0.02),
        ("tyre below the upper skin", roof, 0.03, 0.03),
        ("cover against the lower skin", max((z - wing.skin_z(x, s, -1) for x, s, z in cover if x > wing.ROOT_X and wing.lead(x) + 0.05 < s), key=abs), 0.0, 0.02),
    ]


def dimensions(parts):
    """Rows of name, value, sourced figure and slack."""
    named = {p.name: p for p in parts}
    body = [p for part in parts if part.name.split("/")[0] in ("Fuselage", "Wing", "Tail", "Propeller") and part.role != "propeller_blades" and part.name != "Wing/Pitot" for p in part.v]
    size = [max(p[k] for p in body) - min(p[k] for p in body) for k in range(3)]
    steps = [(i + 0.5) * wing.HALF_SPAN / 4000 for i in range(4000)]

    def chord(x):
        if x < wing.ROOT_X:
            return wing.chord(wing.ROOT_X)
        inside = [u for u in (k / 200 for k in range(201)) if x <= max(wing.TIP_X, wing.pchip(wing.TIP, u))]
        return wing.chord(x) * (inside[-1] - inside[0]) if inside else 0.0

    area = 2 * sum(chord(x) for x in steps) * wing.HALF_SPAN / 4000
    blades = [math.hypot(p[0], p[2]) for part in parts if part.role == "propeller_blades" for p in part.v]
    wheels = [min(named[f"Gear/{w}Wheel"].v, key=lambda p: p[2])[0] for w in ("Right", "Left")]  # where the tyre meets the ground
    tail = [p for p in parts if p.name in ("Tail/RightElevator", "Tail/LeftElevator")]
    low = [p for p in tail_rows(named["Tail/Fin"]) if p[0] < 0.66]
    fin_in_hull = sum(b[0] - a[0] for a, b in zip(low, low[1:])) * low[0][1]
    return [
        ("span", size[0], 9.90, 0.01), ("length", size[1], 8.76, 0.01), ("wing area m2, RAE", area, 174 * FOOT**2, 0.20), ("wing area m2, maker", area, 16.40, 0.20),
        ("propeller diameter", 2 * max(blades), 3.10, 0.01), ("track", wheels[0] - wheels[1], 2.0, 0.06),
        ("rudder area m2", movable(named["Tail/Rudder"], (2, 1), ORIGIN_S - 8.10 + 0.004), 0.58 * 12.61 * FOOT**2, 0.03),
        ("fin and rudder m2", movable(named["Tail/Rudder"], (2, 1)) + movable(named["Tail/Fin"], (2, 1)) - fin_in_hull, 12.61 * FOOT**2, 0.10),
        ("elevator area m2", sum(movable(p, (0, 1), ORIGIN_S - 8.110 - tail_module.TAIL_SHIFT + 0.004) for p in tail), 0.371 * 24.46 * FOOT**2, 0.05),
        ("both flaps m2", sum(movable(named[f"Wing/{w}Flap"], (0, 1)) for w in ("Right", "Left")), 0.1425 * 174 * FOOT**2, 0.12),
        ("both ailerons m2", sum(movable(named[f"Wing/{w}Aileron"], (0, 1)) for w in ("Right", "Left")), 11.0 * FOOT**2, 0.06),
        ("slat share of span", (wing.SLAT[1] - wing.SLAT[0]) / wing.HALF_SPAN, 0.462, 0.01),
    ]


def main():
    failed, parts = False, airframe.build()
    for part in parts:
        open_edges, volume = mesh_faults(part)
        # The radiator duct and its flap are lined sheets open to the wing skin above; the blur disc and the dial faces are flat.
        sheet = part.name.endswith(("Radiator", "RadiatorFlap")) or part.role in ("propeller_disc", "display_surface")
        bad = not sheet and (open_edges > 0 or volume <= 0)
        failed |= bad
        if bad or "-v" in sys.argv:
            print(f"{'FAIL' if bad else 'ok  '} {part.name:26s} {len(part.t):6d} triangles  open {open_edges:4d}  volume {volume:9.5f} m3")
    print(f"{len(parts)} parts, {sum(len(p.t) for p in parts)} triangles")
    for name, value, want, slack in dimensions(parts) + stowage(parts):
        bad = abs(value - want) > slack
        failed |= bad and name not in CONFLICTS
        if bad and name in CONFLICTS:
            print(f"DIFFERS {name}: {CONFLICTS[name]}")
        print(f"{'FAIL' if bad else 'ok  '} {name} {value:.3f} against {want:.3f} within {slack}")
    sys.exit(failed)


if __name__ == "__main__":
    main()
