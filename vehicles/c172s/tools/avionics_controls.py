# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = ["numpy==2.5.5", "usd-core==26.11"]
# ///
"""Place the keys and knobs of N642SP's avionics in `cockpit/controls.json`.

A set of avionics names its controls and reads them. The tables here say which part of the panel
each one is. Where it stands, how large it is and which way it faces is measured on that part of
the model as `build_detail.py` wrote it. With --check nothing is written, and a file that does not
belong to the model is an error.
"""

import argparse
import json
import math
import sys
from pathlib import Path

import numpy as np
from pxr import Usd, UsdGeom

VEHICLE = Path(__file__).resolve().parents[1]
MODEL, OUTPUT = VEHICLE / "usd/n642sp_panel.usdc", VEHICLE / "cockpit/controls.json"
AVIONICS = "/C172/Cabin/InstrumentPanel/Avionics/"
CLICK = round(math.tau / 24, 6)  # Turn of a knob by one click, assumed.
PUSH = .001  # Travel of a key or of a pushed knob in metres, assumed.
FACE = -.010  # The front of a bezel, in the frame of its unit.

# Name of a knob, its part, and whether it is pushed as well.
KNOBS = {
    "MainDisplay": [
        ("left_large", "KnobLeft/Outer", None), ("left_small", "KnobLeft/Inner", "left_push"),
        ("pages_large", "KnobRight/Outer", None), ("pages_small", "KnobRight/Inner", "pages_push"),
    ],
    "ModeController": [
        ("heading", "HeadingKnob", "heading_push"),
        ("selected_altitude", "AltitudeKnob", "selected_altitude_push"),
    ],
}
KEYS = {
    "MainDisplay": [
        ("nearest", "Nearest"), ("direct_to", "DirectTo"), ("menu", "Menu"), ("back", "Back"),
    ],
    "ModeController": [
        ("approach_mode", "Approach"), ("nav_mode", "Navigation"), ("heading_mode", "Heading"),
        ("track_mode", "Track"), ("autopilot", "Autopilot"), ("level", "Level"),
        ("director", "FlightDirector"), ("yaw_damper", "YawDamper"),
        ("airspeed_mode", "Airspeed"), ("vertical_nav_mode", "VerticalNavigation"),
        ("vertical_speed_mode", "VerticalSpeed"), ("altitude_mode", "Altitude"),
    ],
}


def short(values):
    """Numbers short enough to read, without a negative zero."""
    return [round(float(v), 6) + 0. for v in values]


class Part:
    """A part of the panel: its place in the aircraft and its extent about that."""

    def __init__(self, stage, path):
        self.path = AVIONICS + path
        mesh = UsdGeom.Mesh(stage.GetPrimAtPath(self.path))
        if not mesh:
            raise ValueError(f"{self.path} is not a part of the model")
        to_model = np.array(UsdGeom.XformCache().GetLocalToWorldTransform(mesh.GetPrim()))
        self.axes, self.origin = to_model[:3, :3], to_model[3, :3]
        points = np.array(mesh.GetPointsAttr().Get(), dtype=float)
        self.low, self.high = points.min(axis=0), points.max(axis=0)

    def into(self):
        """The direction into the panel, about which a turn is clockwise for the crew."""
        return self.axes[1]

    def touch(self):
        """The box a hand finds: right, up and out of the panel."""
        right, into, up = self.axes
        middle, half = (self.low + self.high) / 2, (self.high - self.low) / 2
        return [{"centre": short(self.origin + middle @ self.axes),
                 "axes": [short(right), short(up), short(-into)],
                 "half": short(half[[0, 2, 1]])}]

    def motion(self, kind, axis, travel):
        return [{"type": kind, "origin": short(self.origin), "axis": short(axis), "travel": travel}]

    def pressed(self):
        return self.motion("slide", self.into(), {"out": 0., "in": PUSH})


def lower_case(unit):
    """The name of a unit for the avionics: `MainDisplay` is `main_display`."""
    return "".join("_" + c.lower() if c.isupper() else c for c in unit).lstrip("_")


def pitch_wheel(stage):
    """The front of the wheel rolled up, towards the printed DN, counts as positive."""
    wheel = Part(stage, "ModeController/PitchWheel")
    motion = wheel.motion("turn", -wheel.axes[0], {"step": CLICK})
    # A hand finds no more of it than stands out of the bezel.
    unit = Part(stage, "ModeController/Bezel")
    behind = (wheel.origin - unit.origin) @ unit.into() - FACE
    chord = math.sqrt(wheel.high[2] ** 2 - behind ** 2)
    wheel.low[2], wheel.high[2], wheel.high[1] = -chord, chord, -behind
    return {"id": "mode_controller.nose_wheel", "avionics": True, "prims": {"moving": [wheel.path]},
            "touch": wheel.touch(), "motion": motion}


def entries(stage):
    for unit, knobs in KNOBS.items():
        name = lower_case(unit)
        for turned, path, pushed in knobs:
            part = Part(stage, f"{unit}/{path}")
            entry = {"id": f"{name}.{turned}", "avionics": True}
            if pushed:
                push = f"{name}.{pushed}"
                yield {"id": push, "avionics": True, "motion": part.pressed()}
                entry |= {"push": push, "carried_by": [push]}
            yield entry | {"prims": {"moving": [part.path]}, "touch": part.touch(),
                           "motion": part.motion("turn", part.into(), {"step": CLICK})}
        for key, path in KEYS[unit]:
            part = Part(stage, f"{unit}/Keys/{path}")
            yield {"id": f"{name}.{key}", "avionics": True, "prims": {"moving": [part.path]},
                   "touch": part.touch(), "motion": part.pressed()}
    yield pitch_wheel(stage)


def document(model):
    """The file, with one control on a line."""
    lines = ",\n".join("    " + json.dumps(entry) for entry in entries(Usd.Stage.Open(str(model))))
    return '{\n  "schema_version": 1,\n  "controls": [\n' + lines + "\n  ]\n}\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="Change nothing, fail if the file is not of the model")
    text = document(MODEL)
    if parser.parse_args().check:
        if not OUTPUT.exists() or OUTPUT.read_text(encoding="utf-8") != text:
            sys.exit(f"{OUTPUT} does not belong to {MODEL}")
    else:
        OUTPUT.parent.mkdir(exist_ok=True)
        OUTPUT.write_text(text, encoding="utf-8", newline="\n")
