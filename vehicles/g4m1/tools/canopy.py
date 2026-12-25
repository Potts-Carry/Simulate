"""Cockpit canopy of the G4M1: flat panes between straight frames, standing on the fuselage.

Layout from period photographs of G4M1 aircraft (10477, 10478, wreck 336): two windscreen panes
with a centre post, a narrow pane between two parallel slanting frames, a quarter light, four side
bays, an opaque longeron above them, and roof panes between hoops with one bar a side.
"""
import numpy as np

import shape as g
from surface import Part

FRAMES = [float(g.fitted(g.side(c))) for c in g.OUT["glazing"]["px"]["canopy_frames_side"]][::-1]
_rows = [g.height(r) - g.DIM["canopy_drop"] for r in g.OUT["glazing"]["px"]["canopy_rows_side"]]
SILL, LOW = _rows[0], _rows[1]
HIGH = LOW + g.DIM["canopy_longeron"]
BAR, DEEP = g.DIM["canopy_frame"], 0.028


def _on(s, z):
    """The point of the drawn body surface on the right side at a height."""
    return np.array([float(g.side_x(np.array(s), np.array(z))), g.S0 - s, z])


def _coplanar(a, b, c, x, z):
    """The point with lateral offset x and height z in the plane of three points."""
    n = np.cross(b - a, c - a)
    return np.array([x, a[1] - (n[0] * (x - a[0]) + n[2] * (z - a[2])) / n[1], z])


def corners():
    """Named corners of the right half. Slanting frames take the stations that make the panes flat."""
    d = g.DIM
    p = {"base": np.array([0, g.S0 - d["windscreen_base_station"], float(g.TOP(d["windscreen_base_station"]))]),
         "top": np.array([0, g.S0 - d["windscreen_top_station"], d["windscreen_top_z"]])}
    s, x = d["windscreen_corner_station"], d["windscreen_corner_x"]
    p["base1"] = np.array([x, g.S0 - s, float(g.top_z(s, x))])
    p["top1"] = _coplanar(p["base"], p["base1"], p["top"], d["windscreen_top_x"], d["windscreen_top_corner_z"])
    p["top2"], sill, low = _on(d["windscreen_head_station"], LOW), _on(FRAMES[0], SILL), _on(FRAMES[0], LOW)
    for _ in range(30):  # the narrow pane and the quarter light share the outer slanting frame
        p["base2"] = _coplanar(p["base1"], p["top1"], p["top2"], float(g.side_x(np.array(d["windscreen_sill_station"]), np.array(SILL))), SILL)
        n = np.cross(low - sill, p["base2"] - sill)
        p["top2"][0] = low[0] - (n[1] * (p["top2"][1] - low[1]) + n[2] * (p["top2"][2] - low[2])) / n[0]
    for i, s in enumerate(FRAMES):
        a = _on(s, HIGH)
        x = a[0] * 0.52
        p.update({f"sill{i}": _on(s, SILL), f"low{i}": _on(s, LOW), f"high{i}": a, f"mid{i}": np.array([x, g.S0 - s, float(g.top_z(s, x))]),
                  f"crown{i}": np.array([0, g.S0 - s, float(g.TOP(s))])})
    return p


GLASS = [("base", "base1", "top1", "top"), ("base1", "base2", "top2", "top1"), ("base2", "sill0", "low0", "top2")]
SOLID = [("top2", "low0", "high0")]
BARS = [("base", "base1"), ("base1", "base2"), ("base", "top"), ("base1", "top1"), ("base2", "top2"), ("top", "top1"), ("top1", "top2"),
        ("base2", "sill0"), ("top2", "low0"), ("top2", "high0"), ("top", "crown0"), ("top1", "mid0"), ("top1", "high0")]
for _i in range(5):
    BARS += [(f"sill{_i}", f"low{_i}"), (f"low{_i}", f"high{_i}"), (f"high{_i}", f"mid{_i}"), (f"mid{_i}", f"crown{_i}")]
GLASS += [("top1", "top2", "high0"), ("top1", "high0", "mid0"), ("top1", "mid0", "crown0"), ("top", "top1", "crown0")]
for _i in range(4):
    _j = _i + 1
    GLASS += [(f"sill{_i}", f"sill{_j}", f"low{_j}", f"low{_i}"), (f"high{_i}", f"high{_j}", f"mid{_j}", f"mid{_i}"),
              (f"mid{_i}", f"mid{_j}", f"crown{_j}", f"crown{_i}")]
    SOLID += [(f"low{_i}", f"low{_j}", f"high{_j}", f"high{_i}")]
    BARS += [(f"sill{_i}", f"sill{_j}"), (f"low{_i}", f"low{_j}"), (f"high{_i}", f"high{_j}"), (f"mid{_i}", f"mid{_j}"), (f"crown{_i}", f"crown{_j}")]


def footprint():
    """Outline of the canopy on the body as (station, degrees): each half with its centreline edge."""
    p = corners()
    line = [p["base"], p["base1"], p["base2"], *(p[f"sill{i}"] for i in range(5))]
    pts = []
    for q in line:
        s = g.S0 - q[1]
        pts.append((s, max(0.0, g.at_z(s, q[2]))))
    rear = pts[-1]
    right = [*pts, (rear[0], 0.0)]
    return right, [(s, 360 - a) for s, a in right]


def flatness():
    """Largest distance of any pane corner from its pane's plane, metres."""
    p = corners()
    worst = 0.0
    for names in GLASS:
        q = np.array([p[n] for n in names])
        worst = max(worst, float(np.abs((q - q.mean(0)) @ np.linalg.svd(q - q.mean(0))[2][2]).max()))
    return worst


def canopy():
    """Glass, frames and the strip that joins the straight frames to the curved skin."""
    glass, frame = Part("Fuselage/CanopyGlass", "cabin_glass", "Glass"), Part("Fuselage/CanopyFrame", None, "Upper")
    c = corners()
    inside = np.array([0, g.S0 - 4.5, 0.6])
    for hand in (1, -1):
        p = {k: v * [hand, 1, 1] for k, v in c.items()}
        normals = {}
        for group, part in ((GLASS, glass), (SOLID, frame)):
            for names in group:
                q = np.array([p[n] for n in names])
                n = np.linalg.svd(q - q.mean(0))[2][2]
                n = n * np.sign(n @ (q.mean(0) - inside))
                part.face(q - np.outer((q - q.mean(0)) @ n, n), n)
                if part is frame:
                    part.face(q - np.outer((q - q.mean(0)) @ n, n) - 0.004 * n, -n)
                for a, b in zip(names, names[1:] + names[:1]):
                    normals.setdefault(frozenset((a, b)), []).append(n)
        for a, b in BARS:
            if hand < 0 and abs(p[a][0]) + abs(p[b][0]) < 1e-9:
                continue  # the centre bars belong to both halves
            d = p[b] - p[a]
            size = np.linalg.norm(d)
            d /= size
            n = sum(normals[frozenset((a, b))])
            if abs(p[a][0]) + abs(p[b][0]) < 1e-9:
                n = n * [0, 1, 1]
            n = n - d * (n @ d)
            n /= np.linalg.norm(n)
            wide = BAR * (2.0 if a.startswith(("crown", "top")) and b.startswith("crown") and abs(p[b][0]) < 1e-9 and abs(p[a][0]) < 1e-9 else 1.0)
            frame.box((p[a] + p[b]) / 2 - n * (DEEP / 2 - 0.007), (size + BAR * 0.8, wide, DEEP), [d, np.cross(n, d), n])
        # Ruled strip from the straight frames down to the cut edge of the skin.
        base = ["base", "base1", "base2", *(f"sill{i}" for i in range(5))]
        for a, b in zip(base, base[1:]):
            t = np.linspace(0, 1, 9)
            sa, sb = g.S0 - c[a][1], g.S0 - c[b][1]
            aa, ab = max(0.0, g.at_z(sa, c[a][2])), max(0.0, g.at_z(sb, c[b][2]))
            skin = g.body(sa + (sb - sa) * t, (aa + (ab - aa) * t) * hand)
            straight = p[a] + (p[b] - p[a]) * t[:, None]
            frame.grid([skin, straight], outward=inside)
        t = np.linspace(0, 1, 13)
        rim = g.at_z(FRAMES[-1], SILL)
        chain = np.array([p[k] for k in ("sill4", "low4", "high4", "mid4", "crown4")])
        size = np.r_[0, np.cumsum(np.linalg.norm(np.diff(chain, axis=0), axis=1))]
        skin = g.body(np.full(13, FRAMES[-1]), rim * (1 - t) * hand)
        arc = np.r_[0, np.cumsum(np.linalg.norm(np.diff(skin, axis=0), axis=1))]
        hoop = np.stack([np.interp(arc / arc[-1] * size[-1], size, chain[:, k]) for k in range(3)], -1)
        frame.grid([skin - [0, 0.012, 0], hoop], outward=inside + [0, 5, 0])
    return [glass, frame]
