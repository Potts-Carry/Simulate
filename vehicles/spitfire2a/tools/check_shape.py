"""Checks closed, outward meshes and the sourced dimensions. Exit 1 on any failure.

Run: uv run --no-project --python 3.12 python check_shape.py
"""
import collections
import sys

import shape


def leaks(part):
    """Unmatched directed edges and enclosed volume."""
    ids, edges, volume = {}, collections.Counter(), 0.0
    for tri in part.t:
        a, b, c = (part.v[i] for i in tri)
        volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6
        i, j, k = (ids.setdefault(tuple(round(q, 6) for q in p), len(ids)) for p in (a, b, c))
        if len({i, j, k}) == 3:
            edges.update(((i, j), (j, k), (k, i)))
    return sum(count != edges[(b, a)] for (a, b), count in edges.items()), volume


def main():
    """Prints one line per check."""
    failed = False
    parts = shape.build()
    whole = shape.Part("Hull and lining", "cabin_exterior", "Skin")
    for piece in shape.fuselage():  # each has the opening's edge; together they must close
        base = len(whole.v)
        whole.v += piece.v
        whole.t += [tuple(base + i for i in t) for t in piece.t]
    parts.insert(0, whole)
    for part in parts:
        gaps, volume = leaks(part)
        bad = part.role != "cabin_glass" and not getattr(part, "open", False) and (gaps > 0 or volume <= 0)
        failed |= bad
        print(f"{'FAIL' if bad else 'ok  '} {part.name:28s} {len(part.t):6d} triangles  open {gaps:4d}  volume {volume:9.5f} m3")
    size = lambda names, k: (lambda q: max(q) - min(q))([p[k] for part in parts if part.name.split("/")[0] in names for p in part.v])
    tail = min(p[1] for part in parts if part.name == "Tail/Rudder" for p in part.v)
    area = lambda lead, trail, half: 2 * sum((trail((i + 0.5) * half / 2000) - lead((i + 0.5) * half / 2000)) * half / 2000 for i in range(2000))
    reach = max(abs(p[0]) for part in parts if part.role == "propeller_blades" for p in part.v)
    checks = (("wing span", size(("Wing",), 0), 11.252, 0.02, "36 ft 11 in, NACA L-334"), ("tailplane span", size(("Tail",), 0), 3.200, 0.01, "10 ft 6 in, NACA L-334"),
              ("length on the P7350 spinner", shape.ORIGIN_S - tail, 9.119, 0.03, "29 ft 11 in, NACA L-334, a check not an input"),
              ("wing area", area(shape.LEAD, shape.TRAIL, shape.SPAN / 2), 22.48, 0.67, "242 sq ft, within 3 %"),
              ("propeller radius sideways", reach, 1.6383 * 0.866, 0.06, "10 ft 9 in, one blade up"))
    for name, value, want, slack, source in checks:
        bad = abs(value - want) > slack
        failed |= bad
        print(f"{'FAIL' if bad else 'ok  '} {name} {value:.3f} against {want:.3f} ({source})")
    print(f"     wing root chord {shape.TRAIL(0) - shape.LEAD(0):.3f} m; printed 8.26 ft is 2.518 m")
    sys.exit(failed)


if __name__ == "__main__":
    main()
