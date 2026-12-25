"""Writes the landmarks, camera views, livery catalogue and composed USD root.

The one livery is a plain white demonstrator without a registration or operator's marks.
"""
import flight_model as fm

LIVERY = {
    "id": "demonstrator", "name": "Demonstrator, plain white", "variant": "Cessna Citation Longitude (Model 700)",
    "serial_number": "none", "tail_code": "DEMO", "tactical_number": "DEMO", "unit": "Simulate reference livery",
    "pilot": "none", "upper_surface_ana": "Gloss white", "lower_surface_ana": "Gloss white",
}
RGB = {"upper_rgb": [0.86, 0.865, 0.87], "lower_rgb": [0.86, 0.865, 0.87], "accent_rgb": [0.62, 0.63, 0.65]}
METALLIC, ROUGHNESS = 0.02, 0.18
TCDS = "UK.TC.A.00068 issue 1"
AXLE_UP_IN = -77.76  # centre of the drawn main hubs, 1.975 m below the cabin centreline


def landmarks():
    """Stations both the drawn model and the flight model must agree on."""
    box = lambda path: {"rule": "prim_box_centre", "prim_path": f"/Longitude/{path}"}
    axles = "published wheelbase of 9.63 m (Textron Aviation), placed from the nose datum estimated in design/sources.json"
    return {
        "source_station_offset_in": 0.0,
        "source_frame": f"Fuselage stations of {TCDS}: x inches aft of the datum, y inches right, z inches above the cabin centreline.",
        "height": {"feature": box("Gear/LeftHubs"), "structural_up_in": AXLE_UP_IN,
                   "source": "Drawn main axle height, from the published overall height of 5.91 m; ESTIMATE of the axle within it."},
        "landmarks": [
            {"name": "nose axle", "station_in": 89.76, "source": axles, "feature": box("Gear/NoseHubs")},
            {"name": "left main axle", "station_in": 468.9, "source": axles, "feature": box("Gear/LeftHubs")},
            {"name": "right main axle", "station_in": 468.9, "source": axles, "feature": box("Gear/RightHubs")}]}


def views():
    """Camera views: outside, flight deck and cabin."""
    out = []

    def add(name, title, fov, airframe, **placement):
        out.append({"id": name, "title": title, "fov_y_deg": float(fov), "airframe": airframe, "placement": placement})

    look = lambda eye, target, **more: {"kind": "look_at", "eye_frd_m": eye, "target_frd_m": target, **more}
    deck = lambda yaw, pitch, **more: {"kind": "cockpit_look", "yaw_deg": yaw, "pitch_deg": pitch, **more}
    add("chase", "Chase", 52, "external", kind="chase", back_m=32.0, up_m=7.5)
    add("wingman_stbd_rear", "Wingman, Right Rear", 38, "external", **look([-20.0, 19.0, -5.0], [-1.0, 0.0, -0.6]))
    add("wingman_port_front", "Wingman, Left Front", 38, "external", **look([20.0, -18.0, -3.0], [0.5, 0.0, -0.3]))
    add("side_profile_port", "Side Profile, Left", 32, "external", **look([-0.5, -42.0, -1.0], [-0.5, 0.0, -1.0]))
    add("top_down", "Planform", 36, "external", **look([-0.5, 0.0, -42.0], [-0.5, 0.0, 0.0], up_frd=[1.0, 0.0, 0.0]))
    add("parked_ramp", "Parked, Left Nose", 44, "external", **look([17.0, -12.0, 0.6], [2.0, 0.0, -0.3]))
    add("flyby_front", "Low Fly-by", 48, "external", kind="spotter", grid_step_m=1400.0, lateral_m=60.0, height_m=2.0,
        lead_time_s=0.0, frame_span_m=30.0)
    add("cockpit_captain", "Flight Deck: Captain", 55, "pilot_eye", **deck(0.0, -8.0))
    add("cockpit_copilot", "Flight Deck: Copilot", 55, "pilot_eye", **deck(0.0, -8.0, eye_shift_frd_m=[0.0, 1.04, 0.0]))
    add("cockpit_panel", "Flight Deck: Displays", 58, "pilot_eye", **deck(0.0, -30.0, eye_shift_frd_m=[-0.10, 0.52, 0.0]))
    add("cockpit_pedestal", "Flight Deck: Pedestal", 46, "pilot_eye", **deck(0.0, -58.0, eye_shift_frd_m=[0.10, 0.52, 0.0]))
    add("cabin_aft", "Cabin, Looking Aft", 62, "pilot_eye", **look([5.6, 0.0, -0.45], [-0.5, 0.0, 0.1]))
    return {"schema_version": 1, "views": out}


def catalogue():
    """The livery catalogue."""
    entry = {**LIVERY, "flightgear_xml": "Models/Liveries/demonstrator.xml", **RGB, "metallic": METALLIC,
             "roughness": ROUGHNESS, "dlc_pack": None, "usd_root_layer": "usd/longitude.usda",
             "usd_sublayers": ["usd/longitude_airframe.usda"], "livery_spec_path": None}
    return {"schema_version": 1, "aircraft_id": "longitude", "family": "citation", "family_name": "Cessna Citation",
            "flightgear_set_file": "longitude-set.xml", "default_livery": LIVERY["id"],
            "dlc_mount_point": "dlc/liveries/longitude", "liveries": [entry]}


def property_list(body):
    """A FlightGear property document."""
    return f'<?xml version="1.0" encoding="UTF-8"?>\n<PropertyList>\n  <sim>\n{body}  </sim>\n</PropertyList>\n'


def livery_xml():
    """The livery in the property form the catalogue names."""
    rows = "".join(f'        <{k} type="string">{v}</{k}>\n' for k, v in LIVERY.items())
    rows += "".join(f'        <{k} type="string">{", ".join(map(str, v))}</{k}>\n' for k, v in RGB.items())
    rows += f'        <metallic type="double">{METALLIC}</metallic>\n        <roughness type="double">{ROUGHNESS}</roughness>\n'
    return property_list(f"    <model>\n      <livery>\n{rows}      </livery>\n    </model>\n")


def set_xml():
    """The aircraft's FlightGear-style entry document."""
    stops = "".join(f"      <setting>{v:.4f}</setting>\n" for v in (0.0, 0.2, 0.4286, 1.0))
    return property_list(f"""    <description>Cessna Citation Longitude (Model 700)</description>
    <author>Simulate Reference Flight Dynamics</author>
    <status>beta</status>
    <flight-model>jsb</flight-model>
    <aero>fdm/longitude</aero>
    <model>
      <livery>
        <file type="string">{LIVERY["id"]}</file>
      </livery>
    </model>
    <flaps>
{stops}    </flaps>
""")


ROOT_LAYER = """#usda 1.0
(
    defaultPrim = "Longitude"
    doc = "Plain white demonstrator over longitude_airframe.usda."
    metersPerUnit = 1
    subLayers = [@longitude_airframe.usda@]
    upAxis = "Z"
)

over "Longitude"
{
    string sim:tail = "DEMO"
}
"""


def write(put):
    """Writes every document through the package's own writer."""
    assert abs(fm.NOSE_FS - 14.17) < 1e-9, "landmarks were placed from this nose datum"
    put("geometry/landmarks.json", landmarks())
    put("views/cameras.json", views())
    put("Liveries/catalog.json", catalogue())
    put("Models/Liveries/demonstrator.xml", livery_xml())
    put("longitude-set.xml", set_xml())
    put("usd/longitude.usda", ROOT_LAYER)
