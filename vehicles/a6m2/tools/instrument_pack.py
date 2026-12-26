#!/usr/bin/env python3
"""Writes the shared pack instruments/ijn-1941-fighter: dials, layout and manifest.

Hole positions and scale angles come from design/cockpit_panel.json, which says how each was measured.
Run it before package.py, because the aircraft pins this pack by digest.
"""
import hashlib
import json
import math
import os

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
OUT = os.path.join(ROOT, "..", "..", "instruments", "ijn-1941-fighter")
PANEL = json.load(open(os.path.join(ROOT, "design", "cockpit_panel.json"), encoding="utf-8"))
UNIT = PANEL["scale"]["metres_per_unit"]
LARGE, SMALL = PANEL["scale"]["large_case_m"], PANEL["scale"]["small_case_m"]
FACE = PANEL["scale"]["face_share_of_case"]
PSI = 14.2233  # one kgf per square centimetre in psi
NEEDLE = {"natural_frequency_rad_s": 12.0, "damping_ratio": 0.7}  # ASSUMED, as in the shared packs

# A dial without a legend of its own gets the simulator's English words and units, so each has a dot that the needle's hub hides.
BLANK = [{"text": ".", "at": [0.0, 0.0], "size": 0.05}]


def measured(name):
    """Scale angles read from a photograph: dial value to degrees clockwise from twelve o'clock."""
    table = PANEL["scale_angles"][name]["degrees"]
    if not table:
        raise SystemExit(f"{name}: scale angles have not been measured")
    return sorted((float(v), a) for v, a in table.items())


def points(pairs, reference, convert=lambda v: v):
    """Scale points relative to the reference mark, in rising dial value."""
    return sorted(({"value": round(convert(v), 5), "angle_deg": round(a - reference, 2)} for v, a in pairs), key=lambda p: p["value"])


def runs(*rows, convert=lambda v: v):
    """Graduations as (first, last, step, major)."""
    return [{"from": convert(a), "to": convert(b), "every": convert(c) - convert(0), "major": m} for a, b, c, m in rows]


def numerals(values, text=str, convert=lambda v: v):
    """Printed numbers."""
    return [{"value": round(convert(v), 5), "text": text(v)} for v in values]


def dial(reference, graduations, numbers, case, **more):
    """The printed face."""
    return {"reference_deg": reference, "face_diameter_m": round(case * FACE, 5), "graduations": graduations, "numerals": numbers, "luminous": True, "legends": BLANK, **more}


def instrument(key, name, case, source, kind, face=None, markings=(), pointers=()):
    """One instrument of the pack."""
    out = {"id": key, "name": name, "bezel": {"Custom": {"diameter_m": case}}, "source": source, "needle": NEEDLE, "kind": kind, "lettering": {"numerals": {"face": "us-ms33558"}}}
    if markings:
        out["markings"] = list(markings)
    if face:
        out["dial"] = face
    if pointers:
        out["pointers"] = list(pointers)
    return out


def altimeter():
    """The altimeter: 0 to 4 km clockwise from the bottom, the second round 6 to 8 inside, one hand that turns once in 5 km."""
    angles = PANEL["scale_angles"]["altimeter"]
    turn, zero, hand = angles["degrees_per_km"], angles["zero_deg"], angles["hand"]
    place = lambda km, r: [round(r * math.sin(math.radians(zero + turn * km)), 4), round(-r * math.cos(math.radians(zero + turn * km)), 4)]
    # The subscale and the lag are ASSUMED; the subscale only satisfies the schema, because artwork() takes its window away.
    return instrument("altimeter", "Altimeter, one hand, 5 km to the turn", LARGE, "pitot_static.pitot_static",
                      {"Altimeter": {"units": "Metres", "kollsman": {"units": "Hectopascals", "min": 950.0, "max": 1050.0}, "aneroid_tau_s": 0.3, "range": [-500.0, 10000.0]}},
                      dial(zero, runs((0, 4900, 100, False), (0, 4500, 500, True)), numerals(range(0, 5000, 1000), lambda v: str(v // 1000)), LARGE,
                           legends=[{"text": str(km), "at": place(km, 0.36), "size": 0.10} for km in (6, 7, 8)],
                           pointers=[{"shape": "Baton", "length": hand["length"], "width": hand["width"]}]))


def artwork():
    """What the pack's schema cannot say: the altimeter has one hand, and where its scale is printed."""
    metres_per_turn = 360_000 / PANEL["scale_angles"]["altimeter"]["degrees_per_km"]
    return {"profiles": [{"slots": ["altimeter"], "single_hand": metres_per_turn, "rings": [{"numerals": [0.66, 0.20], "ticks": [[0.88, 0.94, 0.012], [0.82, 0.94, 0.024]]}]}]}


def instruments():
    """Every instrument of the panel."""
    knots = measured("airspeed")
    zero = knots[0][1]
    absolute = lambda cm: (76.0 + cm) / 2.54
    boost = [(v, 4.5 * v) for v in (-45, 0, 25)]
    oil, warm = measured("oil_pressure"), measured("oil_temperature")
    kg = lambda v: v * PSI
    gauge = lambda pairs, ref, tau: {"PressureGauge": {"units": "PoundsPerSquareInch", "scale": points(pairs, ref, kg), "line_tau_s": tau}}
    rings = PANEL["scale_angles"]["pressure_pair_rings"]
    # The fuel hand turns anticlockwise, which the shared gauges cannot do, so its side is printed without a hand.
    spot = lambda a: [round(rings["centres"][1][0] + 0.50 * math.sin(math.radians(a)), 4), round(rings["centres"][1][1] - 0.50 * math.cos(math.radians(a)), 4)]
    fuel_print = [{"text": str(round(v * 10)), "at": spot(a), "size": 0.13} for v, a in measured("fuel_pressure") if v]
    direct = lambda what: {"Direct": {"instrument": what}}
    return [
        instrument("airspeed", "Airspeed indicator, Navy Model 3 pattern (Tanaka), 40 to 300 kt in two rounds", LARGE, "pitot_static.pitot_static",
                   {"Airspeed": {"units": "Knots", "scale": points(knots, zero)}},
                   dial(zero, runs((40, 160, 2, False), (40, 160, 10, True)), numerals((40, 60, 80, 100, 120, 140, 160), lambda v: str(v // 10)), LARGE)),
        altimeter(),
        instrument("rate_of_climb", "Rate of climb indicator, 10 m/s up and down", LARGE, "pitot_static.pitot_static",
                   {"VerticalSpeed": {"units": "MetresPerSecond", "scale": points([(v, 270 + 18 * v) for v in (-10, 0, 10)], 90), "leak_tau_s": 4.0}},
                   dial(90, runs((-10, 10, 1, False), (-10, 10, 5, True)), [{"value": 0, "text": "0"}, {"value": 5, "text": "5"}, {"value": -5, "text": "5"}, {"value": 10, "text": "10"}], LARGE)),
        instrument("manifold_pressure", "Manifold pressure gauge, Navy Model 2 pattern (Tanaka), -45 to +25 cm of mercury about 760 mm", LARGE, "engine[0].manifold_pressure",
                   {"PressureGauge": {"units": "InchesOfMercury", "scale": points(boost, 157.5, absolute), "line_tau_s": 0.2}},
                   dial(157.5, [{"from": round(absolute(a), 5), "to": round(absolute(25), 5), "every": round(c / 2.54, 6), "major": m} for a, c, m in ((-45, 1, False), (-45, 5, True))],
                        [{"value": round(absolute(v), 5), "text": str(abs(v))} for v in (-40, -30, -20, -10, 0, 10, 20)], LARGE,
                        legends=[{"text": "-", "at": [-0.22, -0.42], "size": 0.16}, {"text": "+", "at": [0.22, -0.42], "size": 0.16}]),
                   markings=[{"Arc": {"from": round(absolute(0), 5), "to": round(absolute(25), 5), "colour": "Red"}}]),
        instrument("tachometer", "Tachometer, 500 to 3,500 rpm in two rounds", LARGE, "engine[0].rpm",
                   {"Tachometer": {"units": "RevolutionsPerMinute", "scale": points([(v, 90 + 0.18 * v) for v in (500, 1500, 2500, 3500)], 180), "drag_cup_tau_s": 0.3}},
                   dial(180, runs((500, 2400, 100, False), (500, 2000, 500, True)), numerals((500, 1000, 1500, 2000), lambda v: str(v // 100)), LARGE)),
        instrument("pressure_pair", "Double pressure gauge: 0 to 10 on the left and 0 to 0.5 on the right, oil pressure in kgf/cm2 on the left, fuel pressure print on the right", SMALL, "engine[0].oil_pressure",
                   gauge(oil, 0, 0.2), dial(0, runs((0, 10, 1, False), (0, 10, 5, True), convert=kg), numerals((0, 5, 10), convert=kg), SMALL, ring_centre=rings["centres"][0], ring_radius=rings["radius"], legends=fuel_print)),
        instrument("oil_temperature", "Oil temperature gauge, 30 to 110 C", SMALL, "engine[0].oil_temperature",
                   {"Thermometer": {"units": "DegreesCelsius", "scale": points(warm, 0), "bulb_tau_s": 4.0}},
                   dial(0, runs((30, 110, 5, False), (30, 110, 10, True)), numerals((40, 60, 80, 100, 110)), SMALL)),
        instrument("gyro_horizon", "Artificial horizon", LARGE, "system.attitude", direct("GyroHorizon")),
        instrument("turn_and_bank", "Turn and bank indicator", LARGE, "system.turn", direct("TurnAndBank")),
        instrument("magnetic_compass", "Liquid compass with a course ring", LARGE, "system.magnetic_heading", direct("MagneticCompass")),
        instrument("clock", "Aircraft clock in a spring mount", SMALL, "system.clock", direct("Clock"))]


def main():
    """Writes the documents with LF line endings, then the manifest."""
    os.makedirs(OUT, exist_ok=True)
    layout = [{"slot": row["slot"], "instrument": row["instrument"], "offset_m": [round(row["at_units"][0] * UNIT, 5), round(row["at_units"][1] * UNIT, 5)]}
              for row in PANEL["holes"] if row.get("instrument")]

    def put(name, doc):
        with open(os.path.join(OUT, name), "w", encoding="utf-8", newline="\n") as f:
            f.write(json.dumps(doc, indent=2, ensure_ascii=False) + "\n")

    put("instruments.json", {"instruments": instruments(), "layout": layout, "typefaces": [
        {"id": "us-ms33558", "version": "1.0.0", "manifest_sha256": "a9e09a16e6e8b46834b8bc68a2b592a42235a80cee2e39d99d4247df2015e15f"}]})  # stand-in lettering: no Japanese instrument face is available
    put("artwork.json", artwork())
    assets = {}
    for name in ("PROVENANCE.md", "artwork.json", "instruments.json"):
        data = open(os.path.join(OUT, name), "rb").read()
        assets[name] = {"sha256": hashlib.sha256(data).hexdigest(), "size_bytes": len(data)}
    put("syspack.json", {
        "schema_version": 3, "id": "ijn-1941-fighter", "name": "Imperial Japanese Navy carrier fighter panel, 1941 to 1943 (A6M)", "version": "0.1.0",
        "kind": "InstrumentPack", "assets": assets,
        "components": [{"key": "panel", "name": "Instrument cases on the panel plane", "parent": None, "translation_m": [0.0, 0.0, 0.0], "rotation_xyzw": [0.0, 0.0, 0.0, 1.0],
                        "dry_mass_kg": 4.0, "dry_inertia_body": [[0.0] * 3 for _ in range(3)], "initial_fluid_mass_kg": 0.0, "initial_payload_mass_kg": 0.0,
                        "attached": True, "thermal_capacity_j_k": 0.0, "nominal_power_w": 0.0}],
        "dynamics": "None", "devices": []})
    print("instrument pack written")


if __name__ == "__main__":
    main()
