#!/usr/bin/env python3
"""Writes the performance documents, views, landmarks, the set file and the manifest with fresh digests.

Run last: it hashes what the other tools wrote.
"""
import hashlib
import json
import os

import flight_model as fm
import gear
import shape

ROOT = fm.ROOT
REPORT = "A&AEE performance trials of Spitfire II P7280, Merlin XII, Rotol propeller, 6,172 lb (1940)"
KT = 1 / 1.150779
TEST_KG = 6172 * 0.45359237
HELD = round(29.92 + fm.BOOST * fm.PSI, 2)
# height ft, rate ft/min, ASI mph, position error mph; 2,850 rpm nominal
CLIMBS = ((1000, 2915, 168, -1.8), (5000, 2955, 168, -1.8), (10000, 2995, 168, -1.8), (12800, 3025, 168, -1.8), (20000, 2175, 152, 0.8), (26000, 1470, 139, 3.2), (30000, 995, 129, 5.0))
LEVELS = ((1000, 290), (5000, 306), (10000, 325), (15000, 344), (17550, 354), (20000, 350), (23000, 344), (26000, 335), (30000, 321))
# height ft against true speed mph in the same climb
CLIMB_SPEEDS = ((1000, 168), (2000, 171), (3000, 173), (5000, 179), (6500, 183), (10000, 193), (12800, 201.5), (16500, 205), (18000, 206), (20000, 208), (23000, 212), (26000, 215), (28000, 217), (30000, 218), (33000, 210))
FULL_THROTTLE_CLIMB, FULL_THROTTLE_LEVEL = 12800, 17550
# ASI mph against position error mph: P7280 from 100 up. Below that EXTRAPOLATED so that the 73 and 63 mph stalls
# of P7280 agree with the lift coefficients of NACA L-353.
ERRORS = ((0, 0.0), (63, 18.3), (73, 18.8), (87, 14.7), (100, 11.0), (114, 8.2), (129, 5.0), (139, 3.2), (152, 0.8), (163, -1.0), (168, -1.8), (206, -6.3), (233, -7.8), (251, -8.4), (294, -8.5), (450, -8.5))


def put(path, doc):
    """Writes one document with LF line endings."""
    text = doc if isinstance(doc, str) else json.dumps(doc, indent=2, ensure_ascii=False) + "\n"
    full = os.path.join(ROOT, path)
    os.makedirs(os.path.dirname(full), exist_ok=True)
    with open(full, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def corrected(asi):
    """Calibrated speed in mph for an indicated one."""
    for (a, e), (b, f) in zip(ERRORS, ERRORS[1:]):
        if asi <= b:
            return asi + e + (f - e) * (asi - a) / (b - a)
    return asi + ERRORS[-1][1]


def energy_rate(alt, fpm):
    """The tested rate of climb as a rate of energy height, which is what the test card asks of a propeller aircraft.

    The trial held the indicated speed, so the true speed rose with height and part of the power went into it.
    The speed gradient comes from the neighbouring rows of the trial's own table; at 12,800 ft, where the full
    throttle height bends the curve, from the row below.
    """
    k = [h for h, _ in CLIMB_SPEEDS].index(alt)
    low, high = CLIMB_SPEEDS[max(k - 1, 0)], CLIMB_SPEEDS[k if alt == FULL_THROTTLE_CLIMB else k + 1]
    speed, gradient = CLIMB_SPEEDS[k][1] * 5280 / 3600, (high[1] - low[1]) * 5280 / 3600 / (high[0] - low[0])
    return round(fpm * (1 + speed * gradient / 32.174), 0)


def card():
    """The tested speeds, climbs, stalls and take-off."""
    mass = round(TEST_KG, 2)
    stall = lambda label, deg, down, asi: {
        "label": label, "flap_deg": deg, "flap_norm": deg / fm.FLAP_DEG, "bank_deg": 0.0, "gross_mass_kg": mass,
        "target_kias": round(asi * KT, 1), "target_kcas": round(corrected(asi) * KT, 1), "gear_down": down}
    return {
        "type_designator": "SPITFIRE2A",
        "reference_document": f"{REPORT}, held against +8.8 lb/sq in below the full-throttle heights. Calibrated speeds are indicated speeds plus the tested position error; below 100 mph that error is EXTRAPOLATED. The climbs are flown here with the radiator flap at minimum drag, crates/sim-pack/tests/spitfire2a_flight_test.rs also flies them with it open; the report does not state it. The card's climb rates are rates of energy height, as its format asks for propeller aircraft: the printed 2,915, 2,955, 2,995, 3,025, 2,175, 1,470 and 995 ft/min plus the gain of true speed with height in the same table. Lift-off and 50 ft speeds are ESTIMATES.",
        "rated_bhp": fm.RATED_HP,
        "tail_profile": None,
        "tolerances": {"stall_kt": 4.0, "climb_fpm": 350.0, "cruise_ktas": 10.0, "cruise_gph": 40.0, "cruise_pct_bhp": 10.0, "takeoff_pct": 15.0},
        "static_runup": None,
        "stalls": [stall("Gear and flaps up, power off", 0.0, False, 73), stall("Gear and flaps down, power off", fm.FLAP_DEG, True, 63)],
        "takeoff_points": [{"label": "Take-off, flaps up, zero wind", "pressure_alt_ft": 0.0, "gross_mass_kg": mass, "flap_norm": 0.0, "lift_off_kcas": 80.0, "obstacle_kcas": 90.0,
                      "target_ground_roll_ft": 690.0, "target_total_50ft_ft": 1200.0}],
        "climb_points": [{"pressure_alt_ft": float(alt), "gross_mass_kg": mass, "climb_kcas": round((asi + error) * KT, 1), "target_kias": round(asi * KT, 1), "lean_best_power": False,
                          "target_fpm": energy_rate(alt, fpm), "target_map_inhg": HELD if alt <= FULL_THROTTLE_CLIMB else None, "target_rpm": 2850.0} for alt, fpm, asi, error in CLIMBS],
        "cruise_points": [{"pressure_alt_ft": float(alt), "gross_mass_kg": mass, "target_rpm": 2990.0, "fixed_throttle": 1.0 if alt > FULL_THROTTLE_LEVEL else None, "target_pct_bhp": None,
                           "target_ktas": round(mph * KT, 1), "target_gph": None, "target_map_inhg": HELD if alt <= FULL_THROTTLE_LEVEL else None} for alt, mph in LEVELS],
        "empirical_segments": []}


def performance():
    """Flight card, speeds and pitot-static correction."""
    put("performance/poh_benchmarks.json", card())
    knots = lambda mph: round(mph * KT, 1)
    put("performance/airspeed_envelope.json", {
        "type_designator": "SPITFIRE2A",
        "reference_document": f"{REPORT}: stalls, 87 mph glide, 67 mph landing. A.P. 1565B Pilot's Notes: 450 mph dive, 160 mph gear, 140 mph flaps, 185 mph climb. Rotation, best angle, manoeuvring and cruise limits and both load factors are ESTIMATES.",
        "reference_mass_kg": round(TEST_KG, 2), "positive_limit_g": 7.0, "negative_limit_g": -3.5,
        "vs0_kt": knots(corrected(63)), "vs1_kt": knots(corrected(73)), "vfe_kt": knots(corrected(140)), "vfe_takeoff_kt": knots(corrected(140)), "vr_kt": 78.0, "vx_kt": 110.0,
        "vy_kt": knots(corrected(168)), "vg_kt": 105.0, "va_ref_kt": 205.0, "vref_kt": knots(corrected(87)), "vno_kt": 300.0, "vne_kt": knots(corrected(450))})
    line = [{"kias": knots(asi), "kcas": knots(corrected(asi))} for asi, _ in ERRORS]
    put("performance/pitot_static_calibration.json", {
        "type_designator": "SPITFIRE2A",
        "reference_document": f"{REPORT}, position errors of the climb and level speed tables, 100 to 294 mph. EXTRAPOLATED outside; below 100 mph fitted to the stalls. The same line is ASSUMED with flaps down.",
        "curves": [{"flap_deg": 0.0, "flap_norm": 0.0, "points": line}, {"flap_deg": fm.FLAP_DEG, "flap_norm": 1.0, "points": [q for q in line if q["kias"] < 160]}]})
    put("spitfire2a-set.xml", """<?xml version="1.0" encoding="UTF-8"?>
<PropertyList>
  <sim>
    <description>Supermarine Spitfire Mk IIa, P7666 EB-Z</description>
    <author>Simulate Reference Flight Dynamics</author>
    <status>beta</status>
    <flight-model>jsb</flight-model>
    <aero>fdm/spitfire2a</aero>
    <variant-of>spitfire2a</variant-of>
    <model>
      <livery>
        <file type="string">p7666</file>
      </livery>
    </model>
    <flaps>
      <setting>0.000</setting>
      <setting>1.000</setting>
    </flaps>
  </sim>
</PropertyList>
""")


def views():
    """Camera views; outside eyes are forward, right and down in metres."""
    out = [{"id": "chase", "title": "Chase", "fov_y_deg": 52.0, "airframe": "external", "placement": {"kind": "chase", "back_m": 14.0, "up_m": 3.4}}]
    look = lambda key, title, fov, eye, target, **more: out.append({"id": key, "title": title, "fov_y_deg": float(fov), "airframe": "external",
                                                                    "placement": {"kind": "look_at", "eye_frd_m": eye, "target_frd_m": target, **more}})
    look("side_left", "Side Profile, Left", 30, [-2.0, -20.0, -0.2], [-2.0, 0.0, 0.0])
    look("rear_quarter", "Rear Quarter, Left", 38, [-10.5, -8.5, -1.8], [-1.2, 0.0, 0.0])
    look("front_quarter", "Front Quarter, Right, High", 38, [8.5, 8.5, -4.0], [-1.4, 0.0, 0.2])
    look("underside", "Underside", 40, [-1.5, 0.0, 16.0], [-1.5, 0.0, 0.0], up_frd=[1.0, 0.0, 0.0])
    look("top_down", "Planform", 40, [-1.5, 0.0, -16.0], [-1.5, 0.0, 0.0], up_frd=[1.0, 0.0, 0.0])
    look("canopy", "Canopy Close-up", 34, [-1.2, -4.0, -1.6], [-1.6, 0.0, -0.5])
    look("cowling", "Cowling Close-up", 36, [4.4, -3.4, -0.2], [1.0, 0.0, 0.1])
    aboard = lambda key, title, fov, pitch, yaw=0: out.append({"id": key, "title": title, "fov_y_deg": float(fov), "airframe": "pilot_eye",
                                                               "placement": {"kind": "cockpit_look", "yaw_deg": float(yaw), "pitch_deg": float(pitch)}})
    aboard("pilot_eye", "Pilot eye", 65, -8)
    aboard("cockpit_panel", "Instrument panel", 50, -34)
    aboard("cockpit_left", "Port side of the cockpit", 65, -45, -50)
    aboard("cockpit_right", "Starboard side of the cockpit", 65, -45, 50)
    put("views/cameras.json", {"schema_version": 1, "views": out})


def landmarks():
    """Stations shared by the drawn model and the flight model."""
    box = lambda path: {"rule": "prim_box_centre", "prim_path": f"/Spitfire2a/{path}"}
    source, inch = "design/photo_solution.json: gear solved on m04, m07 and m10", lambda metres: round(metres / 0.0254, 2)
    rows = [{"name": f"{side} main axle", "station_in": inch(gear.HUB_S), "source": source, "feature": box(f"Gear/{side.capitalize()}Tyre")} for side in ("left", "right")]
    rows.append({"name": "tail wheel axle", "station_in": inch(gear.TAIL_AXLE[0]), "source": "photograph m16", "feature": box("Gear/TailTyre")})
    put("geometry/landmarks.json", {
        "source_station_offset_in": 0.0, "source_frame": "x inches aft of the spinner tip, y inches right, z inches above the propeller axis.",
        "height": {"feature": box("Gear/LeftTyre"), "structural_up_in": inch(gear.HUB_Z), "source": source}, "landmarks": rows})


def frd(s, y, z):
    """Body forward-right-down metres in the frame of the airframe layer."""
    return [round(shape.ORIGIN_S - s, 5), round(y, 5), round(-z, 5)]


def assets():
    """Digest and size of every shipped file."""
    out = {}
    for folder, _, names in os.walk(ROOT):
        for name in names:
            path = os.path.relpath(os.path.join(folder, name), ROOT).replace(os.sep, "/")
            if path.startswith(("tools/", "design/")) or path in ("syspack.json", "performance/validation.json") or path.endswith((".md", ".pyc")):
                continue
            with open(os.path.join(ROOT, path), "rb") as f:
                data = f.read()
            if b"\r\n" in data:
                raise SystemExit(f"{path} has CRLF line endings")
            out[path] = {"sha256": hashlib.sha256(data).hexdigest(), "size_bytes": len(data)}
    return dict(sorted(out.items()))


def manifest():
    """The manifest over every file the package ships."""
    with open(os.path.join(ROOT, "..", "..", "instruments", "raf-1940-fighter", "syspack.json"), "rb") as f:
        pack = f.read()
    zero = [[0.0] * 3 for _ in range(3)]
    s0, z0 = fm.tare_at()
    base = frd(s0, 0, z0)
    rel = lambda s, y, z: [round(a - b, 5) for a, b in zip(frd(s, y, z), base)]
    kilo, foot = 0.45359237, 0.3048
    part = lambda key, name, at, dry=0.0, fluid=0.0, load=0.0, inertia=None, parent="airframe": {
        "key": key, "name": name, "parent": parent, "translation_m": at, "rotation_xyzw": [0.0, 0.0, 0.0, 1.0], "dry_mass_kg": round(dry, 3),
        "dry_inertia_body": inertia or zero, "initial_fluid_mass_kg": round(fluid, 3), "initial_payload_mass_kg": round(load, 3), "attached": True,
        "thermal_capacity_j_k": 0.0, "nominal_power_w": 0.0}
    span, length = fm.SPAN * foot, (29 + 11 / 12) * foot
    spin = [round(fm.TARE * kilo * (r * d / 2) ** 2, 1) for r, d in ((0.22, span), (0.38, length), (0.38, (span + length) / 2))]
    components = [part("airframe", "Airframe, engine and propeller", base, dry=fm.TARE * kilo, parent=None, inertia=[[spin[0], 0.0, 0.0], [0.0, spin[1], 0.0], [0.0, 0.0, spin[2]]])]
    components += [part(f"{key}_tank", f"{key.capitalize()} fuselage tank", rel(s, 0, z), fluid=held * kilo) for key, s, z, _, held in fm.TANKS]
    components += [part(key, name, rel(s, 0, z), load=weight * kilo) for key, (name, weight, s, z) in zip(("pilot", "service_load", "oil"), fm.LOADS)]
    components += [part("imu_mount", "Inertial unit mount", rel(fm.CG_S, 0, fm.CG_Z)), part("baro_mount", "Barometer mount", rel(3.2, 0, 0)), part("fpv_camera_mount", "Forward camera mount", rel(2.6, 0, 0.7))]
    head = next(q for q in shape.build("spinner_wartime") if q.name == "Wing/PitotHead")
    tip = max(head.v, key=lambda q: q[1])
    pitot = [round(a - b, 5) for a, b in zip((tip[1], tip[0], -tip[2]), base)]
    put("syspack.json", {
        "schema_version": 3, "id": "spitfire2a", "name": "Supermarine Spitfire Mk IIa", "version": "0.1.0", "kind": "FixedWing",
        "instrument_pack": {"id": "raf-1940-fighter", "version": json.loads(pack)["version"], "manifest_sha256": hashlib.sha256(pack).hexdigest()},
        "assets": assets(), "components": components,
        "dynamics": {"JsbsimXml": {"aircraft_dir": "aircraft", "model_name": "spitfire2a", "entry_asset": "fdm/spitfire2a.xml", "virtual_path": "aircraft/spitfire2a/spitfire2a.xml", "additional_assets": []}},
        "controls": {"has_magnetos": True, "has_starter": True, "has_mixture": True, "has_prop_pitch": True, "has_fuel_cutoff": True,
                     "has_flaps": True, "has_retractable_gear": True, "has_wheel_brakes": True},
        "devices": [
            {"id": "imu", "site": "imu_mount", "kind": {"Icm42688": {"seed": 7666}}},
            {"id": "barometer", "site": "baro_mount", "kind": {"Bmp390": {"bus_id": 0, "i2c_addr": 118}}},
            {"id": "fpv_camera", "site": "fpv_camera_mount", "kind": {"PinholeCamera": {
                "offset_body_m": [0.0, 0.0, 0.0], "body_to_camera_xyzw": [0.5, 0.5, -0.5, 0.5], "width": 800, "height": 600,
                "fx": 600.0, "fy": 600.0, "cx": 399.5, "cy": 299.5, "rate_hz": 30}}},
            {"id": "pitot_static", "site": "airframe", "kind": {"PitotStatic": {
                "pitot_body_m": pitot, "static_body_m": [round(pitot[0] - 0.10, 5), *pitot[1:]], "probe": "left_wing_pitot",
                "total_line_tau_s": 0.15, "static_line_tau_s": 0.3}}}]})


if __name__ == "__main__":
    performance()
    views()
    landmarks()
    manifest()
    print("manifest written")
