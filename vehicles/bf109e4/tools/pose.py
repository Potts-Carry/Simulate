"""Moves the exported parts as the simulator moves them (usd_aircraft/joints.rs), for overlays and checks.

`state` holds channel values by name, and flap_deg, left_aileron, right_aileron, elevator, rudder (radians),
phase, blade_deg, and press: the strokes in metres of the tailwheel, left and right struts.
"""
import math

import numpy as np
from pxr import Usd, UsdGeom

PARKED = {"gear_position_left": 1.0, "gear_position_right": 1.0, "press": (0.050, 0.060, 0.060)}
FLYING = {"gear_position_left": 0.0, "gear_position_right": 0.0}


def turn(axis, angle):
    """Rotation matrix for column vectors."""
    a = np.array(axis, float) / np.linalg.norm(axis)
    k = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    out = np.eye(4)
    out[:3, :3] = np.eye(3) + math.sin(angle) * k + (1 - math.cos(angle)) * k @ k
    return out


def move(v):
    """Translation matrix."""
    out = np.eye(4)
    out[:3, 3] = v
    return out


def own_motion(role, prim, state):
    """Motion a part has by its role."""
    x, pick = (1, 0, 0), lambda name: state.get(name, 0.0)
    if role in ("propeller_blades", "propeller_spinner"):
        spin = turn((0, 1, 0), -pick("phase"))
        return spin @ turn(x, math.radians(state.get("blade_deg", 24.0) - 24.0)) if role == "propeller_blades" else spin
    if role in ("flap_left", "flap_right"):
        return turn(x, math.radians(pick("flap_deg")))
    if role in ("aileron_left", "aileron_right", "elevator"):
        return turn(x, pick({"aileron_left": "left_aileron", "aileron_right": "right_aileron"}.get(role, role)))
    if role == "rudder":
        return turn(prim.GetAttribute("sim:hingeAxis").Get(), -pick("rudder"))
    leg = {"nose_wheel": 0, "nose_fork": 0, "wheel_left": 1, "brake_left": 1, "wheel_right": 2, "brake_right": 2}.get(role)
    return move((0, 0, state.get("press", (0, 0, 0))[leg])) if leg is not None else np.eye(4)


def load(path, state):
    """World vertices and triangles of every mesh in a pose, by prim path."""
    stage, cache, out = Usd.Stage.Open(str(path)), UsdGeom.XformCache(), {}
    for prim in stage.Traverse():
        if not prim.IsA(UsdGeom.Mesh):
            continue
        get = lambda name: prim.GetAttribute(name).Get()
        rest, joint, i = np.array(cache.GetLocalToWorldTransform(prim)).T, np.eye(4), 0
        while prim.HasAttribute(f"sim:control{i}:channel"):
            c = f"sim:control{i}:"
            value = state.get(get(c + "channel"), 1.0 if get(c + "channel").startswith("gear") else 0.0)
            go, axis, origin = (value - get(c + "rest")) * get(c + "perUnit"), np.array(get(c + "axis"), float), np.array(get(c + "origin"), float)
            joint = joint @ (move(axis * go) if get(c + "slides") else move(origin) @ turn(axis, go) @ move(-origin))
            i += 1
        m = rest @ joint @ own_motion(get("sim:partRole"), prim, state)
        points = np.array(get("points"), float)
        out[str(prim.GetPath())] = (points @ m[:3, :3].T + m[:3, 3], np.array(get("faceVertexIndices"), int).reshape(-1, 3))
    return out
