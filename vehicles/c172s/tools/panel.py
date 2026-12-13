"""Analog 172S fascia and dual controls, referenced to the pilot's panel plane."""

import numpy as np
from surfaces import X, Y, Z, retaining_screw, rounded

# See design/visual.md for source pixels, the offset datum and fitted travel.
DIAL_ORIGIN = np.array([-0.232, 0.599, 0.222])
CASE_DIAMETER = {"ThreeAndOneEighthInch": 0.079375, "TwoAndOneQuarterInch": 0.05715}
SHAPE = [
    (-0.488, 0.156),
    (-0.473, 0.243),
    (-0.438, 0.296),
    (-0.369, 0.328),
    (-0.258, 0.354),
    (-0.144, 0.364),
    (0, 0.368),
]
GLARE_STATIONS = (
    (0.552, 0.996, 0.012),
    (0.560, 1.0, 0.019),
    (0.60, 1.0, 0.018),
    (0.73, 1.015, 0.009),
    (0.851, 0.981, -0.017),
    # Stop inside the contoured sill. A straight extension all the way
    # to the cowling cuts through the outer retainer at both shoulders.
    (0.868, 0.951, -0.032),
)
FASCIA = "Cabin/InstrumentPanel"

# Estimated command travel in metres and radians, from the available clearances
# on the trainer panel. Only the FDM decides the commanded value and direction.
COLUMN_TRAVEL_M = 0.069
WHEEL_TURN_RAD = 1.46
PEDAL_TRAVEL_M = 0.048
POWER_TRAVEL_M = 0.062
FLAP_STEP_M = 0.022
TRIM_POINTER_M = 0.055
TRIM_TURN_RAD = 2 * np.pi


def profile(assembly, part):
    """Boxed panel, rounded brow with recessed grey inserts, separate compass binnacle."""
    top = SHAPE + [(-x, z) for x, z in reversed(SHAPE[:-1])]
    bottom = [(0.457, -0.108), (0.441, -0.120), (-0.441, -0.120), (-0.457, -0.108)]
    body = top + bottom
    part("Shroud").loft([[(x, y, z) for x, z in body] for y in (0.614, 0.703)])
    fascia = [(x * 0.988, z - 0.007) for x, z in top] + [(0.466, 0.019), (-0.466, 0.019)]
    part("Panel").loft([[(x, y, z) for x, z in fascia] for y in (0.607, 0.616)])
    for x in (-0.374, -0.001, 0.177):
        z = np.interp(x, *np.array(top).T)
        part("Charcoal").box((x, 0.6068, (z + 0.012) / 2), (0.002, 0.001, z - 0.027))
    # Extended glare shield skirts the lower edge of the windshield.
    loops = []
    for y, width, dz in GLARE_STATIONS:
        points = [(x * width, y, z + dz) for x, z in top]
        # Upper edge left to right, lower edge right to left.
        loops.append(points + [(x, y, z - 0.022) for x, y, z in reversed(points)])
    part("Shroud").brow(loops)
    part("Yoke").sweep([(x * 0.996, 0.552, z + 0.002) for x, z in top], 0.012, Y, 12)
    part("Charcoal").sweep([(x * 0.99, 0.561, z - 0.011) for x, z in top], 0.004, Y)
    part("Shroud").box((0, 0.642, 0.42), (0.082, 0.084, 0.08), 0.022, 4, bevel=0.007)
    part("HardRubber").box((0, 0.631, 0.388), (0.111, 0.094, 0.014), 0.006)
    for side in (-1, 1):
        part("Fasteners").bar((side * 0.046, 0.608, 0.387), (side * 0.046, 0.608, 0.397), 0.004, 8)
    assembly.display(
        FASCIA + "/Placards/Smoking", (0.248, 0.605, 0.308), 0.115, 0.012, "SMOKING PROHIBITED"
    )


def mount_instrument(assembly, part, path, center, face, case):
    """Leave a recessed well for the moving horizon behind the fixed scale."""
    aperture = face * case.get("aperture", 0)
    assembly.display(path, center, 2 * face, 2 * face, aperture=aperture)
    if case:
        assembly.instruments[path] = case
    if aperture:
        backing = assembly.group(path + "/Well")
        backing("HardRubber").bar(center + 0.002 * Y, center + 0.003 * Y, face, 40)


def knob(part, at, radius, length, marking=None):
    """Steel shaft, ribbed grip and a black centre plug."""
    end = at - Y * length
    part("Fasteners").bar(at + 0.005 * Y, end, 0.0029, 12)
    part("HardRubber").revolve(
        end, Y, [(0, radius * 0.87), (0.001, radius), (0.009, radius), (0.011, radius * 0.8)], 24
    )
    for angle in np.linspace(0, 2 * np.pi, 18, endpoint=False):
        rib = end + radius * (np.cos(angle) * X + np.sin(angle) * Z)
        part("Charcoal").bar(rib + 0.0015 * Y, rib + 0.008 * Y, 0.00032, 4)
    part("Yoke").bar(end, end - 0.0006 * Y, radius * 0.79, 24)
    if marking:
        assembly, path, text = marking
        assembly.display(path, end - 0.00075 * Y, radius * 1.22, radius * 0.72, text)


def dial_cases(assembly, part, pack, equipment):
    """Fixed mounting hardware only. Indicate creates every mark, pointer and moving card."""
    spec = {item["id"]: item for item in pack["instruments"]}
    for layout in pack["layout"]:
        instrument = layout["instrument"]
        case = spec[instrument]
        dx, dz = layout["offset_m"]
        center = DIAL_ORIGIN + dx * X + dz * Z
        radius = 0.5 * CASE_DIAMETER[case["bezel"]]
        face = radius * 0.86
        path = f"{FASCIA}/Instruments/{layout['slot']}/{instrument}"
        assembly_case = equipment["instruments"].get(layout["slot"], {})
        mount_instrument(assembly, part, path, center, face, assembly_case)
        # The removable instrument insert has six bores. An uninterrupted
        # back plate would obscure the altimeter's rotating pressure drums.
        on_insert = layout["slot"].startswith(("top_", "bottom_"))
        if on_insert:
            seat = center + 0.00030 * Y
            x0, x1 = max(-0.139, dx - 0.0475), min(0.139, dx + 0.0475)
            z0, z1 = ((0, 0.095) if dz > 0 else (-0.090, 0))
            edge = np.array([
                DIAL_ORIGIN + 0.00030 * Y + x * X + z * Z
                for x, z in ((x1, z1), (x0, z1), (x0, z0), (x1, z0))
            ])
            part("InstrumentInsert").insert(seat, face * 0.97, edge)
        # Annular dark bezel and a narrow burnished inner lip.
        part("Yoke").revolve(
            center,
            Y,
            [
                (-0.008, face),
                (-0.009, face + 0.001),
                (-0.009, radius - 0.001),
                (-0.007, radius + 0.001),
                (0.009, radius + 0.001),
                (0.009, face),
            ],
            56,
            True,
        )
        part("Charcoal").revolve(
            center,
            Y,
            [
                (-0.007, face - 0.0002),
                (-0.008, face + 0.0005),
                (-0.006, face + 0.0009),
                (-0.001, face - 0.0002),
            ],
            56,
            True,
        )
        part("Retainer").revolve(
            center, Y,
            [(-0.0065, face), (-0.0069, face), (-0.0069, face + 0.00055),
             (-0.0065, face + 0.00055)], 48, True,
        )
        if instrument == "compass":
            continue
        profile_name = assembly_case.get("profile")
        if profile_name == "pictorial-attitude":
            part("Yoke").annulus(center - 0.0001 * Y, face * 0.995, 0.037)
        for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            screw = center + radius * 0.86 * (u * X + v * Z)
            if v < 0 and profile_name == "slaved-hsi":
                label = "CRS" if u < 0 else "HDG"
                knob(part, screw, 0.0062, 0.021, (assembly, f"{FASCIA}/Placards/{label}", label))
            elif (u, v) == (-1, -1) and (
                profile_name == "pictorial-attitude" or instrument == "altimeter"
            ):
                knob(part, screw, 0.0062, 0.021)
            else:
                # Outside the insert the painted fascia sits 8 mm farther forward.
                retaining_screw(part, screw if on_insert else screw + 0.008 * Y)
    # The livery root supplies the lettering on this shared engraved strip.
    plate = np.array([-0.232, 0.605, 0.332])
    part("Yoke").box(plate, (0.060, 0.004, 0.017), 0.002, bevel=0.0008)
    for side in (-1, 1):
        p = plate + 0.026 * side * X
        part("Fasteners").bar(p, p - 0.0025 * Y, 0.00148, 10)
    assembly.display(FASCIA + "/Placards/Registration", plate - 0.0022 * Y, 0.043, 0.014, "REG")
    nav_bays(assembly, part, equipment["navigation"])
    for x in (-0.370, -0.009, 0.187, 0.412):
        top = 0.292 if x == 0.412 else 0.327
        for z in (0.032, 0.152, top):
            part("Fasteners").bar((x, 0.608, z), (x, 0.604, z), 0.004, 10)


def nav_bays(assembly, part, receivers):
    """Fit the declared radio indicators and the separate unpowered ADF."""
    for i, case in enumerate([*receivers, {"offset_m": (0.19, -0.135)}]):
        x, z = case["offset_m"]
        center = DIAL_ORIGIN + x * X + 0.003 * Y + z * Z
        part("Charcoal").box(center, (0.084, 0.012, 0.084), 0.012, 3, bevel=0.002)
        part("Yoke").revolve(
            center,
            Y,
            [
                (-0.012, 0.034),
                (-0.014, 0.036),
                (-0.014, 0.039),
                (-0.011, 0.040),
                (0.003, 0.040),
                (0.003, 0.034),
            ],
            56,
            True,
        )
        if "profile" in case:
            path = f"{FASCIA}/Instruments/{case['slot']}/indicator"
            mount_instrument(assembly, part, path, center - 0.0075 * Y, 0.034, case)
            knob(
                part, center - 0.0325 * (X + Z) - 0.007 * Y, 0.0075, 0.021,
                (assembly, f"{FASCIA}/Placards/Obs{i}", "OBS"),
            )
            for u, v in ((1, -1), (1, 1), (-1, 1)):
                retaining_screw(part, center + 0.034 * (u * X + v * Z) - 0.007 * Y)
            continue
        part("DisplayOff").bar(center, center - 0.007 * Y, 0.0347, 32)
        # An unpowered receiver gets its engraved OBS ring, knob and a
        # positive OFF flag. No invented CDI, bearing or localizer signal.
        for k in range(36):
            angle = np.pi * k / 18
            radial = X * np.sin(angle) + Z * np.cos(angle)
            tip = center + 0.033 * radial - 0.007 * Y
            part("Fasteners").bar(tip, tip - radial * (0.005 if k % 3 == 0 else 0.0025), 0.0007, 4)
        pt = center - 0.032 * X - 0.032 * Z
        part("HardRubber").bar(pt, pt - 0.017 * Y, 0.0077, 12)
        part("Fasteners").bar(pt - 0.017 * Y, pt - 0.018 * Y, 0.0055, 12)
        part("Red").box(center + 0.008 * Z - 0.0075 * Y, (0.032, 0.0015, 0.011), 0.002)
        assembly.display(
            FASCIA + f"/Placards/Nav{i}", center - 0.009 * Z - 0.009 * Y, 0.030, 0.010, "ADF"
        )
        assembly.display(
            FASCIA + f"/Placards/Off{i}", center + 0.008 * Z - 0.009 * Y, 0.021, 0.009, "OFF"
        )
        for dx, dz in ((0.035, 0.035), (0.035, -0.035), (-0.035, 0.035)):
            p = center + dx * X + dz * Z
            part("Fasteners").bar(p - 0.005 * Y, p - 0.007 * Y, 0.0026, 8)


def radio_stack(assembly, part, radios):
    """Two powered NAV heads and the surrounding radio trays."""
    x = 0.088
    part("HardRubber").box((x, 0.606, 0.179), (0.171, 0.016, 0.334), 0.005)
    z = 0.342
    for row, h in enumerate((0.034, 0.058, 0.052, 0.052, 0.035, 0.040, 0.041)):
        z -= h / 2
        part("Radio").box((x, 0.594, z), (0.165, 0.017, h - 0.0018), 0.003, bevel=0.0012)
        if row in (2, 3):
            receiver = radios[row - 2]
            screen = FASCIA + f"/Radios/Head{row - 1}"
            assembly.display(screen, (x - 0.005, 0.581, z + h * 0.163), 0.117, 0.014)
            assembly.instruments[screen] = {"profile": "nav-radio", "receiver": receiver}
            assembly.display(
                FASCIA + f"/Placards/Receiver{row - 1}",
                (x + 0.044, 0.584, z - h * 0.25),
                0.021,
                0.009,
                receiver,
            )
        elif row:
            label = ("", "GPS   NAV   COM", "", "", "ADF", "XPDR", "DME")[row]
            assembly.display(
                FASCIA + f"/Placards/Radio{row}",
                (x - 0.005, 0.581, z + h * 0.160),
                0.076,
                0.009,
                label,
            )
        if row == 0:
            for i in range(9):
                for height in (-0.007, 0.007):
                    part("HardRubber").box(
                        (x - 0.047 + 0.0117 * i, 0.583, z + height), (0.009, 0.006, 0.009), 0.001
                    )
        else:
            part("DisplayOff").box(
                (x - 0.005, 0.584, z + h * 0.163), (0.122, 0.005, h * 0.46), 0.002
            )
            for i in range(5 if row in (2, 3) else 6):
                part("Yoke").box(
                    (x - 0.039 + 0.015 * i, 0.582, z - h * 0.255), (0.011, 0.007, 0.007), 0.001
                )
                part("Fasteners").box(
                    (x - 0.039 + 0.015 * i, 0.578, z - h * 0.255), (0.006, 0.001, 0.001)
                )
        for side in (-1, 1):
            pt = np.array([x + side * 0.066, 0.587, z if not row else z - 0.007])
            part("HardRubber").revolve(
                pt,
                -Y,
                [(0, 0.0088), (0.011, 0.0088), (0.013, 0.0065), (0.021, 0.0065), (0.022, 0.006)],
                12,
            )
            part("Fasteners").box(pt - 0.022 * Y + 0.0035 * Z, (0.001, 0.001, 0.004))
        z -= h / 2


def lower_panel(assembly, part):
    part("Shroud").box((0, 0.608, -0.052), (0.903, 0.027, 0.133), 0.012, bevel=0.004)
    part("HardRubber").box((0, 0.603, -0.120), (0.922, 0.041, 0.019), 0.009)
    part("HardRubber").box((-0.230, 0.600, -0.047), (0.346, 0.016, 0.099), 0.009)
    # Ignition, split master, circuit breakers and bat toggles.
    part("Brushed").bar((-0.418, 0.604, -0.06), (-0.418, 0.587, -0.06), 0.015)
    part("Yoke").bar((-0.418, 0.588, -0.06), (-0.418, 0.584, -0.06), 0.012)
    for i in range(2):
        x = -0.369 + i * 0.018
        part("Red").box((x, 0.584, -0.061), (0.017, 0.02, 0.033), 0.002, bevel=0.001)
    for i in range(9):
        x = -0.324 + i * 0.029
        part("Brushed").bar((x, 0.597, -0.061), (x, 0.586, -0.061), 0.008, 8)
        part("HardRubber").bar((x, 0.587, -0.061), (x, 0.585, -0.061), 0.0055, 8)
        part("Fasteners").bar((x, 0.585, -0.061), (x, 0.569, -0.054), 0.0026, 6)
        part("Selector").box((x, 0.590, -0.080), (0.010, 0.001, 0.0013))
    for i in range(5):
        x = -0.357 + i * 0.024
        part("HardRubber").bar((x, 0.609, 0.044), (x, 0.590, 0.044), 0.008, 10)
        part("Selector").bar((x, 0.590, 0.044), (x, 0.587, 0.044), 0.005, 10)
    assembly.display(
        FASCIA + "/Placards/Lights",
        (-0.304, 0.589, -0.030),
        0.184,
        0.014,
        "MASTER    LIGHTS    AVIONICS",
    )
    assembly.display(
        FASCIA + "/Placards/Power", (0.06, 0.593, -0.022), 0.129, 0.013, "THROT        MIX"
    )
    assembly.display(FASCIA + "/Placards/Trim", (0.157, 0.593, -0.048), 0.042, 0.012, "FLAPS")
    assembly.display(
        FASCIA + "/Placards/Vents", (0.307, 0.593, -0.025), 0.121, 0.013, "AIR    HEAT"
    )
    assembly.display(
        FASCIA + "/Placards/Checklist", (0.273, 0.605, 0.242), 0.125, 0.015, "PASSENGER BRIEF"
    )
    part("Placard").box((0.273, 0.605, 0.194), (0.125, 0.002, 0.076), 0.002)
    for i, text in enumerate(("SEAT BELTS", "DOOR LATCH", "AIR VENTS", "HEADSET", "EXIT HANDLE")):
        assembly.display(
            FASCIA + f"/Placards/Brief{i}", (0.273, 0.603, 0.222 - 0.014 * i), 0.114, 0.014, text
        )
    part("Charcoal").box((0.379, 0.600, 0.206), (0.043, 0.017, 0.054), 0.004)
    part("Yoke").box((0.379, 0.588, 0.206), (0.025, 0.014, 0.042), 0.003, bevel=0.002)
    part("Selector").box((0.379, 0.580, 0.216), (0.012, 0.003, 0.013), 0.003)
    assembly.display(FASCIA + "/Placards/ELT", (0.379, 0.605, 0.246), 0.032, 0.011, "ELT")
    for x, z in ((-0.028, -0.049), (-0.028, -0.092), (0.274, -0.058), (0.342, -0.058)):
        part("Brushed").bar((x, 0.599, z), (x, 0.584, z), 0.010)
        part("Yoke").bar((x, 0.588, z), (x, 0.563, z), 0.013)
        part("Fasteners").bar((x, 0.564, z), (x, 0.562, z), 0.007)


def yoke(assembly, fixed, side):
    name = "Pilot" if side == -1 else "Copilot"
    x = -0.232 if side == -1 else 0.268
    center = np.array([x, 0.365, 0.049])
    joints = [
        ("pitch", center, -Y, COLUMN_TRAVEL_M, True),
        ("roll", center, Y, WHEEL_TURN_RAD, False),
    ]
    group = assembly.group("Cabin/Controls/" + name, "cockpit_control", joints)
    wheel = group("Yoke", "ControlWheel")
    fixed("Charcoal").bar((x, 0.618, 0.049), (x, 0.565, 0.049), 0.024, 20)
    fixed("HardRubber").bar((x, 0.565, 0.049), (x, 0.558, 0.049), 0.017, 20)
    group("Brushed").bar(center, center + 0.292 * Y, 0.0125, 16)
    wheel.box(center - 0.014 * Y, (0.072, 0.080, 0.117), 0.019, 4, bevel=0.008)
    wheel.box(center - 0.050 * Y, (0.057, 0.015, 0.084), 0.016, 3, bevel=0.005)
    # Broad lower bow, inward leaning grip ends and thumb pads.
    for hand in (-1, 1):
        offsets = [
            (0.019, -0.041),
            (0.057, -0.045),
            (0.100, -0.045),
            (0.129, -0.041),
            (0.136, -0.035),
            (0.136, -0.021),
            (0.129, 0.005),
            (0.115, 0.039),
            (0.111, 0.050),
        ]
        path = [center + dx * hand * X + h * Z - 0.014 * Y for dx, h in offsets]
        section = rounded(0.031, 0.030, 0.009, 2)
        wheel.sweep(path, [1.2, 1.0, 0.94, 0.94, 1.0, 1.0, 1.03, 1.16, 1.14], Y, section=section)
        cap = path[-1] + Z * 0.005
        wheel.box(cap, (0.044, 0.050, 0.030), 0.009, 2, bevel=0.004)
        if hand == side:
            group("Red").bar(cap - 0.014 * Z - 0.018 * Y, cap + 0.010 * Z - 0.025 * Y, 0.004, 10)
    # Oval inset on the hub. Keep the emblem plain on both tails.
    badge = center - 0.058 * Y - 0.024 * Z
    t = np.linspace(0, 2 * np.pi, 24, endpoint=False)
    oval = np.outer(0.028 * np.cos(t), X) + np.outer(0.016 * np.sin(t), Z)
    group("Brushed").loft([badge + 0.004 * Y + oval, badge + oval * 1.03, badge + oval - 0.002 * Y])
    group("Placard").cap(badge - 0.0025 * Y + 0.85 * oval)
    for sign in (-1, 1):
        pt = center + 0.021 * sign * X - 0.055 * Y + 0.025 * Z
        group("Fasteners").bar(pt, pt - 0.003 * Y, 0.002, 8)


def trim_scale(assembly, fixed):
    """Coarse elevator trim reference alongside the wheel, on the same command channel."""
    fixed("Charcoal").box((0.027, 0.539, -0.232), (0.100, 0.007, 0.190), 0.010)
    fixed("HardRubber").box((0.015, 0.535, -0.237), (0.009, 0.006, 0.121), 0.004)
    for i in range(-5, 6):
        width = 0.013 if i % 5 == 0 else 0.008
        fixed("Selector").box(
            (0.027 + width * 0.5, 0.534, -0.237 + i * 0.011), (width, 0.003, 0.0018)
        )
    for name, text, z in (
        ("Caption", "ELEV TRIM", -0.151),
        ("Up", "UP", -0.171),
        ("Down", "DN", -0.305),
    ):
        assembly.display(FASCIA + "/Placards/Trim" + name, (0.027, 0.533, z), 0.077, 0.013, text)
    # The 172S adds positive pitch trim to positive trailing-edge-down elevator.
    pointer = assembly.group(
        "Cabin/Controls/TrimPointer",
        "cockpit_control",
        [("trim_elevator", (0, 0, 0), -Z, TRIM_POINTER_M, True)],
    )
    pointer("Selector").box((0.015, 0.530, -0.237), (0.017, 0.011, 0.006), 0.002)


def controls(assembly, fixed):
    for x, channel, finish in ((0.028, "throttle_left", "Yoke"), (0.095, "mixture_left", "Red")):
        center = np.array([x, 0.493, -0.064])
        group = assembly.group(
            "Cabin/Controls/" + channel,
            "cockpit_control",
            [(channel, center, Y, POWER_TRAVEL_M, True)],
        )
        fixed("Brushed").bar((x, 0.596, -0.064), (x, 0.569, -0.064), 0.0145)
        group("Brushed").bar(center, center + 0.11 * Y, 0.006)
        r = 0.020 if finish == "Red" else 0.018
        group(finish).revolve(
            center,
            Y,
            [(-0.024, r * 0.85), (-0.020, r), (-0.006, r), (0, r * 0.60), (0.010, r * 0.6)],
            20,
        )
        if finish == "Red":
            for i in range(8):
                a = i * np.pi / 4
                p = center + (X * np.cos(a) + Z * np.sin(a)) * 0.019
                group(finish).bar(p - 0.018 * Y, p - 0.005 * Y, 0.0025, 6)
            group("Brushed").bar(center - 0.024 * Y, center - 0.027 * Y, 0.010)
    # The simulator supplies a coarse selector command and a continuous pitch trim.
    fixed("HardRubber").box((0.199, 0.588, -0.052), (0.021, 0.018, 0.089), 0.006)
    flap = assembly.group(
        "Cabin/Controls/Flap",
        "cockpit_control",
        [("flap_selector", (0, 0, 0), -Z, FLAP_STEP_M, True)],
    )
    flap("Fasteners").bar((0.199, 0.591, -0.020), (0.199, 0.539, -0.020), 0.004)
    flap("Selector").box((0.199, 0.543, -0.020), (0.042, 0.022, 0.012), 0.004, bevel=0.003)
    fixed("Shroud").box((0.020, 0.599, -0.300), (0.177, 0.117, 0.366), 0.014, bevel=0.008)
    wheel = np.array([-0.032, 0.550, -0.237])
    trim = assembly.group(
        "Cabin/Controls/Trim",
        "cockpit_control",
        [("trim_elevator", wheel, X, TRIM_TURN_RAD, False)],
    )
    trim("Yoke").bar(wheel - 0.011 * X, wheel + 0.011 * X, 0.080, 36)
    for a in np.arange(24) * np.pi / 12:
        p = wheel + 0.079 * (np.cos(a) * Y + np.sin(a) * Z)
        trim("HardRubber").bar(p - 0.011 * X, p + 0.011 * X, 0.004, 6)
    trim_scale(assembly, fixed)


def pedals(assembly):
    for side in (-1, 1):
        name = "Left" if side < 0 else "Right"
        pedal = assembly.group(
            "Cabin/Controls/" + name + "Pedals",
            "cockpit_control",
            [("yaw", (0, 0, 0), Y, PEDAL_TRAVEL_M * side, True)],
        )
        for pilot in (-0.232, 0.268):
            center = np.array([pilot + side * 0.067, 0.657, -0.308])
            pedal("Charcoal").box(center, (0.105, 0.023, 0.162), 0.012, bevel=0.004)
            pedal("Forging").bar(center + 0.012 * Y, center + 0.094 * Y - 0.179 * Z, 0.014)
            for dx in (-0.031, 0, 0.031):
                for dz in (-0.054, -0.018, 0.018, 0.054):
                    p = center + dx * X + dz * Z - 0.013 * Y
                    pedal("HardRubber").box(p, (0.025, 0.007, 0.029), 0.003, 1, bevel=0.001)


def build(assembly, pack, equipment):
    fixed = assembly.group(FASCIA)
    profile(assembly, fixed)
    dial_cases(assembly, fixed, pack, equipment)
    radio_stack(assembly, fixed, equipment["radios"])
    lower_panel(assembly, fixed)
    for side in (-1, 1):
        yoke(assembly, fixed, side)
    controls(assembly, fixed)
    pedals(assembly)
