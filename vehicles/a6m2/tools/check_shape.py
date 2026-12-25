"""Check closed, outward meshes and the sourced dimensions. Exit 1 on any failure."""
import collections
import sys

import shape


def main():
    failed = False
    parts = shape.build()
    for part in parts:
        ids, edges, volume = {}, collections.Counter(), 0.0
        for tri in part.t:
            a, b, c = (part.v[i] for i in tri)
            volume += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6
            i, j, k = (ids.setdefault(tuple(round(q, 6) for q in p), len(ids)) for p in (a, b, c))
            if len({i, j, k}) == 3:
                edges.update(((i, j), (j, k), (k, i)))
        open_edges = sum(count != edges[(b, a)] for (a, b), count in edges.items())
        # Panes, dial faces and the propeller blur are single sheets; the hull and the footwell lining open into each other.
        sheet = part.role in ("cabin_glass", "display_surface", "propeller_disc") or part.name in ("Fuselage/Hull", "Cockpit/Footwell", "Cockpit/BlankFaces")
        bad = not sheet and (open_edges > 0 or volume <= 0)
        failed |= bad
        print(f"{'FAIL' if bad else 'ok  '} {part.name:24s} {len(part.t):6d} triangles  open {open_edges:4d}  volume {volume:8.4f} m3")
    points = [p for part in parts if part.name.split("/")[0] in ("Fuselage", "Wing", "Tail", "Propeller") and part.role not in ("propeller_blades", "propeller_disc") for p in part.v]
    size = [max(p[k] for p in points) - min(p[k] for p in points) for k in range(3)]
    for name, value, want, slack in (("span", size[0], 12.0, 0.02), ("length", size[1], shape.LENGTH, 0.02)):
        bad = abs(value - want) > slack
        failed |= bad
        print(f"{'FAIL' if bad else 'ok  '} {name} {value:.3f} against {want}")
    print(f"     length {size[1]:.3f} against 9.22 m in IIS 59, a conflicting reference {size[1] - 9.22:+.3f} m away")
    area = 2 * sum((shape.edge(3, y) - shape.edge(2, y)) * 0.01 for y in ((i + 0.5) * 0.01 for i in range(600)))
    bad = abs(area - 22.44) > 0.2
    failed |= bad
    print(f"{'FAIL' if bad else 'ok  '} wing area {area:.2f} against 22.44 m2; TAIB 3 prints 23.04 m2 (248 sq ft), a conflicting reference {area - 23.04:+.2f} m2 away")
    sys.exit(failed)


if __name__ == "__main__":
    main()
