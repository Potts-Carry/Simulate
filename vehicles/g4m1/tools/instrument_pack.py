#!/usr/bin/env python3
"""Writes the instrument pack instruments/ijn-1941-bomber: dials, layout and manifest.

PROVENANCE.md in that folder is written by hand and gives the evidence for each dial. The layout
comes from stations.LIVE. Run this before vehicles/tools/syspack_rehash.py, which refreshes the
pins of the aircraft on this pack. Needs numpy only.
"""
import hashlib
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stations  # noqa: E402

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "instruments/ijn-1941-bomber"
CASE, FACE = 0.080, 0.0688  # Navy 80 mm case; the face's share of it is ASSUMED
NEEDLE = {"natural_frequency_rad_s": 12.0, "damping_ratio": 0.7}  # ASSUMED, as in the shared packs
AIR = "pitot_static.pitot_static"
# Printed scale, knots to degrees clockwise from twelve o'clock, read to about 2 degrees on the
# photograph of a preserved A6M5a panel that PROVENANCE.md names; past 360 is the second round.
KNOTS = {40: 208.4, 50: 223.2, 60: 240.9, 70: 261.6, 80: 284.5, 90: 309.4, 100: 337.5, 110: 362.7, 120: 393.1, 130: 421.4,
         140: 450.5, 150: 477.5, 160: 509.5, 200: 624.3, 250: 747.7, 300: 848.7}


def dial(reference, runs, numbers, legends=()):
    """A printed face: graduations as (first, last, step, major), numerals as {value: text}."""
    face = {"reference_deg": reference, "face_diameter_m": FACE, "graduations": [{"from": a, "to": b, "every": c, "major": m} for a, b, c, m in runs],
            "numerals": [{"value": v, "text": t} for v, t in numbers.items()], "luminous": True}
    if legends:
        face["legends"] = [{"text": t, "at": list(at), "size": size} for t, at, size in legends]
    return face


def scale(points, reference):
    """Scale points relative to the reference mark."""
    return [{"value": v, "angle_deg": round(a - reference, 2)} for v, a in points]


def instrument(key, name, source, kind, face=None, markings=()):
    """One instrument of the pack."""
    out = {"id": key, "name": name, "bezel": {"Custom": {"diameter_m": CASE}}, "source": source, "needle": NEEDLE, "kind": kind,
           "lettering": {"numerals": {"face": "us-ms33558"}}}
    if markings:
        out["markings"] = list(markings)
    if face:
        out["dial"] = face
    return out


def boost(engine, side):
    """Manifold pressure in centimetres of mercury about 760 mm; the pack's unit is inches absolute."""
    inches = lambda cm: round((76.0 + cm) / 2.54, 5)
    step = lambda cm: round(cm / 2.54, 6)
    face = dial(157.5, [(inches(-45), inches(25), step(1), False), (inches(-45), inches(25), step(5), True)],
                {inches(v): str(abs(v)) for v in (-40, -30, -20, -10, 0, 10, 20)}, [("-", (-0.22, -0.42), 0.16), ("+", (0.22, -0.42), 0.16)])
    kind = {"PressureGauge": {"units": "InchesOfMercury", "scale": scale([(inches(v), 4.5 * v) for v in (-45, 0, 25)], 157.5), "line_tau_s": 0.2}}
    return instrument(f"manifold_pressure_{engine}", f"Manifold pressure gauge, {side} engine, Navy Model 2 pattern, -45 to +25 cm of mercury about 760 mm",
                      f"engine[{engine}].manifold_pressure", kind, face, [{"Arc": {"from": inches(0), "to": inches(25), "colour": "Red"}}])


def tachometer(engine, side):
    """Engine speed in hundreds of rpm, two rounds."""
    face = dial(180, [(500, 2400, 100, False), (500, 2000, 500, True)], {v: str(v // 100) for v in (500, 1000, 1500, 2000)})
    kind = {"Tachometer": {"units": "RevolutionsPerMinute", "scale": scale([(v, 90 + 0.18 * v) for v in (500, 1500, 2500, 3500)], 180), "drag_cup_tau_s": 0.3}}
    return instrument(f"tachometer_{engine}", f"Tachometer, {side} engine, 500 to 3,500 rpm in two rounds", f"engine[{engine}].rpm", kind, face)


def instruments():
    """Every instrument of the panel that the simulator drives."""
    direct = lambda what: {"Direct": {"instrument": what}}
    climb = {"VerticalSpeed": {"units": "MetresPerSecond", "scale": scale([(v, 270 + 18 * v) for v in (-10, 0, 10)], 90), "leak_tau_s": 4.0}}
    height = {"Altimeter": {"units": "Metres", "kollsman": {"units": "InchesOfMercury", "min": 28.1, "max": 31.0}, "aneroid_tau_s": 0.3, "range": [-300.0, 10000.0]}}
    return [
        instrument("airspeed", "Airspeed indicator, Navy Model 3 pattern, 40 to 300 kt in two rounds", AIR, {"Airspeed": {"units": "Knots", "scale": scale(KNOTS.items(), 208.4)}},
                   dial(208.4, [(40, 160, 2, False), (40, 160, 10, True)], {v: str(v // 10) for v in range(40, 161, 20)})),
        instrument("altimeter", "Altimeter in metres, stand-in face with three hands", AIR, height),
        instrument("rate_of_climb", "Rate of climb indicator, 10 m/s up and down", AIR, climb, dial(90, [(-10, 10, 1, False), (-10, 10, 5, True)], {0: "0", 5: "5", -5: "5", 10: "10"})),
        boost(0, "left"), boost(1, "right"), tachometer(0, "left"), tachometer(1, "right"),
        instrument("gyro_horizon", "Artificial horizon", "system.attitude", direct("GyroHorizon")),
        instrument("turn_and_bank", "Turn and bank indicator", "system.turn", direct("TurnAndBank")),
        instrument("magnetic_compass", "Magnetic compass", "system.magnetic_heading", direct("MagneticCompass")),
        instrument("clock", "Aircraft clock", "system.clock", direct("Clock"))]


def main():
    """Writes the documents with LF line endings, then the manifest."""
    def put(name, doc):
        (OUT / name).write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")

    x0, z0 = stations.LIVE["airspeed"][1:]
    layout = [{"slot": slot, "instrument": key, "offset_m": [round(x - x0, 4), round(z - z0, 4)]} for slot, (key, x, z) in stations.LIVE.items()]
    face = json.loads((ROOT / "typefaces/us-ms33558/syspack.json").read_text(encoding="utf-8"))
    digest = hashlib.sha256((ROOT / "typefaces/us-ms33558/syspack.json").read_bytes()).hexdigest()
    put("instruments.json", {"instruments": instruments(), "layout": layout, "typefaces": [{"id": face["id"], "version": face["version"], "manifest_sha256": digest}]})
    assets = {}
    for name in ("PROVENANCE.md", "instruments.json"):
        data = (OUT / name).read_bytes()
        assets[name] = {"sha256": hashlib.sha256(data).hexdigest(), "size_bytes": len(data)}
    put("syspack.json", {
        "schema_version": 3, "id": "ijn-1941-bomber", "name": "Imperial Japanese Navy attack bomber panel, 1941 to 1943 (G4M1)", "version": "0.1.0", "kind": "InstrumentPack", "assets": assets,
        "components": [{"key": "panel", "name": "Instrument cases on the panel plane", "parent": None, "translation_m": [0.0] * 3, "rotation_xyzw": [0.0, 0.0, 0.0, 1.0],
                        "dry_mass_kg": 5.0, "dry_inertia_body": [[0.0] * 3 for _ in range(3)], "initial_fluid_mass_kg": 0.0, "initial_payload_mass_kg": 0.0,
                        "attached": True, "thermal_capacity_j_k": 0.0, "nominal_power_w": 0.0}],
        "dynamics": "None", "devices": []})


if __name__ == "__main__":
    main()
