"""Avionics stack, lower switch panel, sculpted yokes, pedestal controls and pedals."""

import numpy as np
from surfaces import (
    X,
    Y,
    Z,
    catmull_rom,
    knurl_grip,
    retaining_screw,
    rounded,
    smooth_curve,
)


def dual_knurled_knob(part, base, outer_r=0.0086, inner_r=0.0056):
    """Bendix/King-style dual-concentric diamond-knurled radio tuning knob."""
    p = np.asarray(base, dtype=float)
    part("AnodizedBlack").bar(p + 0.004 * Y, p, outer_r * 1.06, 20)
    knurl_grip(part("HardRubber"), p, -Y, outer_r, 0.0105, teeth=22, rows=3, depth=0.00042)
    part("AnodizedBlack").bar(p - 0.0105 * Y, p - 0.0125 * Y, inner_r * 1.12, 20)
    knurl_grip(part("HardRubber"), p - 0.0125 * Y, -Y, inner_r, 0.0095, teeth=18, rows=3, depth=0.00038)
    part("Chrome").revolve(
        p - 0.022 * Y,
        -Y,
        [(0.0, inner_r * 0.92), (0.0008, inner_r * 0.84), (0.0011, inner_r * 0.40)],
        18,
    )
    part("Selector").box(p - 0.023 * Y + inner_r * 0.45 * Z, (0.0010, 0.0008, 0.0032))


def rotary_selector(part, base, radius=0.0088, length=0.015):
    """Fluted rotary mode selector with sculpted pointer ridge (transponder / audio)."""
    p = np.asarray(base, dtype=float)
    part("AnodizedBlack").bar(p + 0.003 * Y, p - 0.002 * Y, radius * 1.12, 20)
    knurl_grip(part("HardRubber"), p - 0.002 * Y, -Y, radius, length * 0.62, teeth=18, rows=2, depth=0.00036)
    part("Yoke").box(
        p - (0.002 + length * 0.72) * Y,
        (radius * 0.52, length * 0.65, radius * 2.15),
        0.0018,
        3,
        bevel=0.0008,
    )
    part("Selector").box(
        p - (0.002 + length * 1.04) * Y + radius * 0.48 * Z,
        (0.0014, 0.0010, radius * 0.85),
        0.0004,
    )


def bezel_window(part, center, width, height):
    """Recessed dark avionics gas-discharge display bezel frame."""
    c = np.asarray(center, dtype=float)
    part("DisplayOff").box(c + 0.0012 * Y, (width, 0.004, height), 0.002, 2)
    t = 0.0022
    for dz in (-1, 1):
        part("AnodizedBlack").box(
            c + dz * (height * 0.5 + t * 0.4) * Z - 0.0004 * Y, (width + 2 * t, 0.0042, t), 0.0006
        )
    for dx in (-1, 1):
        part("AnodizedBlack").box(
            c + dx * (width * 0.5 + t * 0.4) * X - 0.0004 * Y, (t, 0.0042, height + 2 * t), 0.0006
        )


def radio_stack(assembly, part, fascia, radios):
    """Powered NAV/COM heads, ADF, DME and marker lamps among Bendix/King avionics trays."""
    x = 0.088
    part("HardRubber").box((x, 0.606, 0.179), (0.172, 0.016, 0.336), 0.005, 3)
    z = 0.342
    powered = dict(zip((2, 3, 4, 5, 6), radios, strict=True))
    for row, h in enumerate((0.034, 0.058, 0.052, 0.052, 0.035, 0.040, 0.041)):
        z -= h / 2
        part("Radio").box((x, 0.594, z), (0.165, 0.017, h - 0.0022), 0.003, 3, bevel=0.0014)
        # Tray-lock hex holes on left/right edges.
        for side in (-1, 1):
            part("HardRubber").bar(
                (x + side * 0.078, 0.587, z + h * 0.25),
                (x + side * 0.078, 0.5848, z + h * 0.25),
                0.0018,
                8,
            )
        receiver = powered.get(row)
        if receiver:
            screen = fascia + f"/Radios/{receiver.capitalize()}"
            # The transponder's window shares its tray with the reply jewel and the IDT key.
            width = 0.099 if row == 5 else 0.117
            shift = 0.002 if row == 5 else 0.005
            assembly.display(screen, (x - shift, 0.581, z + h * 0.163), width, width * 0.12)
            assembly.instruments[screen] = {"profile": "nav-radio", "receiver": receiver}
        if row in (2, 3):
            assembly.display(
                fascia + f"/Placards/Receiver{row - 1}",
                (x + 0.044, 0.584, z - h * 0.25),
                0.021,
                0.009,
                receiver,
            )
        elif row == 1:
            label = "GPS   NAV   COM"
            assembly.display(
                fascia + f"/Placards/Radio{row}",
                (x - 0.005, 0.581, z + h * 0.160),
                0.076,
                0.009,
                label,
            )

        if row == 0:
            # KMA 26 audio panel: O/M/I marker lamps, audio buttons, ICS & rotary selector.
            lamps = fascia + "/Radios/MarkerLamps"
            assembly.display(lamps, (x - 0.068, 0.5850, z), 0.023, 0.023)
            assembly.instruments[lamps] = {"profile": "marker-lamps"}
            for i in range(8):
                bx = x - 0.046 + 0.0112 * i
                for hz in (-0.0065, 0.0065):
                    part("HardRubber").box((bx, 0.583, z + hz), (0.0088, 0.0065, 0.0085), 0.0014, 2, bevel=0.0006)
                    part("Selector").box((bx, 0.5795, z + hz), (0.0046, 0.0008, 0.0012))
                part("AmberJewel" if i < 4 else "RedJewel").bar(
                    (bx, 0.585, z + 0.013), (bx, 0.5834, z + 0.013), 0.0013, 8
                )
            rotary_selector(part, (x + 0.064, 0.585, z), 0.0078, 0.013)
        elif row in (2, 3):
            # Dual KX 155A NAV/COM: framed display, COM/NAV swap buttons, dual knurled knobs.
            bezel_window(part, (x - 0.005, 0.584, z + h * 0.163), 0.122, h * 0.45)
            # Horizontal engraved divider groove below display.
            part("HardRubber").box((x, 0.5852, z - 0.002), (0.156, 0.0012, 0.0012))
            for bx in (x - 0.036, x + 0.016):
                part("AnodizedBlack").box((bx, 0.584, z - h * 0.255), (0.016, 0.004, 0.010), 0.0014, 2)
                part("Yoke").box((bx, 0.581, z - h * 0.255), (0.013, 0.0065, 0.0075), 0.0012, 2, bevel=0.0006)
                part("Selector").box((bx, 0.5775, z - h * 0.255), (0.0072, 0.0008, 0.0013))
            # Small left/right volume & ident pull knobs clear of the live display window.
            for dx_v in (-0.0745, 0.0685):
                vp = np.array([x + dx_v, 0.585, z + h * 0.20])
                knurl_grip(part("HardRubber"), vp, -Y, 0.0035, 0.010, teeth=14, rows=2, depth=0.00028)
                part("Chrome").bar(vp - 0.010 * Y, vp - 0.0108 * Y, 0.0026, 12)
            for side in (-1, 1):
                dual_knurled_knob(part, (x + side * 0.065, 0.586, z - h * 0.22), 0.0080, 0.0052)
        elif row == 5:
            # KT 76C transponder: squawk window, numeric keypad (0-7), IDT/VFR, mode rotary.
            bezel_window(part, (x - 0.002, 0.584, z + h * 0.17), 0.104, h * 0.44)
            rotary_selector(part, (x - 0.066, 0.585, z - 0.002), 0.0082, 0.014)
            part("AmberJewel").revolve(
                (x + 0.064, 0.584, z + h * 0.17),
                -Y,
                [(0, 0.0032), (0.0012, 0.0028), (0.0022, 0.0012)],
                14,
            )
            for i in range(8):
                bx = x - 0.044 + 0.0112 * i
                part("Yoke").box((bx, 0.5815, z - h * 0.255), (0.0090, 0.0068, 0.0080), 0.0012, 2, bevel=0.0006)
                part("Selector").box((bx, 0.5778, z - h * 0.255), (0.0040, 0.0008, 0.0012))
            for idx, bx in enumerate((x + 0.052, x + 0.066)):
                part("HardRubber").box((bx, 0.5815, z - h * 0.255), (0.011, 0.007, 0.008), 0.0012, 2)
                part("AmberJewel" if idx == 0 else "Selector").box(
                    (bx, 0.5778, z - h * 0.255), (0.005, 0.0008, 0.0015)
                )
        else:
            # GPS (row 1), ADF (row 4), DME (row 6).
            bezel_window(part, (x - 0.005, 0.584, z + h * 0.163), 0.122, h * 0.46)
            for i in range(6):
                bx = x - 0.039 + 0.015 * i
                part("Yoke").box((bx, 0.5815, z - h * 0.255), (0.011, 0.007, 0.0075), 0.0014, 2, bevel=0.0006)
                part("Selector").box((bx, 0.5778, z - h * 0.255), (0.0055, 0.0008, 0.0012))
            for side in (-1, 1):
                dual_knurled_knob(part, (x + side * 0.066, 0.586, z - 0.007), 0.0084, 0.0054)
        z -= h / 2


def lower_panel(assembly, part, fascia):
    """Contoured lower sub-panel, ignition key, split master, switches, breakers and placards."""
    part("Shroud").box((0, 0.608, -0.052), (0.903, 0.027, 0.133), 0.016, 4, bevel=0.005)
    # Rolled padded knee-bolster trim along the lower sub-panel edge.
    bolster_x = np.linspace(-0.456, 0.456, 33)
    bolster_sec = rounded(0.042, 0.022, 0.0095, 5)
    bolster_loops = []
    for bx in bolster_x:
        taper = 1.0 - 0.12 * (abs(bx) / 0.456) ** 4
        bolster_loops.append(
            np.array([bx, 0.602, -0.120])
            + np.outer(bolster_sec[:, 0] * taper, Y)
            + np.outer(bolster_sec[:, 1] * taper, Z)
        )
    part("HardRubber").loft(bolster_loops)
    # Recessed switch & breaker bezel insert plate.
    part("HardRubber").box((-0.230, 0.600, -0.047), (0.352, 0.016, 0.102), 0.011, 4, bevel=0.0025)

    # Keyed magneto/ignition switch (OFF-R-L-BOTH-START) with brass key in BOTH.
    ig = np.array([-0.418, 0.598, -0.060])
    part("Chrome").revolve(ig, -Y, [(0, 0.0165), (0.005, 0.0165), (0.008, 0.0145)], 6)
    part("AnodizedBlack").revolve(
        ig - 0.005 * Y, -Y, [(0, 0.0138), (0.008, 0.0138), (0.010, 0.0122)], 24
    )
    part("Brushed").bar(ig - 0.013 * Y, ig - 0.0165 * Y, 0.0092, 20)
    part("HardRubber").box(ig - 0.0168 * Y, (0.0022, 0.002, 0.011), 0.0005)
    # Brass key bow rotated ~22 deg clockwise (BOTH position) + key ring.
    k_ang = np.deg2rad(-22.0)
    ku = np.cos(k_ang) * X + np.sin(k_ang) * Z
    kv = -np.sin(k_ang) * X + np.cos(k_ang) * Z
    part("Brass").box(ig - 0.025 * Y, (0.0024, 0.019, 0.018), 0.004, 3, (ku, Y, kv), 0.0007)
    part("Chrome").revolve(
        ig - 0.036 * Y - 0.002 * kv,
        ku,
        [(-0.0010, 0.0075), (0.0010, 0.0075), (0.0010, 0.0058), (-0.0010, 0.0058)],
        20,
        True,
    )

    # Split red ALT/BAT master rocker switches in recessed guard bezel.
    part("AnodizedBlack").box((-0.360, 0.592, -0.061), (0.044, 0.012, 0.042), 0.003, 3, bevel=0.0015)
    tilt = np.deg2rad(14.0)
    r_y = np.cos(tilt) * Y - np.sin(tilt) * Z
    r_z = np.sin(tilt) * Y + np.cos(tilt) * Z
    for i in range(2):
        rx = -0.369 + i * 0.018
        part("Red").box((rx, 0.583, -0.061), (0.0155, 0.018, 0.031), 0.0024, 3, (X, r_y, r_z), 0.0012)
        for dz in (-0.011, -0.007, 0.007, 0.011):
            part("HardRubber").box((rx, 0.5735, -0.061) + dz * r_z, (0.011, 0.0012, 0.0012), 0.0003)

    # Lighting & avionics toggle switches with hex nuts, washers and tapered chrome bats.
    for i in range(9):
        sx = -0.324 + i * 0.029
        part("Chrome").revolve((sx, 0.595, -0.061), -Y, [(0, 0.0085), (0.004, 0.0085), (0.006, 0.0072)], 6)
        part("Brushed").bar((sx, 0.591, -0.061), (sx, 0.5855, -0.061), 0.0058, 16)
        part("HardRubber").bar((sx, 0.586, -0.061), (sx, 0.5838, -0.061), 0.0042, 12)
        bat_tip = np.array([sx, 0.567, -0.054])
        part("Chrome").bar((sx, 0.584, -0.061), bat_tip, 0.0018, 12, tip=0.0031)
        part("Chrome").revolve(
            bat_tip,
            -Y + 0.4 * Z,
            [(0, 0.0031), (0.0016, 0.0028), (0.0028, 0.0016)],
            12,
        )
        part("Selector").box((sx, 0.590, -0.080), (0.010, 0.001, 0.0015))

    # Push-pull circuit breakers: upper 5-breaker row + lower 8-breaker sub-panel row.
    def circuit_breaker(cx, cy, cz, scale=1.0):
        part("AnodizedBlack").revolve(
            (cx, cy, cz), -Y, [(0, 0.0084 * scale), (0.0045, 0.0084 * scale), (0.007, 0.0072 * scale)], 6
        )
        part("Brushed").bar((cx, cy - 0.005, cz), (cx, cy - 0.010, cz), 0.0062 * scale, 14)
        part("Selector").bar((cx, cy - 0.010, cz), (cx, cy - 0.0145, cz), 0.0050 * scale, 14)
        part("HardRubber").revolve(
            (cx, cy - 0.014, cz),
            -Y,
            [
                (0, 0.0052 * scale),
                (0.0055, 0.0055 * scale),
                (0.0068, 0.0048 * scale),
                (0.0062, 0.0020 * scale),
            ],
            16,
        )

    for i in range(5):
        circuit_breaker(-0.357 + i * 0.024, 0.608, 0.044, 1.0)
    for i in range(8):
        circuit_breaker(-0.324 + i * 0.027, 0.593, -0.097, 0.84)

    # Placards and passenger briefing card.
    assembly.display(
        fascia + "/Placards/Lights",
        (-0.304, 0.589, -0.030),
        0.184,
        0.014,
        "MASTER    LIGHTS    AVIONICS",
    )
    assembly.display(
        fascia + "/Placards/Power", (0.06, 0.593, -0.022), 0.129, 0.013, "THROT        MIX"
    )
    assembly.display(fascia + "/Placards/Trim", (0.157, 0.593, -0.048), 0.042, 0.012, "FLAPS")
    assembly.display(
        fascia + "/Placards/Vents", (0.307, 0.593, -0.025), 0.121, 0.013, "AIR    HEAT"
    )
    assembly.display(
        fascia + "/Placards/Checklist", (0.273, 0.605, 0.242), 0.125, 0.015, "PASSENGER BRIEF"
    )
    part("Placard").box((0.273, 0.605, 0.194), (0.125, 0.0025, 0.076), 0.003, 3)
    for i, text in enumerate(("SEAT BELTS", "DOOR LATCH", "AIR VENTS", "HEADSET", "EXIT HANDLE")):
        assembly.display(
            fascia + f"/Placards/Brief{i}", (0.273, 0.603, 0.222 - 0.014 * i), 0.114, 0.014, text
        )
    # ELT remote switch bezel + red armed LED + guarded toggle.
    part("Charcoal").box((0.379, 0.600, 0.206), (0.044, 0.017, 0.056), 0.005, 3, bevel=0.0015)
    part("Yoke").box((0.379, 0.588, 0.206), (0.026, 0.014, 0.042), 0.004, 3, bevel=0.002)
    part("Selector").box((0.379, 0.580, 0.216), (0.012, 0.003, 0.013), 0.003)
    part("RedJewel").bar((0.379, 0.582, 0.194), (0.379, 0.579, 0.194), 0.0026, 12)
    assembly.display(fascia + "/Placards/ELT", (0.379, 0.605, 0.246), 0.032, 0.011, "ELT")

    # Primer, parking-brake T-handle, cabin air & cabin heat push-pull knobs.
    for idx, (kx, kz) in enumerate(((-0.028, -0.049), (-0.028, -0.092), (0.274, -0.058), (0.342, -0.058))):
        part("Chrome").revolve((kx, 0.597, kz), -Y, [(0, 0.011), (0.005, 0.011), (0.008, 0.0092)], 6)
        part("Chrome").bar((kx, 0.592, kz), (kx, 0.569, kz), 0.0042, 14)
        if idx == 1:
            # Parking brake sculpted T-handle.
            part("Yoke").box((kx, 0.563, kz), (0.052, 0.014, 0.015), 0.005, 3, bevel=0.0025)
            part("Selector").box((kx, 0.5555, kz), (0.024, 0.001, 0.003))
        else:
            knurl_grip(part("Yoke"), (kx, 0.574, kz), -Y, 0.0118, 0.012, teeth=22, rows=3, depth=0.0004)
            part("Chrome").revolve(
                (kx, 0.562, kz), -Y, [(0, 0.0108), (0.0012, 0.0096), (0.0018, 0.0055)], 20
            )


def yoke(assembly, fixed, side, column_travel, wheel_turn):
    """Sculpted Cessna 172S control yoke with accordion dust boot, organic horns and switches."""
    name = "Pilot" if side == -1 else "Copilot"
    x = -0.232 if side == -1 else 0.268
    center = np.array([x, 0.365, 0.049])
    joints = [
        ("pitch", center, -Y, column_travel, True),
        ("roll", center, Y, wheel_turn, False),
    ]
    group = assembly.group("Cabin/Controls/" + name, "cockpit_control", joints)
    wheel = group("Yoke", "ControlWheel")

    # Panel collar flange + 4-rib rubber accordion dust boot.
    fixed("AnodizedBlack").revolve(
        (x, 0.614, 0.049),
        -Y,
        [(0, 0.029), (0.009, 0.029), (0.013, 0.0265), (0.015, 0.024)],
        28,
    )
    boot = [
        (0.014, 0.0245),
        (0.019, 0.0265),
        (0.024, 0.0210),
        (0.029, 0.0255),
        (0.034, 0.0200),
        (0.039, 0.0240),
        (0.044, 0.0190),
        (0.049, 0.0220),
        (0.055, 0.0170),
        (0.059, 0.0160),
    ]
    fixed("HardRubber").revolve((x, 0.614, 0.049), -Y, boot, 28)

    # Polished chrome control column shaft.
    group("Chrome").bar(center, center + 0.292 * Y, 0.0125, 24)

    # Multi-station sculpted center hub pad (smoothly tapered housing + padded front face).
    hub_stations = (
        (-0.058, 0.046, 0.068, 0.014),
        (-0.055, 0.055, 0.084, 0.016),
        (-0.049, 0.064, 0.102, 0.018),
        (-0.036, 0.072, 0.116, 0.020),
        (-0.008, 0.075, 0.118, 0.022),
        (0.018, 0.068, 0.104, 0.022),
        (0.032, 0.052, 0.072, 0.020),
    )
    hub_loops = []
    for dy, w, h, r in hub_stations:
        sec = rounded(w, h, r, 5)
        hub_loops.append(center + dy * Y + np.outer(sec[:, 0], X) - np.outer(sec[:, 1], Z))
    wheel.loft(hub_loops)

    # Smooth centripetal Catmull-Rom organic horns with ergonomic oval grip + thumb pads.
    horn_knots = [
        (0.020, -0.040),
        (0.058, -0.046),
        (0.102, -0.046),
        (0.130, -0.041),
        (0.138, -0.033),
        (0.138, -0.016),
        (0.130, 0.010),
        (0.117, 0.038),
        (0.111, 0.052),
    ]
    smooth_horn = smooth_curve(horn_knots, 29, samples_per_seg=8)
    s_param = np.linspace(0.0, 1.0, len(smooth_horn))
    radii = (
        1.16
        - 0.22 * np.sin(np.clip(s_param / 0.65, 0.0, 1.0) * np.pi)
        + 0.16 * np.clip((s_param - 0.62) / 0.38, 0.0, 1.0) ** 1.5
    )
    grip_sec = rounded(0.031, 0.029, 0.0115, 5)
    for hand in (-1, 1):
        # Slight aft ergonomic sweep along the horn tips.
        y_sweep = -0.014 - 0.008 * np.sin(s_param * np.pi)
        path = [
            center + dx * hand * X + y_s * Y + h * Z
            for (dx, h), y_s in zip(smooth_horn, y_sweep)
        ]
        wheel.sweep(path, radii, Y, section=grip_sec)
        cap = path[-1] + 0.005 * Z
        wheel.box(cap, (0.044, 0.048, 0.030), 0.012, 4, bevel=0.006)
        if hand == side:
            # Push-to-talk (PTT) button with recessed chrome bezel collar.
            ptt = cap - 0.002 * Z - 0.021 * Y
            group("Chrome").bar(ptt + 0.003 * Y, ptt - 0.0025 * Y, 0.0062, 16)
            group("Red").revolve(
                ptt - 0.002 * Y,
                -Y,
                [(0, 0.0046), (0.0035, 0.0044), (0.0046, 0.0032)],
                16,
            )
            if side == -1:
                # Pilot split electric pitch-trim thumb rocker on top of left horn.
                trm = cap + 0.015 * Z - 0.004 * Y
                group("AnodizedBlack").box(trm, (0.016, 0.016, 0.006), 0.002, 2)
                for sx in (-0.0036, 0.0036):
                    group("Selector").box(trm + sx * X + 0.004 * Z, (0.0052, 0.011, 0.005), 0.0014, 2)

    # Oval chrome hub medallion with recessed center plate and screws.
    badge = center - 0.058 * Y - 0.020 * Z
    t = np.linspace(0, 2 * np.pi, 48, endpoint=False)
    oval = np.outer(0.028 * np.cos(t), X) + np.outer(0.016 * np.sin(t), Z)
    group("Chrome").loft(
        [
            badge + 0.003 * Y + oval * 0.96,
            badge + 0.001 * Y + oval * 1.03,
            badge - 0.0015 * Y + oval * 1.01,
            badge - 0.0025 * Y + oval * 0.92,
        ]
    )
    group("Placard").cap(badge - 0.0026 * Y + 0.88 * oval)
    for sign in (-1, 1):
        retaining_screw(group, center + 0.021 * sign * X - 0.056 * Y + 0.024 * Z, -Y, 0.0022)


def trim_scale(assembly, fixed, fascia, trim_pointer_m):
    """Elevator trim scale bezel with TAKEOFF white index and moving pointer."""
    fixed("AnodizedBlack").box((0.027, 0.539, -0.232), (0.102, 0.008, 0.192), 0.012, 4, bevel=0.002)
    fixed("HardRubber").box((0.015, 0.535, -0.237), (0.010, 0.006, 0.123), 0.004, 3)
    # White TAKEOFF neutral reference band.
    fixed("Selector").box((0.032, 0.5345, -0.237), (0.016, 0.0025, 0.018), 0.001)
    for i in range(-5, 6):
        width = 0.014 if i % 5 == 0 else 0.0085
        fixed("Selector").box(
            (0.027 + width * 0.5, 0.534, -0.237 + i * 0.011), (width, 0.003, 0.0018)
        )
    for name, text, z in (
        ("Caption", "ELEV TRIM", -0.151),
        ("Up", "UP", -0.171),
        ("Down", "DN", -0.305),
    ):
        assembly.display(fascia + "/Placards/Trim" + name, (0.027, 0.533, z), 0.077, 0.013, text)
    # The 172S adds positive pitch trim to positive trailing-edge-down elevator.
    pointer = assembly.group(
        "Cabin/Controls/TrimPointer",
        "cockpit_control",
        [("trim_elevator", (0, 0, 0), -Z, trim_pointer_m, True)],
    )
    pointer("Selector").box((0.015, 0.530, -0.237), (0.018, 0.011, 0.0065), 0.0024, 3, bevel=0.001)


def controls(assembly, fixed, fascia, power_travel, flap_step, trim_pointer_m, trim_turn):
    """Throttle, vernier mixture, slotted flap selector, trim wheel and floor fuel selector."""
    for x, channel, finish in ((0.028, "throttle_left", "Yoke"), (0.095, "mixture_left", "Red")):
        center = np.array([x, 0.493, -0.064])
        group = assembly.group(
            "Cabin/Controls/" + channel,
            "cockpit_control",
            [(channel, center, Y, power_travel, True)],
        )
        fixed("Chrome").revolve((x, 0.597, -0.064), -Y, [(0, 0.016), (0.006, 0.016), (0.009, 0.014)], 6)
        if finish == "Yoke":
            # Knurled throttle friction lock nut.
            knurl_grip(fixed("AnodizedBlack"), (x, 0.588, -0.064), -Y, 0.0152, 0.016, teeth=26, rows=4, depth=0.0005)
        else:
            fixed("Brushed").bar((x, 0.592, -0.064), (x, 0.571, -0.064), 0.0135, 20)
        group("Chrome").bar(center, center + 0.11 * Y, 0.006, 20)
        r = 0.0205 if finish == "Red" else 0.0185
        # Smooth contoured knob profile (32 segments).
        knob_prof = [
            (-0.025, r * 0.72),
            (-0.023, r * 0.90),
            (-0.019, r * 1.00),
            (-0.011, r * 1.00),
            (-0.006, r * 0.92),
            (-0.002, r * 0.68),
            (0.004, r * 0.58),
            (0.010, r * 0.58),
        ]
        group(finish).revolve(center, Y, knob_prof, 32)
        if finish == "Red":
            # 12 fluted finger lobes + stainless vernier release button.
            for i in range(12):
                a = i * np.pi / 6
                p = center + (X * np.cos(a) + Z * np.sin(a)) * 0.0195
                group(finish).bar(p - 0.020 * Y, p - 0.007 * Y, 0.0024, 8)
            group("Chrome").revolve(
                center - 0.025 * Y,
                -Y,
                [(0, 0.0102), (0.0025, 0.0100), (0.0036, 0.0085), (0.0040, 0.0040)],
                20,
            )
        else:
            group("AnodizedBlack").bar(center - 0.025 * Y, center - 0.0265 * Y, 0.0105, 24)

    # Slotted flap detent gate plate + airfoil-shaped flap selector paddle.
    fixed("AnodizedBlack").box((0.199, 0.591, -0.052), (0.036, 0.010, 0.098), 0.006, 3, bevel=0.002)
    fixed("HardRubber").box((0.199, 0.586, -0.052), (0.010, 0.014, 0.082), 0.004, 3)
    for detent_z in (-0.020, -0.042, -0.064, -0.086):
        fixed("Selector").box((0.186, 0.5855, detent_z), (0.008, 0.001, 0.0020))
    flap = assembly.group(
        "Cabin/Controls/Flap",
        "cockpit_control",
        [("flap_selector", (0, 0, 0), -Z, flap_step, True)],
    )
    flap("Chrome").bar((0.199, 0.591, -0.020), (0.199, 0.539, -0.020), 0.004, 14)
    flap("Selector").box((0.199, 0.543, -0.020), (0.044, 0.024, 0.011), 0.005, 4, bevel=0.0035)

    # Contoured center pedestal + scalloped pitch trim wheel.
    fixed("Shroud").box((0.020, 0.599, -0.300), (0.178, 0.118, 0.366), 0.018, 5, bevel=0.010)
    wheel = np.array([-0.032, 0.550, -0.237])
    trim = assembly.group(
        "Cabin/Controls/Trim",
        "cockpit_control",
        [("trim_elevator", wheel, X, trim_turn, False)],
    )
    trim("Yoke").bar(wheel - 0.011 * X, wheel + 0.011 * X, 0.080, 48)
    trim("Charcoal").bar(wheel - 0.0125 * X, wheel + 0.0125 * X, 0.056, 36)
    for a in np.arange(28) * (2 * np.pi / 28):
        p = wheel + 0.079 * (np.cos(a) * Y + np.sin(a) * Z)
        trim("HardRubber").bar(p - 0.0112 * X, p + 0.0112 * X, 0.0036, 8)
    trim_scale(assembly, fixed, fascia, trim_pointer_m)

    # Floor-mounted fuel selector valve (LEFT / BOTH / RIGHT) + red fuel shutoff pull knob.
    fuel = np.array([0.020, 0.448, -0.474])
    fixed("AnodizedBlack").revolve(
        fuel,
        Z,
        [(0, 0.058), (0.010, 0.058), (0.014, 0.052), (0.014, 0.016), (0.018, 0.014)],
        36,
    )
    for ang in (-0.5 * np.pi, 0.0, 0.5 * np.pi):
        pip = fuel + 0.044 * (np.sin(ang) * X + np.cos(ang) * Y) + 0.0145 * Z
        fixed("Selector").bar(pip, pip + 0.0015 * Z, 0.0035, 10)
    # Sculpted red pointer handle set to BOTH (+Y forward).
    fixed("Red").box(fuel + 0.024 * Z + 0.008 * Y, (0.015, 0.058, 0.012), 0.005, 3, bevel=0.0025)
    fixed("Chrome").bar(fuel + 0.014 * Z, fuel + 0.031 * Z, 0.0055, 14)
    # Fuel shutoff valve (red pull knob) just ahead of fuel selector.
    shut = np.array([0.020, 0.522, -0.470])
    fixed("AnodizedBlack").bar(shut, shut + 0.014 * Z, 0.013, 18)
    fixed("Chrome").bar(shut + 0.012 * Z, shut + 0.032 * Z, 0.0042, 12)
    fixed("Red").revolve(
        shut + 0.028 * Z,
        Z,
        [(0, 0.010), (0.004, 0.0135), (0.011, 0.0135), (0.014, 0.0105)],
        24,
    )


def pedals(assembly, pedal_travel):
    """Dual rudder & toe-brake pedals with cast frame, hinge bar and anti-slip treads."""
    for side in (-1, 1):
        name = "Left" if side < 0 else "Right"
        pedal = assembly.group(
            "Cabin/Controls/" + name + "Pedals",
            "cockpit_control",
            [("yaw", (0, 0, 0), Y, pedal_travel * side, True)],
        )
        for pilot in (-0.232, 0.268):
            center = np.array([pilot + side * 0.067, 0.657, -0.308])
            pedal("Charcoal").box(center, (0.105, 0.023, 0.162), 0.014, 4, bevel=0.0045)
            pedal("Chrome").bar(
                center - 0.052 * X + 0.072 * Z - 0.008 * Y,
                center + 0.052 * X + 0.072 * Z - 0.008 * Y,
                0.0065,
                14,
            )
            pedal("Forging").bar(center + 0.012 * Y, center + 0.094 * Y - 0.179 * Z, 0.014, 16)
            for dx in (-0.031, 0, 0.031):
                for dz in (-0.054, -0.018, 0.018, 0.054):
                    p = center + dx * X + dz * Z - 0.013 * Y
                    pedal("HardRubber").box(p, (0.025, 0.007, 0.029), 0.0035, 2, bevel=0.0012)
