"""1982-1987 Cessna 172P Skyhawk II / Reims F172P analog panel and dual controls."""

import numpy as np
from surfaces import X, Y, Z, fair_curve, retaining_screw, rounded

# Shared C172-family instrument origin in USD model metres (+X starboard, +Y forward, +Z up).
DIAL_ORIGIN = np.array([-0.232, 0.599, 0.222])
CASE_DIAMETER = {"ThreeAndOneEighthInch": 0.079375, "TwoAndOneQuarterInch": 0.05715}

# Anchor half-profile of the panel upper arch, mirrored and faired to 64 spanwise segments.
SHAPE_HALF = [
    (-0.488, 0.156),
    (-0.473, 0.243),
    (-0.438, 0.296),
    (-0.369, 0.328),
    (-0.258, 0.354),
    (-0.144, 0.364),
    (0.0, 0.368),
]
SPAN_SEGMENTS = 72

# Chordwise glare-shield stations (y, width_scale, dz). Terminates at Y = 0.868 m
# inside the contoured windscreen sill so it never pierces the outer cowl apron.
GLARE_KNOTS = np.array(
    [
        (0.552, 0.996, 0.012),
        (0.560, 1.000, 0.019),
        (0.600, 1.000, 0.018),
        (0.730, 1.015, 0.009),
        (0.851, 0.981, -0.017),
        (0.868, 0.951, -0.032),
    ],
    dtype=float,
)
GLARE_SAMPLES_Y = 14
FASCIA = "Cabin/InstrumentPanel"

# Estimated control command travel in metres and radians.
COLUMN_TRAVEL_M = 0.069
WHEEL_TURN_RAD = 1.46
PEDAL_TRAVEL_M = 0.048
POWER_TRAVEL_M = 0.062
FLAP_STEP_M = 0.022
TRIM_POINTER_M = 0.055
TRIM_TURN_RAD = 2 * np.pi


def smooth_top_curve():
    """Return a symmetric 73-point (72-segment) C1-fair arch curve with smooth shoulder density."""
    full = SHAPE_HALF + [(-x, z) for x, z in reversed(SHAPE_HALF[:-1])]
    dense = fair_curve(full, 321)
    # Weight arc-length by turning angle so tight shoulder corners stay < 5 deg per segment.
    seg = np.diff(dense, axis=0)
    lengths = np.linalg.norm(seg, axis=1)
    dirs = seg / lengths[:, None]
    turn = np.arccos(np.clip((dirs[:-1] * dirs[1:]).sum(axis=1), -1.0, 1.0))
    vertex_turn = np.concatenate(([turn[0]], turn, [turn[-1]]))
    edge_weight = lengths + 0.08 * 0.5 * (vertex_turn[:-1] + vertex_turn[1:])
    cum = np.concatenate(([0.0], np.cumsum(edge_weight)))
    targets = np.linspace(0.0, cum[-1], SPAN_SEGMENTS + 1)
    sampled = np.column_stack(
        [np.interp(targets, cum, dense[:, c]) for c in range(dense.shape[1])]
    )
    mirrored = sampled[::-1] * np.array([-1.0, 1.0])
    sym = 0.5 * (sampled + mirrored)
    sym[SPAN_SEGMENTS // 2, 0] = 0.0
    return sym


def smooth_glare_stations():
    """Return chordwise (y, width_scale, dz) samples smoothly fairing the glare shield."""
    return fair_curve(GLARE_KNOTS, GLARE_SAMPLES_Y)


TOP_CURVE = smooth_top_curve()
GLARE_STATIONS = smooth_glare_stations()


def arch_height(x):
    """Evaluate the smooth arch z(x) on the faired 64-segment curve."""
    return np.interp(x, TOP_CURVE[:, 0], TOP_CURVE[:, 1])


def profile(assembly, part):
    """Smooth arched panel body, Royalite fascia, 64-segment vinyl brow, compass binnacle."""
    top = [(float(x), float(z)) for x, z in TOP_CURVE]
    bottom = [(0.457, -0.108), (0.441, -0.120), (-0.441, -0.120), (-0.457, -0.108)]
    body = top + bottom
    part("Shroud").loft([[(x, y, z) for x, z in body] for y in (0.614, 0.703)])

    fascia = [(x * 0.988, z - 0.007) for x, z in top] + [(0.466, 0.019), (-0.466, 0.019)]
    part("Panel").loft([[(x, y, z) for x, z in fascia] for y in (0.607, 0.616)])

    # Crisp dark vertical trim seams dividing flight cluster, avionics rack, and right panel.
    for x in (-0.374, -0.001, 0.177):
        z = float(arch_height(x))
        part("Charcoal").box((x, 0.6068, (z + 0.012) / 2), (0.0022, 0.0012, z - 0.027))

    # Smooth 72-segment x 14-station glare shield with integrated rolled bullnose front lip.
    bullnose = np.array(
        [
            (0.541, 0.994, 0.002),
            (0.543, 0.995, 0.009),
            (0.547, 0.996, 0.015),
            (0.552, 0.998, 0.019),
            (0.558, 1.000, 0.020),
        ],
        dtype=float,
    )
    deck = np.vstack((bullnose, GLARE_STATIONS[1:]))
    loops = []
    for y, width, dz in deck:
        points = [(x * width, y, z + dz) for x, z in top]
        thickness = 0.014 if y < 0.546 else 0.022
        loops.append(points + [(x, y, z - thickness) for x, y, z in reversed(points)])
    part("Shroud").brow(loops)

    # Smooth padded vinyl rollover front brow lip (72 spanwise segments x 16 cross-section).
    lip_section = rounded(0.022, 0.023, 0.0105, 4)
    part("Yoke").sweep(
        [(x * 0.995, 0.547, z + 0.002) for x, z in top],
        1.0,
        Y,
        section=lip_section,
    )
    # Recessed underside shadow welt tucked beneath the rolled brow lip.
    part("Charcoal").sweep([(x * 0.990, 0.561, z - 0.011) for x, z in top], 0.0042, Y, 10)

    # Sculpted glare-shield magnetic compass binnacle with beveled face collar & fasteners.
    part("Shroud").box((0.0, 0.642, 0.420), (0.084, 0.086, 0.082), 0.024, 5, bevel=0.008)
    part("HardRubber").box((0.0, 0.631, 0.388), (0.114, 0.096, 0.014), 0.006, 3, bevel=0.002)
    part("Charcoal").box((0.0, 0.595, 0.376), (0.056, 0.004, 0.015), 0.002)
    part("Placard").box((0.0, 0.593, 0.376), (0.048, 0.0015, 0.010), 0.001)
    for side in (-1, 1):
        part("Fasteners").bar(
            (side * 0.046, 0.608, 0.387), (side * 0.046, 0.608, 0.397), 0.004, 10
        )

    # 1980s Cessna 172P O-320 limitation and passenger placards.
    assembly.display(
        FASCIA + "/Placards/Smoking", (0.248, 0.605, 0.308), 0.115, 0.012, "SMOKING PROHIBITED"
    )
    assembly.display(
        FASCIA + "/Placards/EngineSpec",
        (0.273, 0.605, 0.276),
        0.136,
        0.012,
        "O-320 160 HP 2700 RPM",
    )


def mount_instrument(assembly, path, center, face, case):
    """Leave a recessed well for the moving horizon behind the fixed scale."""
    aperture = face * case.get("aperture", 0)
    assembly.display(path, center, 2 * face, 2 * face, aperture=aperture)
    if case:
        assembly.instruments[path] = case
    if aperture:
        backing = assembly.group(path + "/Well")
        backing("HardRubber").bar(center + 0.002 * Y, center + 0.003 * Y, face, 48)


def knob(part, at, radius, length, marking=None):
    """Steel shaft, ribbed knurled grip and a dark centre plug."""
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


def concentric_radio_knob(part, pt, outer_r=0.0092, inner_r=0.0058):
    """Dual-concentric knurled MHz/kHz tuning knob for vintage 1980s NAV/COM heads."""
    part("Charcoal").revolve(
        pt,
        -Y,
        [(0.0, outer_r * 1.04), (0.002, outer_r * 1.04), (0.0025, outer_r * 0.94)],
        20,
    )
    part("HardRubber").revolve(
        pt,
        -Y,
        [
            (0.002, outer_r * 0.95),
            (0.003, outer_r),
            (0.0115, outer_r),
            (0.0125, outer_r * 0.84),
        ],
        24,
    )
    for angle in np.linspace(0, 2 * np.pi, 16, endpoint=False):
        rib = pt + outer_r * (np.cos(angle) * X + np.sin(angle) * Z)
        part("Charcoal").bar(rib - 0.003 * Y, rib - 0.011 * Y, 0.00034, 4)
    part("Brushed").bar(pt - 0.011 * Y, pt - 0.0135 * Y, inner_r * 0.85, 16)
    part("HardRubber").revolve(
        pt,
        -Y,
        [
            (0.013, inner_r * 0.92),
            (0.014, inner_r),
            (0.0225, inner_r),
            (0.0235, inner_r * 0.82),
        ],
        20,
    )
    for angle in np.linspace(0, 2 * np.pi, 12, endpoint=False):
        rib = pt + inner_r * (np.cos(angle) * X + np.sin(angle) * Z)
        part("Charcoal").bar(rib - 0.0145 * Y, rib - 0.022 * Y, 0.00028, 4)
    part("Fasteners").bar(pt - 0.0235 * Y, pt - 0.0242 * Y, inner_r * 0.62, 16)


def dial_cases(assembly, part, pack, equipment):
    """Fixed 3D instrument cases, 72-seg turned bezels, and flat glass crystals."""
    glass = assembly.group(FASCIA + "/Glass", "cabin_glass")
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
        mount_instrument(assembly, path, center, face, assembly_case)

        on_insert = layout["slot"].startswith(("top_", "bottom_"))
        if on_insert:
            seat = center + 0.00030 * Y
            x0, x1 = max(-0.139, dx - 0.0475), min(0.139, dx + 0.0475)
            z0, z1 = (0, 0.095) if dz > 0 else (-0.090, 0)
            edge = np.array(
                [
                    DIAL_ORIGIN + 0.00030 * Y + x * X + z * Z
                    for x, z in ((x1, z1), (x0, z1), (x0, z0), (x1, z0))
                ]
            )
            part("InstrumentInsert").insert(seat, face * 0.97, edge)

        # 72-segment multi-stepped turned AnodizedBlack bezel + burnished inner retainer.
        part("AnodizedBlack").revolve(
            center,
            Y,
            [
                (-0.0085, face),
                (-0.0098, face + 0.0012),
                (-0.0098, radius - 0.0012),
                (-0.0072, radius + 0.0012),
                (0.0090, radius + 0.0012),
                (0.0090, face),
            ],
            72,
            True,
        )
        part("Charcoal").revolve(
            center,
            Y,
            [
                (-0.0074, face - 0.0002),
                (-0.0084, face + 0.0006),
                (-0.0060, face + 0.0010),
                (-0.0010, face - 0.0002),
            ],
            72,
            True,
        )
        part("Retainer").revolve(
            center,
            Y,
            [
                (-0.0066, face),
                (-0.0071, face),
                (-0.0071, face + 0.00060),
                (-0.0066, face + 0.00060),
            ],
            72,
            True,
        )
        # Flat instrument cover crystal seated at -0.0062 Y (clear of Indicate plates/hubs).
        glass("CoverGlass").dial(center - 0.0062 * Y, face * 0.995)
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
                retaining_screw(part, screw if on_insert else screw + 0.008 * Y)

    # Riveted engraved registration plate; each tail root overrides sim:placard.
    plate = np.array([-0.232, 0.605, 0.332])
    part("Yoke").box(plate, (0.064, 0.004, 0.017), 0.002, bevel=0.0008)
    for side in (-1, 1):
        p = plate + 0.028 * side * X
        part("Fasteners").bar(p, p - 0.0025 * Y, 0.00148, 10)
    assembly.display(FASCIA + "/Placards/Registration", plate - 0.0022 * Y, 0.046, 0.014, "REG")

    nav_bays(assembly, part, equipment["navigation"])

    # Royalite panel perimeter fasteners.
    for x in (-0.370, -0.009, 0.187, 0.412):
        top_z = 0.292 if x == 0.412 else 0.327
        for z in (0.032, 0.152, top_z):
            part("Fasteners").bar((x, 0.608, z), (x, 0.604, z), 0.004, 10)


def nav_bays(assembly, part, receivers):
    """Fit NAV1 VOR/ILS, NAV2 VOR/LOC, and unpowered vintage ADF indicator."""
    glass = assembly.group(FASCIA + "/Glass", "cabin_glass")
    for i, case in enumerate([*receivers, {"offset_m": (0.19, -0.135)}]):
        x, z = case["offset_m"]
        center = DIAL_ORIGIN + x * X + 0.003 * Y + z * Z
        part("Charcoal").box(center, (0.084, 0.012, 0.084), 0.012, 3, bevel=0.002)
        part("AnodizedBlack").revolve(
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
            72,
            True,
        )
        glass("CoverGlass").dial(center - 0.0135 * Y, 0.0338)
        if "profile" in case:
            path = f"{FASCIA}/Instruments/{case['slot']}/indicator"
            mount_instrument(assembly, path, center - 0.0075 * Y, 0.034, case)
            knob(
                part,
                center - 0.0325 * (X + Z) - 0.007 * Y,
                0.0075,
                0.021,
                (assembly, f"{FASCIA}/Placards/Obs{i}", "OBS"),
            )
            for u, v in ((1, -1), (1, 1), (-1, 1)):
                retaining_screw(part, center + 0.034 * (u * X + v * Z) - 0.007 * Y)
            continue

        part("DisplayOff").bar(center, center - 0.007 * Y, 0.0347, 36)
        for k in range(36):
            angle = np.pi * k / 18
            radial = X * np.sin(angle) + Z * np.cos(angle)
            tip = center + 0.033 * radial - 0.007 * Y
            part("Fasteners").bar(
                tip, tip - radial * (0.005 if k % 3 == 0 else 0.0025), 0.0007, 4
            )
        knob(part, center - 0.032 * (X + Z) - 0.007 * Y, 0.0072, 0.019)
        part("Red").box(center + 0.008 * Z - 0.0075 * Y, (0.032, 0.0015, 0.011), 0.002)
        assembly.display(
            FASCIA + f"/Placards/Nav{i}", center - 0.009 * Z - 0.009 * Y, 0.030, 0.010, "ADF"
        )
        assembly.display(
            FASCIA + f"/Placards/Off{i}", center + 0.008 * Z - 0.009 * Y, 0.021, 0.009, "OFF"
        )
        for u, v in ((1, -1), (1, 1), (-1, 1)):
            retaining_screw(part, center + 0.034 * (u * X + v * Z) - 0.007 * Y)


def radio_stack(assembly, part, radios):
    """Vintage 1980s Cessna 172P avionics stack: Audio, NAV/COM 1 & 2, ADF, XPDR, DME."""
    x = 0.088
    # Recessed black aluminum avionics rack surround.
    part("HardRubber").box((x, 0.606, 0.184), (0.172, 0.016, 0.324), 0.005, bevel=0.002)
    z = 0.342
    rows = (
        ("audio", 0.038),
        ("nav1", 0.058),
        ("nav2", 0.058),
        ("adf", 0.048),
        ("xpdr", 0.052),
        ("dme", 0.048),
    )
    for kind, h in rows:
        z -= h / 2
        part("Radio").box((x, 0.594, z), (0.165, 0.017, h - 0.0022), 0.003, bevel=0.0014)
        # Subtle brushed faceplate divider rail between vintage Silver Crown / ARC trays.
        part("Brushed").box((x, 0.5855, z + h / 2 - 0.0014), (0.161, 0.0012, 0.0012))

        if kind == "audio":
            # Marker-beacon indicator jewels (Outer blue, Middle amber, Inner white).
            for idx, jewel in enumerate(("JewelBlue", "JewelAmber", "JewelWhite")):
                jx = x - 0.068 + idx * 0.013
                part("Brushed").bar((jx, 0.588, z), (jx, 0.583, z), 0.0050, 12)
                part(jewel).bar((jx, 0.584, z), (jx, 0.581, z), 0.0038, 12)
            # Audio selector toggle/push switches in upper and lower rows.
            for i in range(7):
                sx = x - 0.028 + 0.0125 * i
                for dz in (-0.008, 0.008):
                    part("HardRubber").box((sx, 0.583, z + dz), (0.0085, 0.006, 0.0085), 0.001)
                    part("Fasteners").box((sx, 0.579, z + dz), (0.004, 0.001, 0.002))
            # Rotary speaker/phone selector knob on starboard end.
            concentric_radio_knob(part, np.array([x + 0.068, 0.586, z]), 0.0075, 0.0046)

        elif kind in ("nav1", "nav2"):
            idx = 0 if kind == "nav1" else 1
            receiver = radios[idx]
            screen = FASCIA + f"/Radios/Head{idx + 1}"
            part("DisplayOff").box((x - 0.004, 0.5845, z + h * 0.165), (0.124, 0.005, h * 0.42), 0.002)
            assembly.display(screen, (x - 0.004, 0.581, z + h * 0.165), 0.118, 0.015)
            assembly.instruments[screen] = {"profile": "nav-radio", "receiver": receiver}
            assembly.display(
                FASCIA + f"/Placards/Receiver{idx + 1}",
                (x + 0.044, 0.584, z - h * 0.25),
                0.022,
                0.009,
                receiver,
            )
            # Vintage flip-flop frequency transfer buttons and volume/ident controls.
            for bx in (-0.036, -0.018, 0.002, 0.020):
                part("Yoke").box((x + bx, 0.582, z - h * 0.24), (0.012, 0.007, 0.008), 0.001)
                part("Selector").box((x + bx, 0.578, z - h * 0.24), (0.006, 0.001, 0.0015))
            # Dual-concentric MHz/kHz knurled tuning knobs on both COM and NAV sides.
            for side in (-1, 1):
                concentric_radio_knob(part, np.array([x + side * 0.066, 0.586, z - 0.006]))

        elif kind == "xpdr":
            # Vintage KT-76A / RT-359A transponder with 4 mechanical squawk knobs & reply jewel.
            part("DisplayOff").box((x - 0.006, 0.5845, z + 0.010), (0.098, 0.005, 0.015), 0.002)
            assembly.display(
                FASCIA + "/Placards/RadioXpdr", (x - 0.006, 0.581, z + 0.010), 0.070, 0.009, "XPDR"
            )
            # Four mechanical octal squawk tuning knobs along the bottom.
            for i in range(4):
                kx = x - 0.036 + i * 0.020
                pt = np.array([kx, 0.586, z - 0.011])
                part("HardRubber").revolve(
                    pt, -Y, [(0.0, 0.0068), (0.012, 0.0068), (0.013, 0.0056)], 16
                )
                part("Fasteners").bar(pt - 0.0125 * Y, pt - 0.0135 * Y, 0.0038, 12)
            # Mode rotary selector on left and IDENT button + amber reply jewel on right.
            concentric_radio_knob(part, np.array([x - 0.066, 0.586, z - 0.004]), 0.0082, 0.0050)
            part("HardRubber").box((x + 0.056, 0.582, z - 0.010), (0.013, 0.008, 0.010), 0.002)
            part("Brushed").bar((x + 0.058, 0.586, z + 0.010), (x + 0.058, 0.582, z + 0.010), 0.0048, 12)
            part("JewelAmber").bar((x + 0.058, 0.582, z + 0.010), (x + 0.058, 0.579, z + 0.010), 0.0036, 12)

        else:
            label = "ADF" if kind == "adf" else "DME"
            part("DisplayOff").box((x - 0.005, 0.5845, z + h * 0.16), (0.120, 0.005, h * 0.42), 0.002)
            assembly.display(
                FASCIA + f"/Placards/Radio{label}",
                (x - 0.005, 0.581, z + h * 0.16),
                0.072,
                0.009,
                label,
            )
            for i in range(5):
                bx = x - 0.036 + i * 0.016
                part("Yoke").box((bx, 0.582, z - h * 0.25), (0.011, 0.007, 0.007), 0.001)
                part("Fasteners").box((bx, 0.578, z - h * 0.25), (0.005, 0.001, 0.001))
            for side in (-1, 1):
                concentric_radio_knob(part, np.array([x + side * 0.066, 0.586, z - 0.006]), 0.0084, 0.0052)

        z -= h / 2


def lower_panel(assembly, part):
    """1980s C172P lower switch/breaker subpanel: keyed mag, manual primer, split master, switches."""
    # Main subpanel box and smooth rolled lower knee bolster.
    part("Shroud").box((0.0, 0.608, -0.052), (0.903, 0.027, 0.133), 0.012, 4, bevel=0.004)
    part("HardRubber").box((0.0, 0.603, -0.120), (0.922, 0.041, 0.019), 0.009, 4, bevel=0.003)
    part("HardRubber").box((-0.230, 0.600, -0.047), (0.370, 0.016, 0.099), 0.009, 3)

    # Keyed rotary magneto/starter switch (OFF-R-L-BOTH-START) with brass key.
    part("Brushed").bar((-0.422, 0.604, -0.060), (-0.422, 0.586, -0.060), 0.0145, 16)
    part("Yoke").bar((-0.422, 0.587, -0.060), (-0.422, 0.581, -0.060), 0.011, 16)
    part("Brass").box((-0.422, 0.571, -0.060), (0.0035, 0.022, 0.016), 0.002, bevel=0.0006)

    # 1980s carbureted C172P manual engine primer plunger beside the ignition switch.
    part("Brushed").bar((-0.388, 0.602, -0.060), (-0.388, 0.587, -0.060), 0.0095, 16)
    part("Fasteners").bar((-0.388, 0.587, -0.060), (-0.388, 0.569, -0.060), 0.0042, 12)
    part("Brushed").revolve(
        np.array([-0.388, 0.569, -0.060]),
        Y,
        [(-0.009, 0.0095), (-0.007, 0.0110), (-0.001, 0.0110), (0.0, 0.0085)],
        20,
    )
    assembly.display(FASCIA + "/Placards/Primer", (-0.388, 0.590, -0.036), 0.040, 0.009, "PRIMER")

    # Red split ALT / BAT rocker master switch.
    for i in range(2):
        sx = -0.354 + i * 0.018
        part("Red").box((sx, 0.584, -0.061), (0.0165, 0.020, 0.033), 0.002, bevel=0.0012)
        part("Charcoal").box((sx, 0.574, -0.061), (0.012, 0.0015, 0.002))

    # 7 classic 1980s Cessna bat-handle toggle switches (BCN, LAND, TAXI, NAV, STRB, PITOT, AVION).
    for i in range(7):
        sx = -0.312 + i * 0.0285
        part("Chrome").bar((sx, 0.597, -0.056), (sx, 0.586, -0.056), 0.0075, 10)
        part("HardRubber").bar((sx, 0.587, -0.056), (sx, 0.584, -0.056), 0.0052, 10)
        part("Chrome").bar((sx, 0.584, -0.056), (sx, 0.568, -0.049), 0.0025, 8)
        part("Selector").box((sx, 0.590, -0.074), (0.010, 0.001, 0.0013))

    # Row of 10 push-pull thermal circuit breakers along lower-left subpanel & upper aux row.
    for i in range(10):
        bx = -0.355 + i * 0.022
        part("HardRubber").bar((bx, 0.597, -0.092), (bx, 0.586, -0.092), 0.0062, 10)
        part("Selector").bar((bx, 0.586, -0.092), (bx, 0.583, -0.092), 0.0038, 10)
    for i in range(5):
        bx = -0.357 + i * 0.024
        part("HardRubber").bar((bx, 0.609, 0.044), (bx, 0.590, 0.044), 0.0080, 12)
        part("Selector").bar((bx, 0.590, 0.044), (bx, 0.587, 0.044), 0.0050, 12)

    # Parking brake T-handle tucked under the far-left lower knee bolster.
    part("Fasteners").bar((-0.340, 0.605, -0.144), (-0.340, 0.556, -0.144), 0.0038, 10)
    part("Yoke").box((-0.340, 0.553, -0.144), (0.052, 0.012, 0.013), 0.004, bevel=0.002)

    # 1980s Cessna 172P lower subpanel placards.
    assembly.display(
        FASCIA + "/Placards/Lights",
        (-0.240, 0.590, -0.028),
        0.210,
        0.012,
        "MASTER   LIGHTS   AVIONICS",
    )
    assembly.display(
        FASCIA + "/Placards/Power",
        (0.032, 0.593, -0.022),
        0.180,
        0.012,
        "CARB HEAT  THROT  MIX",
    )
    assembly.display(
        FASCIA + "/Placards/Trim", (0.199, 0.591, -0.013), 0.056, 0.010, "FLAPS 0-30"
    )
    assembly.display(
        FASCIA + "/Placards/Vents", (0.310, 0.593, -0.025), 0.121, 0.012, "AIR    HEAT"
    )

    # Right-panel passenger brief card, ELT remote switch, and 1980s map/glove box door.
    assembly.display(
        FASCIA + "/Placards/Checklist", (0.273, 0.605, 0.242), 0.125, 0.014, "PASSENGER BRIEF"
    )
    part("Placard").box((0.273, 0.605, 0.194), (0.125, 0.002, 0.076), 0.002)
    for i, text in enumerate(("SEAT BELTS", "DOOR LATCH", "AIR VENTS", "HEADSET", "EXIT HANDLE")):
        assembly.display(
            FASCIA + f"/Placards/Brief{i}", (0.273, 0.603, 0.222 - 0.014 * i), 0.114, 0.013, text
        )
    part("Charcoal").box((0.379, 0.600, 0.206), (0.043, 0.017, 0.054), 0.004)
    part("Yoke").box((0.379, 0.588, 0.206), (0.025, 0.014, 0.042), 0.003, bevel=0.002)
    part("Selector").box((0.379, 0.580, 0.216), (0.012, 0.003, 0.013), 0.003)
    assembly.display(FASCIA + "/Placards/ELT", (0.379, 0.605, 0.246), 0.032, 0.011, "ELT")

    # Right-side glove/map box door clear of copilot yoke collar (x >= 0.301, z >= 0.080).
    part("Charcoal").box((0.356, 0.604, 0.114), (0.110, 0.006, 0.068), 0.006)
    part("Panel").box((0.356, 0.601, 0.114), (0.104, 0.005, 0.062), 0.005, bevel=0.0015)
    part("Brushed").bar((0.356, 0.599, 0.132), (0.356, 0.594, 0.132), 0.0068, 16)
    part("Fasteners").bar((0.356, 0.594, 0.132), (0.356, 0.592, 0.132), 0.0046, 16)

    # Cabin Air & Cabin Heat push-pull knobs on lower-right subpanel.
    for x in (0.278, 0.342):
        part("Brushed").bar((x, 0.599, -0.060), (x, 0.584, -0.060), 0.010, 14)
        part("Yoke").bar((x, 0.588, -0.060), (x, 0.563, -0.060), 0.013, 18)
        part("Fasteners").bar((x, 0.564, -0.060), (x, 0.562, -0.060), 0.007, 14)


def yoke(assembly, fixed, side):
    """Smooth sculpted 1980s Cessna ram's-horn control wheel, shaft, and accordion boot."""
    name = "Pilot" if side == -1 else "Copilot"
    x = -0.232 if side == -1 else 0.268
    center = np.array([x, 0.365, 0.049])
    joints = [
        ("pitch", center, -Y, COLUMN_TRAVEL_M, True),
        ("roll", center, Y, WHEEL_TURN_RAD, False),
    ]
    group = assembly.group("Cabin/Controls/" + name, "cockpit_control", joints)
    wheel = group("Yoke", "ControlWheel")

    # Panel collar and ribbed rubber dust boot around the sliding steel shaft.
    fixed("Charcoal").bar((x, 0.618, 0.049), (x, 0.568, 0.049), 0.025, 24)
    fixed("HardRubber").revolve(
        np.array([x, 0.568, 0.049]),
        -Y,
        [
            (0.0, 0.023),
            (0.004, 0.017),
            (0.008, 0.021),
            (0.012, 0.016),
            (0.016, 0.019),
            (0.020, 0.015),
        ],
        24,
    )
    group("Chrome").bar(center, center + 0.292 * Y, 0.0125, 20)
    wheel.box(center - 0.014 * Y, (0.072, 0.080, 0.117), 0.020, 5, bevel=0.008)
    wheel.box(center - 0.050 * Y, (0.057, 0.015, 0.084), 0.016, 4, bevel=0.005)

    # Smooth 24-segment faired ram's-horn bows and contoured grip pads.
    for hand in (-1, 1):
        knots = np.array(
            [
                (0.019, -0.041),
                (0.057, -0.045),
                (0.100, -0.045),
                (0.129, -0.041),
                (0.136, -0.035),
                (0.136, -0.021),
                (0.129, 0.005),
                (0.115, 0.039),
                (0.111, 0.050),
            ],
            dtype=float,
        )
        smooth_xy = fair_curve(knots, 25)
        path = [center + dx * hand * X + h * Z - 0.014 * Y for dx, h in smooth_xy]
        u = np.linspace(0.0, 1.0, len(path))
        scales = np.interp(
            u,
            np.linspace(0.0, 1.0, 9),
            [1.20, 1.00, 0.94, 0.94, 1.00, 1.00, 1.04, 1.15, 1.13],
        )
        section = rounded(0.031, 0.030, 0.010, 3)
        wheel.sweep(path, scales, Y, section=section)
        cap = path[-1] + Z * 0.005
        wheel.box(cap, (0.044, 0.050, 0.030), 0.010, 3, bevel=0.004)
        if hand == side:
            group("Red").bar(
                cap - 0.014 * Z - 0.018 * Y, cap + 0.010 * Z - 0.025 * Y, 0.0042, 12
            )

    # Brushed oval hub medallion surround.
    badge = center - 0.058 * Y - 0.024 * Z
    t = np.linspace(0, 2 * np.pi, 32, endpoint=False)
    oval = np.outer(0.028 * np.cos(t), X) + np.outer(0.016 * np.sin(t), Z)
    group("Brushed").loft(
        [badge + 0.004 * Y + oval, badge + oval * 1.03, badge + oval - 0.002 * Y]
    )
    group("Placard").cap(badge - 0.0025 * Y + 0.85 * oval)
    for sign in (-1, 1):
        pt = center + 0.021 * sign * X - 0.055 * Y + 0.025 * Z
        group("Fasteners").bar(pt, pt - 0.003 * Y, 0.002, 8)


def trim_scale(assembly, fixed):
    """Elevator trim takeoff-band indicator alongside the pedestal trim wheel."""
    fixed("Charcoal").box((0.027, 0.539, -0.232), (0.100, 0.007, 0.190), 0.010, 3)
    fixed("HardRubber").box((0.015, 0.535, -0.237), (0.009, 0.006, 0.121), 0.004, 2)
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
    pointer = assembly.group(
        "Cabin/Controls/TrimPointer",
        "cockpit_control",
        [("trim_elevator", (0, 0, 0), -Z, TRIM_POINTER_M, True)],
    )
    pointer("Selector").box((0.015, 0.530, -0.237), (0.017, 0.011, 0.006), 0.002)


def controls(assembly, fixed):
    """Carb heat, throttle, mixture, 1980s 0-30° split-flap quadrant, trim wheel, fuel selector."""
    # Carburetor heat pull-knob immediately left of throttle (distinctive 172P O-320 fit).
    carb = np.array([-0.030, 0.525, -0.064])
    fixed("Chrome").bar((-0.030, 0.598, -0.064), (-0.030, 0.578, -0.064), 0.0125, 16)
    fixed("Chrome").bar(carb, carb + 0.070 * Y, 0.0052, 12)
    fixed("Yoke").revolve(
        carb,
        Y,
        [(-0.022, 0.013), (-0.018, 0.016), (-0.005, 0.016), (0.0, 0.010), (0.008, 0.010)],
        24,
    )
    fixed("Fasteners").bar(carb - 0.022 * Y, carb - 0.0235 * Y, 0.0085, 16)

    # Throttle (with knurled friction-lock nut) and fluted red vernier Mixture.
    for x, channel, finish in ((0.030, "throttle_left", "Yoke"), (0.095, "mixture_left", "Red")):
        center = np.array([x, 0.493, -0.064])
        group = assembly.group(
            "Cabin/Controls/" + channel,
            "cockpit_control",
            [(channel, center, Y, POWER_TRAVEL_M, True)],
        )
        fixed("Chrome").bar((x, 0.596, -0.064), (x, 0.569, -0.064), 0.0145, 20)
        if finish == "Yoke":
            fixed("Charcoal").bar((x, 0.575, -0.064), (x, 0.563, -0.064), 0.0165, 20)
        group("Chrome").bar(center, center + 0.11 * Y, 0.006, 14)
        r = 0.020 if finish == "Red" else 0.018
        group(finish).revolve(
            center,
            Y,
            [(-0.024, r * 0.85), (-0.020, r), (-0.006, r), (0.0, r * 0.60), (0.010, r * 0.60)],
            24,
        )
        if finish == "Red":
            for i in range(8):
                a = i * np.pi / 4
                p = center + (X * np.cos(a) + Z * np.sin(a)) * 0.019
                group(finish).bar(p - 0.018 * Y, p - 0.005 * Y, 0.0025, 6)
            group("Brushed").bar(center - 0.024 * Y, center - 0.027 * Y, 0.010, 16)
        else:
            group("Fasteners").bar(center - 0.024 * Y, center - 0.0255 * Y, 0.009, 16)

    # 1980s Cessna 172P 4-detent notched split-flap quadrant (0 / 10 / 20 / 30 deg).
    fixed("Charcoal").box((0.199, 0.592, -0.064), (0.038, 0.014, 0.084), 0.006, 3, bevel=0.002)
    fixed("HardRubber").box((0.199, 0.585, -0.064), (0.014, 0.012, 0.074), 0.004, 2)
    # Four visual detent index ticks along the quadrant edge (0, 10, 20, 30 deg).
    for i in range(4):
        dz = -0.032 - i * (FLAP_STEP_M * 0.92)
        fixed("Selector").box((0.184, 0.584, dz), (0.009, 0.002, 0.0025))
    flap = assembly.group(
        "Cabin/Controls/Flap",
        "cockpit_control",
        [("flap_selector", (0, 0, 0), -Z, FLAP_STEP_M, True)],
    )
    flap("Fasteners").bar((0.199, 0.591, -0.032), (0.199, 0.542, -0.032), 0.0042, 12)
    # Iconic Cessna white airfoil-profile flap preselector handle.
    flap("Selector").box((0.199, 0.543, -0.032), (0.044, 0.026, 0.011), 0.004, 3, bevel=0.003)

    # Center pedestal with knurled elevator trim wheel, trim scale, and side mic hanger.
    fixed("Shroud").box((0.020, 0.599, -0.300), (0.177, 0.117, 0.366), 0.016, 4, bevel=0.008)
    wheel = np.array([-0.032, 0.550, -0.237])
    trim = assembly.group(
        "Cabin/Controls/Trim",
        "cockpit_control",
        [("trim_elevator", wheel, X, TRIM_TURN_RAD, False)],
    )
    trim("Yoke").bar(wheel - 0.011 * X, wheel + 0.011 * X, 0.080, 48)
    for a in np.arange(28) * (2 * np.pi / 28):
        p = wheel + 0.079 * (np.cos(a) * Y + np.sin(a) * Z)
        trim("HardRubber").bar(p - 0.011 * X, p + 0.011 * X, 0.0038, 6)
    trim_scale(assembly, fixed)

    # Handheld VHF microphone clipped on starboard side of the center pedestal.
    fixed("Brushed").box((0.112, 0.562, -0.258), (0.008, 0.026, 0.040), 0.002)
    fixed("Yoke").box((0.125, 0.556, -0.258), (0.028, 0.044, 0.066), 0.009, 3, bevel=0.004)
    fixed("Charcoal").box((0.140, 0.556, -0.258), (0.004, 0.026, 0.036), 0.003)

    # Floor fuel selector valve console (LEFT / BOTH / RIGHT) aft of pedestal.
    fuel_base = np.array([0.0, 0.370, -0.464])
    fixed("Shroud").box(fuel_base, (0.146, 0.168, 0.040), 0.016, 4, bevel=0.006)
    fixed("Charcoal").bar(fuel_base + 0.018 * Z, fuel_base + 0.028 * Z, 0.042, 32)
    fixed("Red").box(fuel_base + 0.034 * Z, (0.016, 0.072, 0.014), 0.004, 2, bevel=0.002)
    fixed("Brushed").bar(fuel_base + 0.026 * Z, fuel_base + 0.044 * Z, 0.008, 16)


def pedals(assembly):
    """Dual pilot and copilot rudder and toe-brake pedals."""
    for side in (-1, 1):
        name = "Left" if side < 0 else "Right"
        pedal = assembly.group(
            "Cabin/Controls/" + name + "Pedals",
            "cockpit_control",
            [("yaw", (0, 0, 0), Y, PEDAL_TRAVEL_M * side, True)],
        )
        for pilot in (-0.232, 0.268):
            center = np.array([pilot + side * 0.067, 0.657, -0.308])
            pedal("Charcoal").box(center, (0.105, 0.023, 0.162), 0.012, 3, bevel=0.004)
            pedal("Forging").bar(center + 0.012 * Y, center + 0.094 * Y - 0.179 * Z, 0.014, 14)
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
