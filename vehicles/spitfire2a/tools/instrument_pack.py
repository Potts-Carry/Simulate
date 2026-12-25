"""Writes the shared pack instruments/raf-1940-fighter: dials, layout and manifest.

Hole positions and scale angles come from design/cockpit_panel.json, which says how each was measured.
Run it before package.py, because the aircraft pins this pack by digest.
"""
import hashlib
import json
import math
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT.parents[1] / "instruments" / "raf-1940-fighter"
PANEL = json.loads((ROOT / "design" / "cockpit_panel.json").read_text(encoding="utf-8"))
SCALE, ANGLES = PANEL["scale"], PANEL["scale_angles"]
CASE = {row["instrument"]: row["case_m"] for row in PANEL["holes"] if "instrument" in row}
FACE = 0.84  # visible share of a case, from the rings in k02
PSI, AIR = 6.894757, 101.325  # kPa; boost is counted from the standard atmosphere
GALLON = 1.20095  # US gallons in an imperial one
NEEDLE = {"natural_frequency_rad_s": 12.0, "damping_ratio": 0.7}  # ASSUMED, as in the shared packs
LUME = [226, 214, 176]  # aged luminous paint of x02


def offset(px):
    """Metres right of the middle and above it on the panel plane."""
    return [round((px[0] - SCALE["centre_px"][0]) * SCALE["metres_per_px"], 5), round((SCALE["centre_px"][1] - px[1]) * SCALE["metres_per_px"], 5)]


def pairs(name):
    """Scale of a dial as (value, degrees clockwise from twelve o'clock)."""
    return sorted((float(v), a) for v, a in ANGLES[name].items() if v != "source")


def points(name, convert=float):
    """Scale points relative to the first mark."""
    table = pairs(name)
    while len(table) > 16:  # the gauge holds 16 points: drop the one its neighbours replace best
        off = lambda k: abs(table[k - 1][1] + (table[k + 1][1] - table[k - 1][1]) * (table[k][0] - table[k - 1][0]) / (table[k + 1][0] - table[k - 1][0]) - table[k][1])
        table.pop(min(range(1, len(table) - 1), key=off))
    return [{"value": round(convert(v), 5), "angle_deg": round(a - table[0][1], 2)} for v, a in table]


def dial(key, name, minor, major, numbers, words, convert=float, text=lambda v: f"{v:g}"):
    """The printed face with its marks, numbers and words."""
    table = pairs(name)
    ends = {"from": round(convert(table[0][0]), 5), "to": round(convert(table[-1][0]), 5)}
    return {"reference_deg": table[0][1], "face_diameter_m": round(CASE[key] * FACE, 5),
            "graduations": [{**ends, "every": round(convert(step) - convert(0), 6), "major": big} for step, big in ((minor, False), (major, True))],
            "numerals": [{"value": round(convert(v), 5), "text": text(v)} for v in numbers], "luminous": True,
            "legends": [{"text": word, "at": [0.0, at], "size": size} for word, at, size in words]}


def instrument(key, name, source, kind, face=None, markings=()):
    """One instrument of the pack."""
    out = {"id": key, "name": name, "bezel": {"Custom": {"diameter_m": CASE[key]}}, "source": source, "needle": NEEDLE, "kind": kind,
           "lettering": {"numerals": {"face": "us-ms33558"}}}
    if markings:
        out["markings"] = list(markings)
    if face:
        out["dial"] = face
    return out


def instruments():
    """Every instrument of the panel that the simulator can drive."""
    direct = lambda what: {"Direct": {"instrument": what}}
    boost, gallon, feet = (lambda v: AIR + v * PSI), (lambda v: v * GALLON), (lambda v: v * 1000.0)
    heat = lambda name: {"Thermometer": {"units": "DegreesCelsius", "scale": points(name), "bulb_tau_s": 4.0}}
    climb = {"VerticalSpeed": {"units": "FeetPerMinute", "leak_tau_s": 7.0, "scale": [{"value": feet(v), "angle_deg": a} for v, a in pairs("climb_1000_fpm")]}}
    climb_face = dial("rate_of_climb", "climb_1000_fpm", 0.5, 1, range(-4, 5), (("CLIMB", -0.2, 0.14),), feet, lambda v: str(abs(v)))
    height = {"reference_deg": 0.0, "face_diameter_m": round(CASE["altimeter"] * FACE, 5), "luminous": True,
              "graduations": [{"from": 0, "to": 980, "every": 20, "major": False}, {"from": 0, "to": 900, "every": 100, "major": True}],
              "numerals": [{"value": 100 * v, "text": str(v)} for v in range(10) if v != 5], "legends": [{"text": "ALT", "at": [0.0, 0.30], "size": 0.15}]}
    return [
        instrument("airspeed", "Air speed indicator, 60 to 480 mph on two turns", "pitot_static.pitot_static", {"Airspeed": {"units": "MilesPerHour", "scale": points("airspeed_mph")}},
                   dial("airspeed", "airspeed_mph", 10, 20, (60, 80, 100, 120, 140, 160, 180, 200, 220, 240, 260, 280, 320, 360, 400, 440, 480), (("AIR", -0.22, 0.13), ("MPH", 0.24, 0.13)),
                        text=lambda v: str(v // 10))),
        instrument("altimeter", "Sensitive altimeter with three hands, 0 to 35,000 ft", "pitot_static.pitot_static",
                   {"Altimeter": {"units": "Feet", "kollsman": {"units": "Hectopascals", "min": 900.0, "max": 1050.0}, "aneroid_tau_s": 0.3, "range": [-1000.0, 35000.0]}}, height),
        instrument("rate_of_climb", "Rate of climb indicator, 4,000 ft/min up and down", "pitot_static.pitot_static", climb, {**climb_face, "reference_deg": -90.0}),
        instrument("tachometer", "Engine speed indicator, 1,800 to 4,000 rpm", "engine[0].rpm", {"Tachometer": {"units": "RevolutionsPerMinute", "scale": points("tachometer_rpm"), "drag_cup_tau_s": 0.3}},
                   dial("tachometer", "tachometer_rpm", 50, 200, range(1800, 4001, 200), (("RPM", -0.24, 0.13),), text=lambda v: str(v // 100))),
        instrument("boost", "Boost gauge, 8 lb/sq in below to 16 above the standard atmosphere", "engine[0].manifold_pressure",
                   {"PressureGauge": {"units": "Kilopascals", "scale": points("boost_psi", boost), "line_tau_s": 0.2}},
                   dial("boost", "boost_psi", 1, 4, (-8, -4, 0, 4, 8, 12, 16), (("BOOST", -0.24, 0.15), ("LB/SQ IN", 0.30, 0.11)), boost, lambda v: str(abs(v)))),
        instrument("oil_temperature", "Oil inlet temperature gauge", "engine[0].oil_temperature", heat("oil_c"),
                   dial("oil_temperature", "oil_c", 10, 20, (0, 20, 40, 60, 80, 100), (("OIL", -0.25, 0.17), ("TEMP", 0.28, 0.17)))),
        instrument("radiator_temperature", "Radiator outlet temperature gauge", "engine[0].coolant_temperature", heat("radiator_c"),
                   dial("radiator_temperature", "radiator_c", 10, 20, (40, 60, 80, 100, 120, 140), (("RAD", -0.25, 0.17), ("TEMP", 0.28, 0.17)))),
        instrument("fuel_contents", "Fuel contents gauge of the lower tank, 0 to 37 gallons", "system.fuel.front_right",
                   {"FuelQuantity": {"units": "UsGallons", "scale": points("fuel_gallons", gallon), "transmitter_tau_s": 4.0}},
                   dial("fuel_contents", "fuel_gallons", 5, 10, (0, 10, 20, 30, 37), (("GALLONS", 0.12, 0.14), ("FUEL", 0.34, 0.14)), gallon)),
        instrument("gyro_horizon", "Artificial horizon", "system.attitude", direct("GyroHorizon")),
        instrument("directional_gyro", "Direction indicator", "system.heading", direct("DirectionalGyro")),
        instrument("turn_and_bank", "Turning indicator", "system.turn", direct("TurnAndBank")),
        instrument("magnetic_compass", "Compass on its bracket under the panel", "system.magnetic_heading", direct("MagneticCompass")),
        instrument("clock", "Clock", "system.clock", direct("Clock"))]


def printed(arcs, labels):
    """A printed face without a mechanism."""
    turn = lambda angle, r: [round(r * math.sin(math.radians(angle)), 4), round(-r * math.cos(math.radians(angle)), 4)]
    return {"paper": [16, 16, 16], "ink": LUME,
            "arcs": [{"centre": list(centre), "radius": radius, "degrees": list(span), "steps": steps, "major_every": major, "lengths": [0.07, 0.13], "widths": [0.014, 0.026]} for centre, radius, span, steps, major in arcs],
            "labels": [{"at": turn(*at) if isinstance(at, tuple) else at, "height": size, "text": text} for text, at, size in labels]}


def artwork():
    """Faces of the gauges that the simulator has no reading for."""
    return {"fixed": {
        "trim_face": printed([((0.0, 0.0), 0.9, (45.0, 135.0), 10, 5)], [("NOSE UP", [0.0, -0.55], 0.17), ("NOSE DOWN", [0.0, 0.55], 0.17)]),
        "brake_face": printed([((0.0, 0.0), 0.92, (270.0, 450.0), 15, 5), ((0.0, 0.0), 0.92, (110.0, 170.0), 6, 3), ((0.0, 0.0), 0.92, (190.0, 250.0), 6, 3)],
                              [("SUPPLY", [0.0, -0.45], 0.14), ("BRAKES", [0.0, -0.16], 0.16)]),
        "oxygen_flow_face": printed([((0.0, 0.0), 0.9, (230.0, 490.0), 12, 3)], [("OXYGEN", [0.0, 0.5], 0.18)]),
        "oxygen_supply_face": printed([((0.0, 0.0), 0.9, (230.0, 490.0), 8, 4)], [("SUPPLY", [0.0, 0.5], 0.18)])}}


def main():
    """Writes the documents with LF line endings, then the manifest."""
    CASE["magnetic_compass"] = 0.110

    def put(name, doc):
        (OUT / name).write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")

    layout = [{"slot": row["slot"], "instrument": row["instrument"], "offset_m": offset(row["at_px"])} for row in PANEL["holes"] if "instrument" in row]
    layout.append({"slot": "compass", "instrument": "magnetic_compass", "offset_m": [0.0, -0.23]})
    put("instruments.json", {"instruments": instruments(), "layout": layout, "typefaces": [
        {"id": "us-ms33558", "version": "1.0.0", "manifest_sha256": "a9e09a16e6e8b46834b8bc68a2b592a42235a80cee2e39d99d4247df2015e15f"}]})  # stand-in: no Air Ministry face is shipped
    put("artwork.json", artwork())
    assets = {}
    for name in ("PROVENANCE.md", "artwork.json", "instruments.json"):
        data = (OUT / name).read_bytes()
        assets[name] = {"sha256": hashlib.sha256(data).hexdigest(), "size_bytes": len(data)}
    put("syspack.json", {
        "schema_version": 3, "id": "raf-1940-fighter", "name": "RAF fighter panel, 1940 (Spitfire Mk IIa)", "version": "0.1.0", "kind": "InstrumentPack", "assets": assets,
        "components": [{"key": "panel", "name": "Instrument cases on the panel plane", "parent": None, "translation_m": [0.0, 0.0, 0.0], "rotation_xyzw": [0.0, 0.0, 0.0, 1.0],
                        "dry_mass_kg": 4.0, "dry_inertia_body": [[0.0] * 3 for _ in range(3)], "initial_fluid_mass_kg": 0.0, "initial_payload_mass_kg": 0.0,
                        "attached": True, "thermal_capacity_j_k": 0.0, "nominal_power_w": 0.0}],
        "dynamics": "None", "devices": []})
    print("instrument pack written")


if __name__ == "__main__":
    main()
