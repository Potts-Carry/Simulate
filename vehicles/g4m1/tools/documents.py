#!/usr/bin/env python3
"""Writes the G4M1 landmarks, camera views, livery catalogue and entry documents.

Usage: python documents.py
Run after airframe.py, then vehicles/tools/syspack_rehash.py. Needs numpy only.
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import airframe  # noqa: E402
import shape as g  # noqa: E402
import undercarriage  # noqa: E402

ROOT = airframe.ROOT
REFERENCE_IN = 283.0  # AERORP and CG of fdm/g4m1.xml, inches; the drawn origin
FIT = "joint camera fit to eight photographs, design/photo-match.json"
LIVERY = {
    "id": "k-324", "name": "K-324, Kanoya Kokutai", "variant": "Mitsubishi G4M1 Model 11 (Kasei 11)",
    "serial_number": "unknown", "tail_code": "K-324", "tactical_number": "324", "unit": "Kanoya Kokutai",
    "pilot": "unknown", "upper_surface_ana": "IJN dark green, standard not identified (approximate RGB)",
    "lower_surface_ana": "Not visible in the photograph; drawn as the upper surface",
}


def landmarks():
    """Stations the drawn model and the flight model must agree on."""
    box = lambda path: {"rule": "prim_box_centre", "prim_path": f"/G4m1/{path}"}
    inches = lambda m: round(m / 0.0254, 2)
    hub, tail = undercarriage.G["hub_station"], g.side(366) + g.DIM["tail_wheel_shift"]
    rows = [("left main wheel", hub, "Gear/LeftTyre"), ("right main wheel", hub, "Gear/RightTyre"), ("tail wheel", tail, "Gear/TailTyre")]
    return {
        "source_station_offset_in": round(REFERENCE_IN - g.S0 / 0.0254, 2),
        "source_frame": "Inches aft of the nose as ONI 232 draws it. The offset puts the quarter chord of the fitted wing's mean aerodynamic chord at the flight model's reference, 283 in.",
        "height": {"feature": box("Gear/LeftTyre"), "structural_up_in": inches(undercarriage.G["hub_z"]), "source": f"Loaded main wheel centre; {FIT}."},
        "landmarks": [{"name": n, "station_in": inches(s), "source": FIT, "feature": box(p)} for n, s, p in rows]}


def views():
    """Camera views outside and in the cabin, in metres forward, right and down of the origin."""
    out = []

    def add(name, title, fov, where, **placement):
        out.append({"id": name, "title": title, "fov_y_deg": float(fov), "airframe": where, "placement": placement})

    def look(eye, target, **more):
        return {"kind": "look_at", "eye_frd_m": eye, "target_frd_m": target, **more}

    def crew(yaw, pitch, **more):
        return {"kind": "cockpit_look", "yaw_deg": yaw, "pitch_deg": pitch, **more}

    add("chase", "Chase", 52, "external", kind="chase", back_m=34.0, up_m=8.0)
    add("k324_photograph", "Left Rear, as Photographed", 16, "external", **look([-28.8, -46.5, -13.7], [-1.8, 0.0, -0.6]))
    add("wingman_stbd_rear", "Wingman, Right Rear", 38, "external", **look([-24.0, 20.0, -5.0], [-2.5, 0.0, -0.4]))
    add("wingman_port_front", "Wingman, Left Front", 38, "external", **look([21.0, -19.0, -3.0], [0.0, 0.0, -0.2]))
    add("side_profile_port", "Side Profile, Left", 30, "external", **look([-3.3, -42.0, -0.8], [-3.3, 0.0, -0.8]))
    add("top_down", "Planform", 40, "external", **look([-3.3, 0.0, -42.0], [-3.3, 0.0, 0.0], up_frd=[1.0, 0.0, 0.0]))
    add("parked_ramp", "Parked, Left Nose", 44, "external", **look([18.0, -13.0, 0.4], [0.5, 0.0, -0.3]))
    add("flyby_front", "Low Fly-by", 48, "external", kind="spotter", grid_step_m=1400.0, lateral_m=60.0, height_m=2.0, lead_time_s=0.0, frame_span_m=32.0)
    add("cockpit_pilot", "Flight Deck: Pilot", 60, "pilot_eye", **crew(0.0, -8.0))
    add("cockpit_copilot", "Flight Deck: Copilot", 60, "pilot_eye", **crew(0.0, -8.0, eye_shift_frd_m=[0.0, 0.80, 0.0]))
    add("dorsal_gunner", "Dorsal Blister, Looking Aft", 65, "pilot_eye", **look([-0.8, 0.0, -1.25], [-9.0, 0.0, -1.6]))
    return {"schema_version": 1, "views": out}


def catalogue():
    """The livery catalogue."""
    rgb = airframe.LIVERY
    entry = {**LIVERY, "flightgear_xml": "Models/Liveries/k-324.xml", "upper_rgb": list(rgb["Upper"]), "lower_rgb": list(rgb["Lower"]),
             "accent_rgb": list(airframe.MATERIALS["MarkingWhite"][0]), "metallic": 0.0, "roughness": 0.62, "dlc_pack": None,
             "usd_root_layer": "usd/g4m1_k324.usda", "usd_sublayers": ["usd/g4m1_airframe.usda"], "livery_spec_path": None}
    return {"schema_version": 1, "aircraft_id": "g4m1", "family": "g4m", "family_name": "Mitsubishi G4M", "flightgear_set_file": "g4m1-set.xml",
            "default_livery": LIVERY["id"], "dlc_mount_point": "dlc/liveries/g4m1", "liveries": [entry]}


def property_list(body):
    """A FlightGear property document."""
    return f'<?xml version="1.0" encoding="UTF-8"?>\n<PropertyList>\n  <sim>\n{body}  </sim>\n</PropertyList>\n'


def livery_xml():
    """The livery in the property form the catalogue names."""
    entry = catalogue()["liveries"][0]
    rows = "".join(f'        <{k} type="string">{v}</{k}>\n' for k, v in LIVERY.items())
    rows += "".join(f'        <{k} type="string">{", ".join(map(str, entry[k]))}</{k}>\n' for k in ("upper_rgb", "lower_rgb", "accent_rgb"))
    rows += f'        <metallic type="double">{entry["metallic"]}</metallic>\n        <roughness type="double">{entry["roughness"]}</roughness>\n'
    return property_list(f"    <model>\n      <livery>\n{rows}      </livery>\n    </model>\n")


def set_xml():
    """The aircraft's FlightGear-style entry document."""
    return property_list(f"""    <description>Mitsubishi G4M1 Model 11 (Navy Type 1 attack bomber)</description>
    <author>Simulate Reference Flight Dynamics</author>
    <status>beta</status>
    <flight-model>jsb</flight-model>
    <aero>fdm/g4m1</aero>
    <model>
      <livery>
        <file type="string">{LIVERY["id"]}</file>
      </livery>
    </model>
""")


def main():
    texts = {"geometry/landmarks.json": landmarks(), "views/cameras.json": views(), "Liveries/catalog.json": catalogue(),
             "Models/Liveries/k-324.xml": livery_xml(), "g4m1-set.xml": set_xml()}
    for path, body in texts.items():
        (ROOT / path).parent.mkdir(parents=True, exist_ok=True)
        text = body if isinstance(body, str) else json.dumps(body, indent=2, ensure_ascii=False) + "\n"
        (ROOT / path).write_text(text, encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
