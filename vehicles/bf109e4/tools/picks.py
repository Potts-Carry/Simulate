"""Pixel picks on photographs of W.Nr 4101; writes design/photo_landmarks.json for solve_photos.py.

Pixels are in the stored copy whose size is given. `w` multiplies the pick uncertainty; the default is 1.
`_R` and `_L` are the aircraft's own right and left. Museum hood parts are not used: that hood is a film dummy.
"""
import json
import pathlib

DESIGN = pathlib.Path(__file__).resolve().parent.parent / "design"
# name: (kind, start x, y, z) metres; x right, y forward, z up, origin at the spinner tip
POINTS = {
    "SPIN": ("c", 0, 0, 0), "RUDAFT": ("c", 0, -8.76, 0.1), "FPOST": ("c", 0, -7.9, 1.45), "RHORN": ("c", 0, -8.1, 1.0), "RBOTF": ("c", 0, -8.1, -0.3),
    "MASTT": ("c", 0, -4.4, 1.5), "MASTB": ("c", 0, -4.3, 0.75), "TW": ("c", 0, -7.6, -0.6),
    "EXR": ("p", 0.42, -2.0, -0.1), "EXF": ("p", 0.42, -1.0, -0.1), "FPRL": ("p", 0.45, -2.4, -0.25), "FPRU": ("p", 0.42, -2.35, 0.3), "FPWS": ("p", 0.35, -2.85, 0.35),
    "SEAMF": ("p", 0.33, -0.55, -0.1), "WSL": ("p", 0.33, -3.25, 0.3), "WST": ("p", 0.2, -3.15, 0.7), "RGL": ("p", 0.33, -3.95, 0.3),
    "LIFT": ("p", 0.15, -6.9, 0.05), "STRL": ("p", 0.08, -7.4, -0.15), "STRU": ("p", 0.8, -7.8, 0.4), "HTIP": ("p", 1.5, -7.9, 0.45),
    "HUBO": ("p", 1.1, -2.0, -1.7), "GUN": ("p", 2.3, -2.1, -0.3), "TIPR": ("p", 4.7, -3.5, 0.0), "TIPF": ("p", 4.6, -2.4, 0.05), "AILIN": ("p", 2.7, -3.75, -0.25),
    "RADO": ("p", 1.6, -2.9, -0.65), "RADI": ("p", 1.0, -2.9, -0.7), "WELLO": ("p", 2.0, -2.5, -0.45),
}
# id: size, view direction from the aircraft to the camera, focal start in widths, focal prior sigma, principal point sigma (x, y) in widths, picks
P = {
    # the near wing tip, at the edge of this frame, is left out: it disagrees with the fuselage points by 0.2 m, as lens distortion there would
    "stbd_side": ((3840, 1947), (1, -0.1, 0.05), 1.2, 0.5, (0.03, 0.12), {
        "SPIN": (3433, 1003, 2), "RUDAFT": (151, 1085), "FPOST": (537, 703, 3), "RHORN": (398, 839), "RBOTF": (441, 1233), "MASTT": (1922, 644), "MASTB": (1945, 848, 2),
        "EXR_R": (2855, 1104), "EXF_R": (3203, 1065), "FPRL_R": (2713, 1145), "FPRU_R": (2679, 935), "FPWS_R": (2510, 947), "RGL_R": (2112, 988, 2),
        "LIFT_R": (871, 1167), "STRL_R": (690, 1212, 3), "HUBO_R": (2963, 1607, 1.5)}),
    "stbd_front_quarter": ((1920, 1311), (1, 0.75, 0.05), 1.3, 0.5, (0.06, 0.06), {
        "SPIN": (1737, 467, 2.5), "MASTT": (510, 209), "EXR_R": (1037, 562), "EXF_R": (1339, 528), "FPRL_R": (918, 596), "FPRU_R": (927, 409), "FPWS_R": (802, 425),
        "SEAMF_R": (1557, 490), "WSL_R": (712, 436, 1.5), "WST_R": (727, 315, 2), "HUBO_R": (940, 1060, 2), "GUN_R": (637, 618, 2.5), "RADO_R": (573, 761), "RADI_R": (697, 772), "WELLO_R": (510, 698, 2)}),
    "port_front_quarter": ((1920, 1440), (-1, 1.0, 0.35), 2.2, 0.6, (0.02, 0.02), {
        "SPIN": (302, 738), "MASTT": (1338, 262, 2), "EXR_L": (968, 823), "EXF_L": (740, 812), "FPRL_L": (1050, 841), "FPRU_L": (1031, 601), "FPWS_L": (1131, 606), "SEAMF_L": (525, 787),
        "WSL_L": (1200, 600, 1.5), "WST_L": (1177, 444, 2), "RGL_L": (1345, 616, 2), "LIFT_L": (1788, 692), "HUBO_L": (1148, 1385, 5), "GUN_L": (1603, 950, 2.5),
        "RADO_L": (1450, 1041), "RADI_L": (1262, 1037)}),
    "stbd_rear_quarter": ((1920, 948), (1, -0.35, 0.1), 1.4, 0.5, (0.06, 0.12), {
        "RUDAFT": (72, 385, 2), "FPOST": (287, 133, 3), "RHORN": (214, 217), "RBOTF": (231, 455), "MASTT": (1003, 116, 2), "EXR_R": (1461, 389), "EXF_R": (1616, 367), "FPRL_R": (1397, 409),
        "FPRU_R": (1377, 295), "FPWS_R": (1300, 300), "RGL_R": (1113, 318, 2), "LIFT_R": (478, 418), "STRL_R": (372, 445, 3), "HUBO_R": (1530, 648, 5)}),
    "museum_1990": ((1920, 1280), (1, -0.3, 0.1), 1.3, 0.5, (0.02, 0.02), {
        "SPIN": (1593, 605, 3), "FPOST": (196, 696, 1.5), "RHORN": (134, 775), "RBOTF": (190, 970), "MASTT": (885, 547), "MASTB": (907, 645, 2), "EXR_R": (1360, 693),
        "EXF_R": (1510, 647), "FPRL_R": (1300, 723), "FPRU_R": (1265, 628), "FPWS_R": (1192, 645), "WSL_R": (1130, 658, 1.5), "RGL_R": (1001, 697, 2), "LIFT_R": (407, 899),
        "STRL_R": (317, 936, 3), "HUBO_R": (1463, 931, 2), "TIPF_R": (1890, 661, 3)}),
    "low_front": ((1920, 1278), (1, 0.55, 0.05), 1.5, 0.5, (0.02, 0.02), {
        "SPIN": (1745, 562, 2.5), "EXR_R": (1238, 632), "EXF_R": (1455, 601), "FPRL_R": (1153, 656), "FPRU_R": (1158, 526), "FPWS_R": (1068, 537), "SEAMF_R": (1614, 578), "RGL_R": (873, 568, 2),
        "TIPR_R": (25, 590, 2), "TIPF_R": (248, 530, 3), "GUN_R": (972, 658, 2.5), "RADO_R": (910, 767), "RADI_R": (990, 780), "WELLO_R": (872, 712, 2)}),
    "stbd_low": ((1920, 1280), (1, 0.45, -0.15), 1.3, 0.5, (0.02, 0.02), {
        "SPIN": (1833, 503, 4), "EXR_R": (1304, 598), "EXF_R": (1548, 543), "FPRL_R": (1205, 633), "FPRU_R": (1200, 505), "SEAMF_R": (1710, 508), "WSL_R": (1025, 547, 1.5),
        "WST_R": (1031, 462, 2), "STRL_R": (395, 750, 3), "STRU_R": (286, 656, 1.5), "HTIP_R": (117, 645, 1.5), "HUBO_R": (1266, 957), "GUN_R": (1077, 602, 2.5), "TIPR_R": (14, 470, 2), "TIPF_R": (312, 340, 3),
        "AILIN_R": (477, 687), "RADO_R": (967, 757), "RADI_R": (1040, 775), "WELLO_R": (950, 690, 2)}),
    "front_gear": ((1920, 2077), (0.03, 1, -0.05), 1.0, 0.5, (0.04, 0.2), {
        "SPIN": (998, 835), "SEAMF_R": (797, 907, 2), "SEAMF_L": (1193, 901, 2), "HTIP_R": (621, 967, 2), "HTIP_L": (1313, 962, 2), "GUN_R": (52, 1106, 3), "GUN_L": (1912, 1075, 3),
        "WELLO_R": (156, 1168, 2), "WELLO_L": (1826, 1146, 2), "RADO_R": (510, 1265)}),
    "dg200_flight": ((2346, 1772), (-1, 0.5, -0.12), 2.5, 0.7, (0.05, 0.05), {
        "SPIN": (210, 790, 2), "FPOST": (1950, 695), "RHORN": (2030, 787), "EXR_L": (788, 877), "EXF_L": (547, 832), "SEAMF_L": (372, 801), "WSL_L": (1056, 791, 1.5),
        "WST_L": (1030, 681, 2), "STRL_L": (1950, 1010, 4), "HTIP_L": (2315, 823, 1.5), "TIPR_L": (2005, 612), "TIPF_L": (1748, 545, 3), "RADO_L": (1190, 1003, 2), "RADI_L": (1095, 1058, 3), "WELLO_L": (1228, 915, 2),
        "TW": (1970, 1102, 3)}),
    "dg200_snow": ((1600, 995), (-1, 0.55, 0.0), 1.6, 0.6, (0.05, 0.05), {
        "SPIN": (124, 372), "FPRU_L": (621, 411), "MASTT": (911, 339), "MASTB": (904, 424, 2), "WSL_L": (762, 452, 1.5), "WST_L": (762, 379, 2), "RGL_L": (871, 484, 2), "STRL_L": (1326, 680, 2), "STRU_L": (1428, 600, 2),
        "HTIP_L": (1588, 594, 1.5), "TIPR_L": (1522, 501), "TIPF_L": (1305, 416, 3)}),
    "dg200_above": ((1600, 587), (1, -1.0, 0.45), 2.2, 0.7, (0.08, 0.15), {
        "FPOST": (181, 215), "RHORN": (140, 283), "RBOTF": (158, 468, 2), "WSL_R": (820, 241, 1.5), "WST_R": (806, 177, 2), "RGL_R": (737, 263, 2), "HTIP_R": (377, 410, 1.5),
        "TIPR_R": (1458, 510, 2), "TIPR_L": (243, 118, 2), "TIPF_R": (1557, 456, 3), "TW": (188, 508, 5)}),
}
# Heights above the propeller axis in RAE Fig 5, which draws that axis level. They only set the pitch of the frame.
# The figure squeezes the tail (its rudder is 1.41 times as tall as deep, Fig 11 and the photographs 1.56), so no tail point is used.
FIG5 = {"mm_per_px": 11.496, "axis_y_px": 187, "sigma_m": 0.03, "y_px": {"MASTB": 112, "WSL_R": 146, "RGL_R": 148, "EXF_R": 191, "EXR_R": 192.5}}
HELD = {
    "manston": ((3600, 2100), (-1, 0.0, 0.1), 1.8, 0.7, (0.05, 0.05), {
        "SPIN": (152, 1270, 3), "RUDAFT": (3462, 1040, 2), "FPOST": (3075, 706, 2), "RHORN": (3235, 812), "MASTT": (1768, 768, 2), "EXR_L": (890, 1357), "EXF_L": (500, 1357), "FPRU_L": (1050, 1146), "WSL_L": (1376, 1146, 1.5),
        "WST_L": (1365, 962, 2), "RGL_L": (1640, 1146, 2), "LIFT_L": (2847, 1163), "STRL_L": (3010, 1180, 3), "HTIP_L": (3312, 1032, 2), "TIPR_L": (1445, 1748, 2), "TIPF_L": (926, 1705, 3), "TW": (3077, 1278, 3)}),
}


def main():
    """Writes the picks as data."""
    def photo(key, row, held):
        size, look, focal, sigma, centre, picks = row
        out = {"id": key, "size": list(size), "look": list(look), "focal_start_widths": focal, "focal_log_sigma": sigma, "centre_sigma_widths": list(centre)}
        if held:
            out["held_back"] = True
        out["picks"] = {n: {"px": [p[0], p[1]], "w": p[2] if len(p) > 2 else 1} for n, p in picks.items()}
        return out

    data = {"frame": "x right, y forward, z up, metres; origin at the spinner tip", "pick_sigma_px_at_1920": 2.0,
            "scale": [{"from": "SPIN", "to": "RUDAFT", "metres": 8.76, "sigma": 0.02, "source": "baubeschreibung, overall length"},
                      {"from": "RGL_R", "to": "RHORN", "metres": 4.33, "sigma": 0.03, "source": "manual levelling plan, scaled by its own 4101 mm between levelling points"},
                      {"from": "RHORN", "to": "RUDAFT", "metres": 0.646, "sigma": 0.02, "source": "derived: rudder area 0.58 x 12.61 sq ft and the outline of RAE Fig 11"},
                      {"from": "TIPR_R", "to": "TIPR_L", "axis": 0, "metres": 9.80, "sigma": 0.05, "source": "manual: span 9.90 m, less a tip edge that stands about 0.05 m outside its corners in manston and dg200_above"},
                      {"from": "HTIP_R", "to": "HTIP_L", "axis": 0, "metres": 3.045, "sigma": 0.02, "source": "manual levelling plan 3.04 m and RAE Fig 1 3.055 m; without it the photographs solve to 3.22 +-0.06 m"}],
            # Each photograph sees one side, so a fore-and-aft shear of the wing is hidden in the camera; the measured sweep settles it.
            "sweep": {"from": "GUN_R", "to": "TIPF_R", "aft_per_metre_out": 0.073, "sigma": 0.005, "source": "derived: RAE quarter-chord sweep 1 deg and chords 7.03 and 3.42 ft; the levelling plan scales to 0.072 and RAE Fig 1 to 0.081. The photographs alone do not fix it: 0.04 to 0.073 changes the summed square residual by 6 % and the held-back photograph not at all"},
            "datum": FIG5, "points": {n: {"kind": "centreline" if p[0] == "c" else "pair", "start": list(p[1:])} for n, p in POINTS.items()},
            "photos": [photo(k, r, False) for k, r in P.items()] + [photo(k, r, True) for k, r in HELD.items()]}
    text = json.dumps(data, indent=1)
    with open(DESIGN / "photo_landmarks.json", "w", encoding="utf-8", newline="\n") as f:
        f.write(text + "\n")


if __name__ == "__main__":
    main()
