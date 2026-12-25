"""Writes the shared pack instruments/luftwaffe-1940-fighter: dials, layout and manifest.

Hole positions and scale angles come from design/cockpit_panel.json, which says how each was measured.
Run it before package.py, because the aircraft pins this pack by digest.
"""
import hashlib
import json
import math
import pathlib

ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT.parents[1] / "instruments" / "luftwaffe-1940-fighter"
PANEL = json.loads((ROOT / "design" / "cockpit_panel.json").read_text(encoding="utf-8"))
SCALE, ANGLES = PANEL["scale"], PANEL["scale_angles"]
LARGE, SMALL, CLOCK, FACE = SCALE["large_case_m"], SCALE["small_case_m"], SCALE["clock_case_m"], SCALE["face_share_of_case"]
KPA = 98.0665  # one kgf per square centimetre, which the German dials call one ata
GALLON = 3.785411784  # litres
NEEDLE = {"natural_frequency_rad_s": 12.0, "damping_ratio": 0.7}  # ASSUMED, as in the shared packs
# A dial without a legend of its own gets the simulator's English words and units; this dot lies under the needle's hub.
BLANK = [{"text": ".", "at": [0.0, 0.0], "size": 0.05}]


def pairs(name):
    """Scale of a dial as (value, degrees clockwise from twelve o'clock)."""
    return sorted((float(v), a) for v, a in ANGLES[name].items() if v != "note")


def points(name, convert=float):
    """Scale points relative to the first mark."""
    table = pairs(name)
    return [{"value": round(convert(v), 5), "angle_deg": round(a - table[0][1], 2)} for v, a in table]


def dial(name, minor, major, numbers, case, convert=float, text=lambda v: f"{v:g}", **more):
    """The printed face with its marks and numbers."""
    table = pairs(name)
    ends = {"from": round(convert(table[0][0]), 5), "to": round(convert(table[-1][0]), 5)}
    return {"reference_deg": table[0][1], "face_diameter_m": round(case * FACE, 5),
            "graduations": [{**ends, "every": round(convert(step) - convert(0), 6), "major": big} for step, big in ((minor, False), (major, True))],
            "numerals": [{"value": round(convert(v), 5), "text": text(v)} for v in numbers], "luminous": True, "legends": BLANK, **more}


def instrument(key, name, case, source, kind, face=None, markings=()):
    """One instrument of the pack."""
    out = {"id": key, "name": name, "bezel": {"Custom": {"diameter_m": case}}, "source": source, "needle": NEEDLE, "kind": kind,
           "lettering": {"numerals": {"face": "us-ms33558"}}}
    if markings:
        out["markings"] = list(markings)
    if face:
        out["dial"] = face
    return out


def spot(angle, radius):
    """Place of a printed word on a face, x right and y down."""
    return [round(radius * math.sin(math.radians(angle)), 4), round(-radius * math.cos(math.radians(angle)), 4)]


def altimeter():
    """The altimeter: tenths of a kilometre clockwise from the bottom, and one hand that turns once in a kilometre."""
    angles, hand = ANGLES["altimeter"], ANGLES["altimeter"]["hand"]
    face = {"reference_deg": angles["zero_deg"], "face_diameter_m": round(LARGE * FACE, 5),
            "graduations": [{"from": 0, "to": 990, "every": 10, "major": False}, {"from": 0, "to": 900, "every": 100, "major": True}],
            # 0.5 gives way to the pressure window and 0 to the window of the whole kilometres
            "numerals": [{"value": v, "text": f"0.{v // 100}"} for v in range(100, 1000, 100) if v != 500], "luminous": True,
            "legends": [{"text": "KM", "at": [0.0, 0.36], "size": 0.16}], "pointers": [{"shape": "Baton", **hand}]}
    # The lag is ASSUMED. The subscale satisfies the schema; artwork() takes its window away.
    return instrument("altimeter", "Altimeter Fl 22320, fine hand, 1 km to the turn", LARGE, "pitot_static.pitot_static",
                      {"Altimeter": {"units": "Metres", "kollsman": {"units": "Hectopascals", "min": 950.0, "max": 1050.0}, "aneroid_tau_s": 0.3, "range": [-500.0, 10000.0]}}, face)


def artwork():
    """What the pack's schema cannot say: the altimeter has one hand, and where its scale is printed."""
    return {"profiles": [{"slots": ["altimeter"], "single_hand": ANGLES["altimeter"]["metres_per_turn"],
                          "rings": [{"numerals": [0.68, 0.17], "ticks": [[0.89, 0.96, 0.012], [0.84, 0.96, 0.036]]}]}]}


def instruments():
    """Every instrument of the panel that the simulator can drive."""
    bar, litre = (lambda v: v * KPA), (lambda v: v / GALLON)
    direct = lambda what: {"Direct": {"instrument": what}}
    heat = lambda name: {"Thermometer": {"units": "DegreesCelsius", "scale": points(name), "bulb_tau_s": 4.0}}
    rpm = {"Tachometer": {"units": "RevolutionsPerMinute", "scale": points("tachometer_rpm"), "drag_cup_tau_s": 0.3}}
    print_oil = [{"text": str(v), "at": spot(148 - 12.1 * v, 0.62), "size": 0.15} for v in (0, 5, 10)]
    return [
        instrument("airspeed", "Airspeed indicator Fl 22231, 130 to 750 km/h", LARGE, "pitot_static.pitot_static", {"Airspeed": {"units": "KilometresPerHour", "scale": points("airspeed_kmh")}},
                   dial("airspeed_kmh", 10, 50, (200, 300, 400, 500, 600, 700), LARGE)),
        altimeter(),
        instrument("manifold_pressure", "Boost gauge Fl 20550, 0.5 to 1.5 ata", LARGE, "engine[0].manifold_pressure",
                   {"PressureGauge": {"units": "Kilopascals", "scale": points("boost_ata", bar), "line_tau_s": 0.2}},
                   dial("boost_ata", 0.02, 0.1, [round(0.5 + k / 10, 1) for k in range(11)], LARGE, bar)),
        instrument("tachometer", "Tachometer Fl 20222-3, 600 to 3,600 rpm", LARGE, "engine[0].rpm", rpm,
                   dial("tachometer_rpm", 100, 200, range(600, 3601, 400), LARGE, text=lambda v: str(v // 100))),
        instrument("pressure_pair", "Double pressure gauge Fl 20512-2: fuel 0 to 2 kgf/cm2 on the left, oil print 0 to 10 on the right", SMALL, "engine[0].fuel_pressure",
                   {"PressureGauge": {"units": "Kilopascals", "scale": points("fuel_pressure_kgcm2", bar), "line_tau_s": 0.2}},
                   dial("fuel_pressure_kgcm2", 0.5, 1, (0, 1, 2), SMALL, bar, legends=print_oil)),
        instrument("fuel_quantity", "Fuel contents gauge Fl 20723, 0 to 400 litres", SMALL, "system.fuel.front_left",
                   {"FuelQuantity": {"units": "UsGallons", "scale": points("fuel_litres", litre), "transmitter_tau_s": 4.0}},
                   dial("fuel_litres", 50, 100, (0, 100, 200, 300, 400), SMALL, litre, lambda v: str(v // 100), legends=[{"text": "LITER", "at": [0.0, 0.5], "size": 0.16}])),
        instrument("oil_temperature", "Oil temperature gauge Fl 20343, 0 to 120 C", SMALL, "engine[0].oil_temperature", heat("oil_temperature_c"),
                   dial("oil_temperature_c", 10, 40, (0, 40, 80, 120), SMALL, legends=[{"text": "C", "at": [0.0, 0.5], "size": 0.16}])),
        instrument("coolant_temperature", "Coolant temperature gauge Fl 20342-2, 0 to 120 C", SMALL, "engine[0].coolant_temperature", heat("coolant_temperature_c"),
                   dial("coolant_temperature_c", 10, 30, (0, 60, 90, 120), SMALL, legends=[{"text": "C", "at": [0.0, 0.5], "size": 0.16}])),
        instrument("turn_and_bank", "Turn and bank indicator Fl 22402", LARGE, "system.turn", direct("TurnAndBank")),
        instrument("magnetic_compass", "Compass Fl 23211", LARGE, "system.magnetic_heading", direct("MagneticCompass")),
        instrument("clock", "Aircraft clock Fl 23885", CLOCK, "system.clock", direct("Clock"))]


def offset(row):
    """Place of a hole on the panel plane, metres right of the middle and up from the airspeed row."""
    x, y = row["at_px"]
    return [round((x - PANEL["centre_line_px"]["lower" if y > 1000 else "upper"]) * SCALE["metres_per_px"], 5), round(height(y), 5)]


def height(y):
    """Height of a plate row above the airspeed row; the lower panel hangs under the upper one."""
    low, top, row = 885.0, 1096.0, 822.5  # upper panel's lower edge, lower panel's upper edge, airspeed row
    if y <= 1000:
        return (row - y) * SCALE["metres_per_px"]
    return (row - low + top - y) * SCALE["metres_per_px"] - 0.006


def main():
    """Writes the documents with LF line endings, then the manifest."""
    OUT.mkdir(parents=True, exist_ok=True)

    def put(name, doc):
        (OUT / name).write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")

    layout = [{"slot": row["slot"], "instrument": row["instrument"], "offset_m": offset(row)} for row in PANEL["holes"] if row.get("instrument")]
    small = [row["text"] for item in instruments() for kind in ("numerals", "legends") for row in (item.get("dial") or {}).get(kind, []) if row["text"] != row["text"].upper()]
    assert not small, f"the lettering has no small letters, and one missing letter leaves the whole dial blank: {small}"
    put("instruments.json", {"instruments": instruments(), "layout": layout, "typefaces": [
        {"id": "us-ms33558", "version": "1.0.0", "manifest_sha256": "a9e09a16e6e8b46834b8bc68a2b592a42235a80cee2e39d99d4247df2015e15f"}]})  # stand-in: no DIN instrument face is shipped
    put("artwork.json", artwork())
    assets = {}
    for name in ("PROVENANCE.md", "artwork.json", "instruments.json"):
        data = (OUT / name).read_bytes()
        assets[name] = {"sha256": hashlib.sha256(data).hexdigest(), "size_bytes": len(data)}
    put("syspack.json", {
        "schema_version": 3, "id": "luftwaffe-1940-fighter", "name": "Luftwaffe fighter panel, 1939 to 1941 (Bf 109 E)", "version": "0.1.0", "kind": "InstrumentPack", "assets": assets,
        "components": [{"key": "panel", "name": "Instrument cases on the panel plane", "parent": None, "translation_m": [0.0, 0.0, 0.0], "rotation_xyzw": [0.0, 0.0, 0.0, 1.0],
                        "dry_mass_kg": 4.0, "dry_inertia_body": [[0.0] * 3 for _ in range(3)], "initial_fluid_mass_kg": 0.0, "initial_payload_mass_kg": 0.0,
                        "attached": True, "thermal_capacity_j_k": 0.0, "nominal_power_w": 0.0}],
        "dynamics": "None", "devices": []})
    print("instrument pack written")


if __name__ == "__main__":
    main()
