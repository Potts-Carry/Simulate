"""Paint edges of W.Nr 4101 on 27 November 1940, cut into the skins so that no texture is needed.

PHOTO is the Manston photograph rectified on the drawn hull: a dark deck, light sides under heavy brushed or sprayed
patches, and a cowling that is light ahead of the joint and dark behind it on top. Only the port side was photographed;
the starboard patches are ASSUMED to be alike. The upper wing shows two tones, but its foreshortened outline cannot be
measured, so the straight-edged pattern there is ASSUMED.
"""
import math

import skin
from shape import COWL_JOINT, ORIGIN_S, lerp


DECK = [(1.8, 0.47), (2.72, 0.50), (3.9, 0.58), (4.4, 0.66), (5.5, 0.665), (7.0, 0.62), (8.2, 0.60)]  # lower edge of the dark deck by station: PHOTO
# Dark patches of the port side: station, height, half length, half height, weight. PHOTO
PATCHES = [(1.98, 0.10, 0.22, 0.12, 0.7), (2.30, -0.02, 0.25, 0.14, 0.7), (2.66, 0.22, 0.20, 0.20, 0.65), (2.95, 0.02, 0.28, 0.12, 0.5), (3.70, 0.02, 0.45, 0.10, 0.35),
           (4.02, 0.22, 0.14, 0.24, 0.55), (4.52, 0.40, 0.20, 0.22, 0.6), (4.48, 0.10, 0.16, 0.16, 0.5), (4.92, 0.12, 0.26, 0.24, 0.5), (5.10, 0.62, 0.30, 0.12, 0.45), (5.62, 0.35, 0.50, 0.22, 0.35),
           (6.28, 0.42, 0.10, 0.26, 0.45), (6.66, 0.30, 0.10, 0.24, 0.40), (7.06, 0.34, 0.16, 0.16, 0.65), (7.30, 0.55, 0.22, 0.12, 0.5), (6.10, 0.02, 0.22, 0.12, 0.45),
           (7.56, 0.40, 0.18, 0.14, 0.5), (7.72, 1.46, 0.16, 0.12, 0.6), (7.98, 1.02, 0.12, 0.14, 0.5)]
LIGHT, DEEP = (0.300, 0.400, 0.420), (0.050, 0.062, 0.040)  # linear RGB of the sides and of the dark paint, as in airframe.MATERIALS
STEPS = 10  # shades between them: brushed and sprayed edges fade, and a mesh without a texture can only do so in steps


def shades():
    """Finishes between the light and the dark paint, evenly spaced to the eye, and the field value where each begins."""
    levels, finishes = [], {}
    eye = lambda share: [a ** (1 / 3) + (b ** (1 / 3) - a ** (1 / 3)) * share for a, b in zip(LIGHT, DEEP)]
    for k in range(1, STEPS + 1):
        edge, middle = ([c**3 for c in eye(share)] for share in ((k - 0.5) / STEPS, k / STEPS))
        name = "Skin" if k == STEPS else f"Tone{k:02d}"
        levels.append((0.16 + 0.64 * (LIGHT[1] - edge[1]) / (LIGHT[1] - DEEP[1]), name))
        if k < STEPS:
            finishes[name] = (tuple(round(c, 4) for c in middle), 0.0, 0.6, 1, 0)
    return levels, finishes


LEVELS, TONES = shades()
# The second upper colour in plan: signed x and s of each corner. ASSUMED
SPLINTER = [[(-4.99, 1.5), (-3.75, 1.5), (-3.05, 3.7), (-4.30, 3.7)], [(-2.45, 1.5), (-1.35, 1.5), (-1.95, 4.2), (-2.75, 4.2)], [(-1.00, 1.5), (0.05, 1.5), (0.05, 4.5), (-0.65, 4.5)],
            [(1.00, 1.5), (2.10, 1.5), (1.55, 4.2), (0.55, 4.2)], [(3.05, 1.5), (4.20, 1.5), (4.75, 3.7), (3.50, 3.7)],
            [(-1.25, 7.2), (-0.65, 7.2), (-0.30, 8.6), (-0.95, 8.6)], [(0.25, 7.2), (0.95, 7.2), (0.70, 8.6), (0.08, 8.6)]]


def ripple(p):
    """A smooth wandering value between about -1 and 1."""
    x, y, z = p[0] * 7.1, p[1] * 5.3, p[2] * 7.9
    a = math.sin(y + 1.3 * math.sin(0.61 * z + 0.4) + x) + math.sin(1.63 * z - 0.83 * y + 1.9 * math.sin(0.47 * y))
    return (a + 0.7 * math.sin(2.23 * y + 1.71 * z + 2.0 * math.sin(0.9 * x + 1.1))) / 2.7


def patches(p):
    """How much dark paint covers a side of the fuselage or fin, 0 to 1. Ripples bend and break the patches' edges."""
    far = 1.0 if p[0] < 0 else 0.8
    s, z = ORIGIN_S - p[1] + 0.07 * ripple((p[0], p[2] * 1.9, p[1] * 0.8)), p[2] + 0.05 * ripple((p[2], p[1] * 1.6, 0.7))
    patch = max(w * math.exp(-(((s - a) / b) ** 2 + ((z - c) / d) ** 2) ** 1.5 * 0.7) for a, c, b, d, w in PATCHES)
    side = 0.20 + 0.75 * far * patch + 0.17 * ripple(p) + 0.09 * ripple(tuple(2.6 * c for c in p))
    return side if p[2] > -0.05 else side * max(0.0, 1 + (p[2] + 0.05) / 0.16)


def hull(p):
    """The patches and the dark deck."""
    edge = lerp(DECK, ORIGIN_S - p[1]) + 0.03 * ripple((0, p[1] * 1.7, 0.3))
    return max(patches(p), 0.5 + (p[2] - edge) / 0.14)


def spinner(cutter):
    """Report 102/4: green with one white segment. A third between two blades, on the side away from the camera, is ASSUMED."""
    for k in range(6):
        a, b = (2 * math.pi / 3 * (k + i) / 6 for i in (0, 1))
        normals = [(math.cos(a), 0.0, -math.sin(a)), (-math.cos(b), 0.0, math.sin(b))]
        middle = (math.sin((a + b) / 2), 0.0, math.cos((a + b) / 2))
        planes = [(n, 0.0) for n in normals] + [(middle, 0.02), (tuple(-c for c in middle), -1.0)]
        cutter.cut(planes, [(-0.4, ORIGIN_S - 0.4, -0.4), (0.4, ORIGIN_S, 0.4)], "SpinnerWhite", only=("Spinner",))


def apply(parts, cutters):
    """Paints the skins; parts not yet being cut get a cutter of their own."""
    named = {p.name: p for p in parts}
    use = lambda name: cutters.setdefault(name, skin.Skin(named[name])) if name in cutters or name in named else None
    for name, field in (("Fuselage/Hull", hull), ("Tail/Fin", patches)):
        cutter = use(name)
        for face in cutter.faces:
            if face[0] and face[1] in ("Skin", "Cowl"):
                face[1] = "SkinLower"
        cutter.tones(field, LEVELS, ("SkinLower",), 0.055)
    for name in named:
        if name.startswith("Wing/") and "Radiator" not in name or name.endswith(("Tailplane", "Elevator")):
            cutter = use(name)
            for ring in SPLINTER:
                points = [(x, ORIGIN_S - s, z) for z in (-0.5, 1.0) for x, s in ring]
                cutter.cut(skin.prism(points[:4], (0.0, 0.0, 1.0), 0.0, 1.6), points, "SkinTwo", only=("Skin",))
    spinner(use("Propeller/Spinner"))
