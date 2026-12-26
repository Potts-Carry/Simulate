#!/usr/bin/env python3
"""The keys and knobs of the avionics: their parts in the cockpit and `cockpit/controls.json`.

A set of avionics names its controls and reads them; this table says where they are. Places are
judged from published photographs of the flight deck, as parts of the width and height of the
unit's picture from its top left corner. Caps and knobs stand out of the panel, with their
lettering engraved. The picture behind them is for the lamps.
"""
import json
import math
import os

import lettering
from cockpit import PIXELS, SCREENS, at
from shape import Part, tube

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "cockpit", "controls.json")
CLICK = round(math.tau / 24, 6)  # turn of a knob by one click
PUSH = 0.0010  # travel of a key or a pushed knob, metres
TILT = 0.15  # lean of a stick, radians
CAP = 0.0018  # height of a key above the panel
INK = 0.0002  # height of lettering above what it stands on

# name, place, radius, foot and height above the panel in metres, whether it is pushed, and the
# keys by which a stick is tilted.
GUIDANCE_KNOBS = [(name, (u, 0.70), 0.0105, 0, 0.015, True, "") for name, u in (
    ("course_left", 0.067), ("speed", 0.325), ("heading", 0.631), ("altitude", 0.806), ("course_right", 0.929))]
DISPLAY_KNOBS = [("range", (0.16, 0.50), 0.0075, 0, 0.013, True, "pan"), ("pfd_outer", (0.44, 0.52), 0.0088, 0, 0.007, False, ""),
                 ("pfd_inner", (0.44, 0.52), 0.0060, 0.007, 0.014, True, ""), ("baro", (0.856, 0.505), 0.0085, 0, 0.013, True, "")]
UNDER = 1.225  # under the picture of a touch controller
TOUCH_KNOBS = [("joystick", (0.165, UNDER), 0.0085, 0, 0.014, True, "joystick"), ("middle_knob", (0.53, UNDER), 0.0058, 0, 0.012, True, ""),
               ("right_outer", (0.855, UNDER), 0.0095, 0, 0.010, False, ""), ("right_inner", (0.855, UNDER), 0.0056, 0.010, 0.019, True, "")]
STANDBY_KNOBS = [("baro", (1.0, 1.10), 0.0060, 0, 0.010, True, "")]
# name, place, lettering; a boxed one has a line around it.
GUIDANCE_KEYS = [
    ("fd_left", (0.067, 0.174), "[FD"), ("vs", (0.191, 0.174), "VS"), ("vnav", (0.278, 0.174), "VNAV"), ("flc", (0.366, 0.174), "FLC"),
    ("ap", (0.454, 0.174), "[AP"), ("cpl", (0.454, 0.500), "CPL"), ("nav", (0.542, 0.174), "NAV"), ("hdg", (0.631, 0.174), "HDG"),
    ("appr", (0.719, 0.174), "APPR"), ("alt", (0.807, 0.174), "ALT"), ("fd_right", (0.932, 0.174), "[FD"),
    ("bank", (0.542, 0.826), "BANK"), ("bc", (0.718, 0.826), "B/C")]
DISPLAY_KEYS = [("clr", (0.30, 0.207), "CLR"), ("ent", (0.307, 0.80), "[ENT"), ("direct_to", (0.57, 0.207), ">"), ("fpl", (0.577, 0.80), "FPL"),
                ("com_nav", (0.72, 0.207), "COM|NAV"), ("proc", (0.73, 0.80), "PROC")]
STANDBY_KEYS = [("menu", (0.41, 1.10), "M")]
# The two words beside the ring of the speed knob are keys without caps.
WORDS = [("speed_fms", (0.302, 0.47)), ("speed_man", (0.350, 0.47))]
KEY_SIZE = {"guidance_panel": (0.0172, 0.0120), "pfd_controller": (0.0155, 0.0115), "standby": (0.0090, 0.0075)}
# Lettering on the panel itself: text, place, height in metres.
GUIDANCE_WORDS = [
    ("L CRS", (0.067, 0.48), 0.0030), ("SPD", (0.325, 0.383), 0.0030), ("FMS", (0.302, 0.47), 0.0024), ("MAN", (0.350, 0.47), 0.0024),
    ("HDG", (0.631, 0.48), 0.0030), ("ALT", (0.806, 0.48), 0.0030), ("R CRS", (0.929, 0.48), 0.0030), ("DN", (0.218, 0.39), 0.0026),
    ("^", (0.218, 0.47), 0.0030), ("~", (0.218, 0.75), 0.0030), ("UP", (0.218, 0.84), 0.0026), ("PUSH DIR", (0.067, 0.92), 0.0020),
    ("PUSH IAS-MACH", (0.325, 0.92), 0.0020), ("PUSH SYNC", (0.631, 0.92), 0.0020), ("PUSH FINE", (0.806, 0.92), 0.0020), ("PUSH DIR", (0.929, 0.92), 0.0020)]
DISPLAY_WORDS = [("RANGE", (0.16, 0.14), 0.0026), ("PFD", (0.44, 0.23), 0.0026), ("BARO", (0.856, 0.23), 0.0026),
                 ("PUSH PAN", (0.16, 0.85), 0.0017), ("PUSH ENT", (0.44, 0.78), 0.0017), ("PUSH STD", (0.856, 0.78), 0.0017)]
WHEEL, WHEEL_R, WHEEL_SUNK = (0.192, 0.61), 0.0150, 0.0080
# How far from the middle of a stick, and in which direction right and up, it is tilted.
WAYS = {"up": (0, 1), "down": (0, -1), "left": (-1, 0), "right": (1, 0)}


def units():
    """Each unit with its frame, its knobs, its keys, and the lettering of its panel."""
    for name, centre, w, h, tilt, _ in SCREENS:
        face = Face(centre, w, h, tilt)
        if name == "guidance_panel":
            yield name, face, GUIDANCE_KNOBS, GUIDANCE_KEYS, GUIDANCE_WORDS
        elif name.startswith("pfd_controller"):
            yield name, face, DISPLAY_KNOBS, DISPLAY_KEYS, DISPLAY_WORDS
        elif name.startswith("controller"):
            yield name, face, TOUCH_KNOBS, [], []
        elif name == "standby":
            yield name, face, STANDBY_KNOBS, STANDBY_KEYS, []


def key_size(unit):
    """The width and height of the keys of a unit."""
    return next(size for start, size in KEY_SIZE.items() if unit.startswith(start))


class Face:
    """A unit's picture in the model: places on it, and the directions along and out of it."""

    def __init__(self, centre, w, h, tilt):
        self.centre, self.w, self.h, t = centre, w, h, math.radians(tilt)
        self.up, self.out = (0.0, math.sin(t), math.cos(t)), (0.0, -math.cos(t), math.sin(t))

    def at(self, place, above=0.0):
        """The model coordinates of a place on the picture, `above` it by so many metres."""
        across, up = (place[0] - 0.5) * self.w, (0.5 - place[1]) * self.h
        o = at(*self.centre)
        return tuple(o[i] + (across if i == 0 else 0.0) + self.up[i] * up + self.out[i] * above for i in range(3))

    def beside(self, place, right, up):
        """The place so many metres right and up of another."""
        return place[0] + right / self.w, place[1] - up / self.h


def disc(part, centre, out, r, n=24):
    """A flat round cap that faces `out`, which is square to the x axis."""
    up = (0.0, out[2], -out[1])
    part.poly([tuple(centre[i] + r * (math.cos(math.tau * k / n) * (i == 0) + math.sin(math.tau * k / n) * up[i]) for i in range(3)) for k in range(n)])


def wheel(face):
    """The pitch wheel, half sunk in the guidance panel, and its marks."""
    body, marks = Part("Cockpit/Avionics/guidance_panel/pitch_wheel/Wheel", "cabin_interior", "Dark"), Part("Cockpit/Avionics/guidance_panel/pitch_wheel/Marks", "cabin_interior", "Metal")
    x, y, z = axle = face.at(WHEEL, -WHEEL_SUNK)
    a, b = (x - 0.004, y, z), (x + 0.004, y, z)
    tube(body, a, b, WHEEL_R, 24)
    for side in (a, b):
        body.poly([(side[0], y + WHEEL_R * math.cos(math.tau * k / 24), z + WHEEL_R * math.sin(math.tau * k / 24)) for k in range(24)])
    for k in range(12):
        s, c = math.sin(math.tau * k / 12), math.cos(math.tau * k / 12)
        r, half = WHEEL_R + 0.0003, 0.0006
        marks.poly([(x + dx, y + r * c - e * s, z + r * s + e * c) for dx, e in ((-0.004, -half), (0.004, -half), (0.004, half), (-0.004, half))])
    return axle, [body, marks]


def write_text(part, face, place, text, high, above):
    """Lettering around a place, `above` the picture; `|` parts its lines."""
    lines = text.split("|")
    for row, line in enumerate(lines):
        lift = ((len(lines) - 1) / 2 - row) * high * 1.45
        for quad in lettering.strokes(line, high):
            part.poly([face.at(face.beside(place, x, y + lift), above) for x, y in quad])


def cap(face, folder, place, text, size):
    """A key that stands out of the panel, and its lettering."""
    (w, h), body = size, Part(f"{folder}/Cap", "cabin_interior", "Panel")
    ring = [[face.at(face.beside(place, a * (w / 2 - e), b * (h / 2 - e)), z) for a, b in ((-1, 1), (-1, -1), (1, -1), (1, 1))]
            for z, e in ((0.0, 0.0), (CAP - 0.0005, 0.0), (CAP, 0.0005))]
    for low, high in zip(ring, ring[1:]):
        for i in range(4):
            j = (i + 1) % 4
            body.poly([high[i], low[i], low[j], high[j]])
    body.poly(ring[-1])
    word, boxed = Part(f"{folder}/Word", "cabin_interior", "White"), text.startswith("[")
    text = text.lstrip("[")
    high = min(0.0032, (w - 0.0035) / lettering.width(max(text.split("|"), key=len), 1.0))
    write_text(word, face, place, text, high, CAP + INK)
    if boxed:
        a, b, t = lettering.width(text, high) / 2 + 0.0014, high / 2 + 0.0013, 0.0002
        for x, y, p, q in ((0, b, a, t), (0, -b, a, t), (-a, 0, t, b), (a, 0, t, b)):
            word.poly([face.at(face.beside(place, x + i * p, y + j * q), CAP + INK) for i, j in ((-1, 1), (-1, -1), (1, -1), (1, 1))])
    return [body, word]


def parts():
    """The knobs, the pitch wheel, the keys and the lettering."""
    out = []
    for unit, face, knobs, keys, words in units():
        root = f"Cockpit/Avionics/{unit}"
        for name, place, r, foot, top, _, _ in knobs:
            body = Part(f"{root}/{name}/Knob", "cabin_interior", "Dark")
            tube(body, face.at(place, foot), face.at(place, top), r, 24)
            disc(body, face.at(place, top), face.out, r)
            mark, t = Part(f"{root}/{name}/Mark", "cabin_interior", "Metal"), 0.0004
            mark.poly([face.at(face.beside(place, x, y * r), top + INK) for x, y in ((-t, 0.95), (-t, 0.70), (t, 0.70), (t, 0.95))])
            out += [body, mark]
        for name, place, text in keys:
            out += cap(face, f"{root}/{name}", place, text, key_size(unit))
        if words:
            panel = Part(f"{root}/Lettering", "cabin_interior", "White")
            for text, place, high in words:
                write_text(panel, face, place, text, high, INK)
            out.append(panel)
        if unit == "guidance_panel":
            out += wheel(face)[1]
    return out


def rounded(v):
    """Numbers short enough to read, without a negative zero."""
    return [round(c, 6) + 0.0 for c in v]


def touch(face, place, half, middle):
    """A box over a place, `middle` above the picture."""
    axes = [[1.0, 0.0, 0.0], rounded(face.up), rounded(face.out)]
    return [{"centre": rounded(face.at(place, middle)), "axes": axes, "half": rounded(half)}]


def motion(kind, origin, axis, travel):
    """How a control moves: `travel` along or about `axis` through `origin`."""
    return [{"type": kind, "origin": rounded(origin), "axis": rounded(axis), "travel": travel}]


def tilts(unit, face, place, r, top, way):
    """The keys that tilt a stick, beside its cap and as high."""
    for name, (right, up) in WAYS.items():
        # The stick leans from `out` towards the way it is tilted.
        axis = [-up, 0.0, 0.0] if up else [right * c for c in face.up]
        spot = face.beside(place, right * (r + 0.0022), up * (r + 0.0022))
        yield {"id": f"{unit}.{way}_{name}", "avionics": True, "touch": touch(face, spot, (0.0021, 0.0021, top / 2), top / 2),
               "motion": motion("turn", face.at(place), axis, {"out": 0.0, "in": TILT})}


def entries():
    """Every control of `cockpit/controls.json`."""
    for unit, face, knobs, keys, _ in units():
        root, into = f"/Longitude/Cockpit/Avionics/{unit}", [-c for c in face.out]
        slide = lambda place: motion("slide", face.at(place), into, {"out": 0.0, "in": PUSH})
        for name, place, r, foot, top, push, way in knobs:
            entry, carriers = {"id": f"{unit}.{name}", "avionics": True}, []
            if way:
                sides = list(tilts(unit, face, place, r, top, way))
                yield from sides
                carriers += [side["id"] for side in sides]
            if push:
                entry["push"] = f"{unit}.{name}_push"
                yield {"id": entry["push"], "avionics": True, "motion": slide(place)}
                carriers.append(entry["push"])
            if carriers:
                entry["carried_by"] = carriers
            yield entry | {"prims": {"moving": [f"{root}/{name}"]}, "touch": touch(face, place, (r, r, (top - foot) / 2), (top + foot) / 2),
                           "motion": motion("turn", face.at(place), into, {"step": CLICK})}
        for name, place, _ in keys:
            w, h = key_size(unit)
            yield {"id": f"{unit}.{name}", "avionics": True, "prims": {"moving": [f"{root}/{name}"]},
                   "touch": touch(face, place, (w / 2, h / 2, CAP / 2), CAP / 2), "motion": slide(place)}
        if unit == "guidance_panel":
            for name, place in WORDS:
                yield {"id": f"{unit}.{name}", "avionics": True, "touch": touch(face, place, (0.0095, 0.0032, CAP / 2), CAP / 2)}
            out = WHEEL_R - WHEEL_SUNK
            # Its front rolled down, towards the printed UP, counts as positive.
            yield {"id": f"{unit}.pitch_wheel", "avionics": True, "prims": {"moving": [f"{root}/pitch_wheel"]},
                   "touch": touch(face, WHEEL, (0.004, math.sqrt(WHEEL_R**2 - WHEEL_SUNK**2), out / 2), out / 2),
                   "motion": motion("turn", wheel(face)[0], [1.0, 0.0, 0.0], {"step": CLICK})}


def write():
    """Writes the file with one control on a line."""
    lines = ",\n".join("    " + json.dumps(entry) for entry in entries())
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write('{\n  "schema_version": 1,\n  "controls": [\n' + lines + "\n  ]\n}\n")


def keys_in_pixels():
    """The middle and the size of each key on its unit's picture, for the notes."""
    for unit, face, _, keys, _ in units():
        wide, high = PIXELS[(face.w, face.h)]
        words = [(name, place, (0.019, 0.0064)) for name, place in WORDS] if unit == "guidance_panel" else []
        for name, (u, v), (w, h) in [(name, place, key_size(unit)) for name, place, _ in keys] + words:
            if v < 1:
                yield unit, name, round(u * wide), round(v * high), round(w / face.w * wide), round(h / face.h * high)


if __name__ == "__main__":
    write()
