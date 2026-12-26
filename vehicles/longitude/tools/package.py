#!/usr/bin/env python3
"""Writes the package's JSON and XML documents and its manifest with fresh digests.

Run after flight_model.py and airframe.py; it hashes whatever those wrote.
"""
import hashlib
import json
import os

import flight_model as fm
import controls

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
KG = 0.45359237
TCDS = "UK CAA type certificate data sheet UK.TC.A.00068 issue 1 (14 Dec 2023)"
TXT = "Textron Aviation product page for the Citation Longitude"
FG = "FlightGlobal flight test (2021)"
BCA = "Business & Commercial Aviation pilot report"
AC_FS = fm.LEMAC + fm.MAC / 4
FUEL, PAYLOAD = 2 * 2750.0, 800.0


def put(path, doc):
    """Writes one document with LF line endings."""
    text = doc if isinstance(doc, str) else json.dumps(doc, indent=2, ensure_ascii=False) + "\n"
    full = os.path.join(ROOT, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def frd(fs_in, y_in, z_in):
    """Body forward-right-down metres from the quarter chord on the centreline."""
    return [round((AC_FS - fs_in) * 0.0254, 5), round(y_in * 0.0254, 5), round(-z_in * 0.0254, 5)]


def performance():
    """The flight card, speeds and pitot-static correction."""
    stall = lambda label, deg, lb, kt: {
        "label": label, "flap_deg": deg, "flap_norm": deg / 35, "bank_deg": 0.0,
        "gross_mass_kg": round(lb * KG, 2), "target_kias": kt, "target_kcas": kt}
    cruise = lambda alt, kg, thr, ktas, pph: {
        "pressure_alt_ft": alt, "gross_mass_kg": kg, "target_rpm": None, "fixed_throttle": thr,
        "target_pct_bhp": None, "target_ktas": ktas, "target_gph": round(pph / 2 / 6.7, 1), "target_map_inhg": None}
    takeoff = lambda label, lb, vr, v2, roll, total: {
        "label": label, "pressure_alt_ft": 0.0, "gross_mass_kg": round(lb * KG, 2), "flap_norm": 0.4286,
        "lift_off_kcas": vr, "obstacle_kcas": v2, "target_ground_roll_ft": roll, "target_total_50ft_ft": total,
        "cg_fs_in": 436.0}
    put("performance/poh_benchmarks.json", {
        "type_designator": "C700",
        "reference_document": f"{FG}, {BCA}, {TXT}, {TCDS}. The aircraft flight manual is not public: cruise points are the reported ones; stall and take-off targets are derived as their labels say.",
        "rated_bhp": None,
        "tail_profile": {
            "registration": "DEMO", "serial_number": "none", "model_year": 2019, "home_base_icao": "KICT",
            "powerplant_summary": "2x Honeywell AS907-2-1S turbofans, 7,665 lb take-off thrust each",
            "avionics_suite": "Three 14-inch displays, four touchscreen controllers, one standby display",
            "wheel_fairings_installed": False, "basic_empty_mass_kg": round(fm.BOW * KG, 2),
            "basic_empty_cg_in": fm.BOW_FS, "usable_fuel_kg": round(14511 * KG, 2)},
        "fuselage_station_origin_in": 0.0,
        "tolerances": {"stall_kt": 4.0, "climb_fpm": 400.0, "cruise_ktas": 8.0, "cruise_gph": 12.0,
                       "cruise_pct_bhp": 12.0, "takeoff_pct": 15.0},
        "static_runup": None,
        "stalls": [
            stall("Flaps 35, 30,000 lb: derived from the reported Vref of 118-120 KIAS over 1.23 (weight estimated)", 35.0, 30000, 97.0),
            stall("Flaps 15, 32,965 lb: derived from the reported V2 of 125 KIAS over 1.13", 15.0, 32965, 110.0)],
        "climb_points": [
            {"pressure_alt_ft": 0.0, "gross_mass_kg": round(39500 * KG, 2), "climb_kcas": 250.0, "target_kias": 250.0,
             "lean_best_power": False, "target_fpm": 4892.0, "target_map_inhg": None}],
        "cruise_points": [
            cruise(41000.0, 13555.0, 0.97, 477.0, 2050.0),
            cruise(41000.0, 17237.0, 0.99, 477.0, 2122.0),
            cruise(41000.0, 17237.0, 0.89, 451.0, 1820.0)],
        "takeoff_points": [
            takeoff("39,500 lb, flaps 15, sea level ISA: 4,810 ft field length over the 1.15 all-engine factor", 39500, 124.0, 136.0, 3400.0, 4300.0),
            takeoff("32,965 lb, flaps 15: reported 3,583 ft field length over the same factor", 32965, 113.0, 125.0, 2500.0, 3250.0)],
        "empirical_segments": []})
    put("performance/airspeed_envelope.json", {
        "type_designator": "C700",
        "reference_document": f"{TCDS}: VMO 290 KIAS at sea level to 325 KIAS from 8,000 ft, MMO 0.84, VFE 250/230/180 KIAS at flaps 7/15/35, VA 222 KIAS at 39,500 lb. Stall, climb and glide speeds are estimates.",
        "reference_mass_kg": round(39500 * KG, 2), "positive_limit_g": 2.5, "negative_limit_g": -1.0,
        "vs0_kt": 111.0, "vs1_kt": 128.0, "vfe_kt": 180.0, "vfe_takeoff_kt": 230.0, "vr_kt": 124.0, "vx_kt": 170.0,
        "vy_kt": 230.0, "vg_kt": 190.0, "va_ref_kt": 222.0, "vref_kt": 137.0, "vno_kt": 290.0, "vne_kt": 325.0})
    line = lambda top: [{"kias": v, "kcas": v} for v in (0.0, 80.0, 120.0, 160.0, 200.0, 250.0, 300.0, 350.0) if v <= top]
    put("performance/pitot_static_calibration.json", {
        "type_designator": "C700",
        "reference_document": "Assumed zero position error: air data computers correct the displayed speed and no calibration is public.",
        "curves": [{"flap_deg": 0.0, "flap_norm": 0.0, "points": line(350)}, {"flap_deg": 35.0, "flap_norm": 1.0, "points": line(200)}]})


def manifest():
    """The manifest over every file the package ships."""
    zero = [[0.0] * 3 for _ in range(3)]
    part = lambda key, name, parent, at, dry=0.0, inertia=None, fluid=0.0, load=0.0: {
        "key": key, "name": name, "parent": parent, "translation_m": at, "rotation_xyzw": [0.0, 0.0, 0.0, 1.0],
        "dry_mass_kg": dry, "dry_inertia_body": inertia or zero, "initial_fluid_mass_kg": fluid,
        "initial_payload_mass_kg": load, "attached": True, "thermal_capacity_j_k": 0.0, "nominal_power_w": 0.0}
    slug = 1.3558179
    base = frd(fm.BOW_FS, 0, -10)
    rel = lambda x, y, z: [round(a - b, 5) for a, b in zip(frd(x, y, z), base)]
    inertia = [[42000 * slug, 0.0, 0.0], [0.0, 113000 * slug, 0.0], [0.0, 0.0, 148000 * slug]]
    components = [
        part("airframe", "Airframe, engines and crew", None, base, fm.BOW * KG, inertia),
        part("left_fuel_tank", "Left wing fuel tank", "airframe", rel(422.39, -150, -40), fluid=FUEL / 2 * KG),
        part("right_fuel_tank", "Right wing fuel tank", "airframe", rel(422.39, 150, -40), fluid=FUEL / 2 * KG),
        part("payload_station", "Passengers and baggage", "airframe", rel(400, 0, -10), load=PAYLOAD * KG),
        part("imu_mount", "Inertial unit mount", "airframe", rel(fm.BOW_FS, 0, -10)),
        part("baro_mount", "Barometer mount", "airframe", rel(120, 0, 0)),
        part("fpv_camera_mount", "Nose camera mount", "airframe", rel(20, 0, -20))]
    assets = {}
    for folder, _, names in os.walk(ROOT):
        for name in names:
            path = os.path.relpath(os.path.join(folder, name), ROOT).replace(os.sep, "/")
            skip = ("tools/", "design/")
            if path.startswith(skip) or path in ("syspack.json", "performance/validation.json") or path.endswith((".md", ".pyc")):
                continue
            data = open(os.path.join(ROOT, path), "rb").read()
            assets[path] = {"sha256": hashlib.sha256(data).hexdigest(), "size_bytes": len(data)}
    put("syspack.json", {
        "schema_version": 3, "id": "longitude", "name": "Cessna Citation Longitude", "version": "0.1.0", "kind": "FixedWing",
        "assets": dict(sorted(assets.items())), "components": components,
        "dynamics": {"JsbsimXml": {"aircraft_dir": "aircraft", "model_name": "longitude", "entry_asset": "fdm/longitude.xml",
                                   "virtual_path": "aircraft/longitude/longitude.xml", "additional_assets": []}},
        "controls": {"has_magnetos": False, "has_starter": True, "has_mixture": False, "has_prop_pitch": False,
                     "has_fuel_cutoff": True, "has_flaps": True, "has_retractable_gear": True, "has_wheel_brakes": True},
        "devices": [
            {"id": "imu", "site": "imu_mount", "kind": {"Icm42688": {"seed": 700}}},
            {"id": "barometer", "site": "baro_mount", "kind": {"Bmp390": {"bus_id": 0, "i2c_addr": 118}}},
            {"id": "fpv_camera", "site": "fpv_camera_mount", "kind": {"PinholeCamera": {
                "offset_body_m": [0.0, 0.0, 0.0], "body_to_camera_xyzw": [0.5, 0.5, -0.5, 0.5], "width": 800, "height": 600,
                "fx": 600.0, "fy": 600.0, "cx": 399.5, "cy": 299.5, "rate_hz": 30}}},
            {"id": "pitot_static", "site": "airframe", "kind": {"PitotStatic": {
                "pitot_body_m": rel(75, -30, -12), "static_body_m": rel(150, -41, 0), "probe": "left_nose_probe",
                "total_line_tau_s": 0.1, "static_line_tau_s": 0.2}}}]})


if __name__ == "__main__":
    performance()
    if os.path.exists(os.path.join(ROOT, "tools", "liveries.py")):
        import liveries
        liveries.write(put)
    controls.write()
    manifest()
