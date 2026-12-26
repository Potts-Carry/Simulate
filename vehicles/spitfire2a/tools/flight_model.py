#!/usr/bin/env python3
"""Writes fdm/spitfire2a.xml, the JSBSim flight model of a Spitfire Mk IIa as P7280 was tested in 1940.

Targets come from the A&AEE trials of P7280 at 6,172 lb and +8.8 lb/sq in. No source gives the aerodynamic
coefficients of the Mk II: CD0, bsfc, ram factor and static full-throttle height are fitted, the lift peaks come from
NACA L-353 (Mk Va), the induced drag from a tunnel model of the Mk I (R&M 2535), the ground effect from NACA TM 77, the
stability terms are estimated from the sourced areas. design/flight_model.json says which is which.

Structural frame: x inches aft of the spinner tip, y inches right, z inches above the propeller axis.
"""
import json
import math
import os

import gear
import propeller_map
import shape

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
SPEC = os.path.join(ROOT, "design", "rotol_3b.json")
IN, FT, PSI = 1 / 0.0254, 1 / 0.3048, 2.03602
AREA, SPAN, MAC = 242.0, 36.0 + 11 / 12, 7.0 + 1 / 12  # NACA L-334
GEAR_RATIO = 0.477  # engine certificate
DIAMETER = json.load(open(SPEC, encoding="utf-8"))["diameter_in"] / 12
MAX_RPM, MIN_RPM = 3000.0, 1800.0  # AP 1565B; the lower one ESTIMATE
FINE, COARSE = json.load(open(SPEC, encoding="utf-8"))["governing_stops_deg"]
BOOST, TAKEOFF_BOOST = 8.8, 12.5  # lb/sq in: P7280 in the trials; AP 1565B limits
MAP_RATED = 29.92 + BOOST * PSI
STATIC_FT, RAM = 14500.0, 0.80  # fitted to the full-throttle heights, 17,550 ft level and 12,800 ft in the climb
BSFC, VE, RATED_HP = 0.518, 0.90, 1140.0  # bsfc fitted to the six certificate points, given the friction below
READY = 36.0  # hp for each inHg of manifold pressure over 10 at 3,000 rpm, before the charge heating: the modelled engine at sea level, 1,178 hp at +12.5 lb/sq in
START_ANGLE = 45.0  # deg, only until the governor's first step, for JSBSim's running start; see <minpitch>
FMEP_SPEED, FMEP_REST = 9200.0, 23250.0  # half of JSBSim's defaults: fitted to the speeds above 23,000 ft; the certificate fits either as well
EXHAUST = 70 / 1030  # lb for each bhp: 70 lb at 300 mph, measured by Rolls-Royce as later books tell it, over the Merlin II's rated power
CHARGE_RISE = 200.0  # degR at 3,000 rpm: pressure ratio 2.7 at an ASSUMED 0.65, less the cooling by the evaporating fuel
CD0, OSWALD = 0.0205, 0.98  # fitted; R&M 2535 Fig. 4: drag against lift squared rises by 0.0575 on a tunnel model of the Mk I
CL_CLEAN, CL_FLAP = 1.18, 1.51  # NACA L-353, throttle closed, ports covered
FLAP_DEG = 85.0  # NACA L-334
CG_S, CG_Z = shape.LEAD(0) + 31.4 / IN, -0.14  # NACA L-334: 31.4 in behind the root leading edge; height from R&M 2535
WHEEL_ROLL = 2 * math.pi * gear.TYRE * FT
TAIL_ROLL = 2 * math.pi * gear.TAIL_TYRE * FT
TAIL_AREA, TAIL_ARM = 33.75, 17.92  # R&M 2535
FIN_AREA, FIN_ARM = 4.61 + 8.38, (8.35 - CG_S) * FT  # NACA L-334; arm off the drawn outline

TARE = 4783.0
LOADS = (  # name, pounds, station, height; the sum is the printed service load and oil, the split and stations are ESTIMATES
    ("Pilot and parachute", 200.0, 3.90, 0.00),
    ("Ammunition, radio and other service load", 535.5, 2.95, -0.35),
    ("Engine oil, 5.5 gallons", 49.0, 1.40, -0.45),
)
TANKS = (("top", 2.86, 0.20, 48 * 7.2, 47.4 * 7.2), ("bottom", 2.86, -0.15, 37 * 7.2, 605 - 47.4 * 7.2))  # AP 1565B capacities, 84 gallons carried


def at(s, y, z):
    """Structural location in inches from metres."""
    return f"<x> {s * IN:.2f} </x> <y> {y * IN:.2f} </y> <z> {z * IN:.2f} </z>"


PROPELLER = propeller_map.Propeller(SPEC)


def lookup(prop, pairs):
    """A one-way table factor."""
    body = "\n".join(" " * 28 + f"{a:>10g}{b:>10.4f}" for a, b in pairs)
    return f"""<table>
                            <independentVar lookup="row">{prop}</independentVar>
                            <tableData>
{body}
                            </tableData>
                        </table>"""


def fcs(name, body, output=None):
    """One flight-control function; `body` is its expression."""
    out = f"\n                <output>{output}</output>" if output else ""
    return f"""            <fcs_function name="{name}">
                <function> {body} </function>{out}
            </fcs_function>
"""


def p(name):
    """A property operand."""
    return f"<property>{name}</property>"


def v(value):
    """A constant operand."""
    return f"<value> {value:.7g} </value>"


def op(kind, *terms):
    """An operation on its operands."""
    return f"<{kind}> {' '.join(terms)} </{kind}>"


def tare_at():
    """Where the tare weight must lie for the loaded aircraft to balance at the tested centre of gravity."""
    rest = [(w, s, z) for _, w, s, z in LOADS] + [(w, s, z) for _, s, z, _, w in TANKS]
    total = TARE + sum(r[0] for r in rest)
    return [(total * goal - sum(r[0] * r[k] for r in rest)) / TARE for k, goal in ((1, CG_S), (2, CG_Z))]


def mass():
    """Printed tare weight, then service load and oil."""
    slugs, length = TARE / 32.174, 29 + 11 / 12
    inertia = [slugs * (r * d / 2) ** 2 for r, d in ((0.22, SPAN), (0.38, length), (0.38, (SPAN + length) / 2))]
    out = "".join(f"""        <{n} unit="SLUG*FT2"> {i:.0f} </{n}>\n""" for n, i in zip(("ixx", "iyy", "izz"), inertia))
    s, z = tare_at()
    out += f"""        <emptywt unit="LBS"> {TARE:.1f} </emptywt>
        <location name="CG" unit="IN"> {at(s, 0, z)} </location>
"""
    for name, weight, s, z in LOADS:
        out += f"""        <pointmass name="{name}">
            <weight unit="LBS"> {weight:.1f} </weight>
            <location name="POINTMASS" unit="IN"> {at(s, 0, z)} </location>
        </pointmass>
"""
    return f"    <mass_balance>\n{out}    </mass_balance>\n"


TURF = 0.035  # rolling friction of high-pressure tyres on firm turf, 0.033 to 0.037 in NACA TR 583, table I
BRAKES = 0.28  # full brake force over wheel load, ESTIMATE: a little under the 0.29 that would lift the tail at rest


def contact(kind, name, s, y, z, spring, damp, brake="NONE", steer=0.0, folds=1):
    """One ground contact."""
    extra = f"""
            <max_steer unit="DEG"> {steer} </max_steer>
            <brake_group> {brake} </brake_group>
            <retractable> {folds} </retractable>""" if kind == "BOGEY" else ""
    return f"""        <contact type="{kind}" name="{name}">
            <location unit="IN"> {at(s, y, z)} </location>
            <static_friction> {BRAKES if brake != "NONE" else 0.80} </static_friction>
            <dynamic_friction> 0.50 </dynamic_friction>
            <rolling_friction> {TURF} </rolling_friction>
            <spring_coeff unit="LBS/FT"> {spring} </spring_coeff>
            <damping_coeff unit="LBS/FT/SEC"> {damp} </damping_coeff>{extra}
        </contact>
"""


def ground():
    """Tail wheel first, because the simulator reads unit 0 as the single wheel; it is fixed and castors freely."""
    s, z = gear.TAIL_AXLE
    out = contact("BOGEY", "TAIL", s, 0, z - gear.TAIL_TYRE, 6000, 500, steer=360.0, folds=0)
    for name, side in (("LEFT", -1), ("RIGHT", 1)):
        out += contact("BOGEY", f"{name}_MAIN", gear.HUB_S, side * gear.HUB_X, gear.HUB_Z - gear.TYRE, 19500, 1900, name)
    out += contact("STRUCTURE", "RADIATOR", 3.2, 0.9, -0.93, 40000, 5000) + contact("STRUCTURE", "BELLY", 2.4, 0, -0.78, 40000, 5000)
    out += contact("STRUCTURE", "PROPELLER", 0.45, 0, -DIAMETER / FT / 2, 30000, 4000)
    for name, side in (("LEFT_WINGTIP", -1), ("RIGHT_WINGTIP", 1)):
        out += contact("STRUCTURE", name, 2.75, side * 5.6, -0.13, 15000, 2000)
    return f"    <ground_reactions>\n{out}    </ground_reactions>\n"


def propulsion():
    """Two fuselage tanks, the Merlin XII and its propeller."""
    tanks = "".join(f"""        <tank type="FUEL">
            <location unit="IN"> {at(s, 0, z)} </location>
            <capacity unit="LBS"> {full:.1f} </capacity>
            <contents unit="LBS"> {part:.1f} </contents>
            <density unit="LBS/GAL"> 5.995 </density>
        </tank>
""" for _, s, z, full, part in TANKS)
    return f"""    <propulsion>
{tanks}        <engine>
            <feed> 0 </feed>
            <feed> 1 </feed>
            <piston_engine name="merlin_12">
                <!-- 5.4 x 6.0 in, 12 cylinders, single-speed blower. Certificate: 1,140 bhp at 3,000 rpm, +9 lb/sq in, 14,750 ft.
                     The gate opens +12.5 lb/sq in above 98 % throttle. -->
                <minmp unit="INHG"> 8.0 </minmp>
                <maxmp unit="INHG"> 29.9 </maxmp>
                <displacement unit="IN3"> 1649.0 </displacement>
                <bore unit="IN"> 5.4 </bore>
                <stroke unit="IN"> 6.0 </stroke>
                <cylinders> 12 </cylinders>
                <cylinder-head-mass unit="LBS"> 12 </cylinder-head-mass>
                <compression-ratio> 6.0 </compression-ratio>
                <maxhp> {RATED_HP} </maxhp>
                <cycles> 4.0 </cycles>
                <idlerpm> 600.0 </idlerpm>
                <maxrpm> {MAX_RPM} </maxrpm>
                <maxthrottle> 1.0 </maxthrottle>
                <minthrottle> 0.0 </minthrottle>
                <sparkfaildrop> 0.05 </sparkfaildrop>
                <volumetric-efficiency> {VE} </volumetric-efficiency>
                <bsfc unit="LBS/HP*HR"> {BSFC} </bsfc>
                <boost-loss-factor> 0.0 </boost-loss-factor>
                <dynamic-fmep unit="PA"> {FMEP_SPEED} </dynamic-fmep>
                <static-fmep unit="PA"> {FMEP_REST} </static-fmep>
                <ram-air-factor> {RAM} </ram-air-factor>
                <boostoverride> 0 </boostoverride>
                <numboostspeeds> 1 </numboostspeeds>
                <takeoffboost unit="INHG"> {TAKEOFF_BOOST * PSI:.3f} </takeoffboost>
                <ratedboost1 unit="INHG"> {BOOST * PSI:.3f} </ratedboost1>
                <ratedpower1> {RATED_HP} </ratedpower1>
                <ratedrpm1> {MAX_RPM} </ratedrpm1>
                <ratedaltitude1> {STATIC_FT:.0f} </ratedaltitude1>
            </piston_engine>
            <thruster>
                <location unit="IN"> {at(0.45, 0, 0)} </location>
                <orient unit="DEG"> <roll> 0.0 </roll> <pitch> 0.0 </pitch> <yaw> 0.0 </yaw> </orient>
                <sense> 1 </sense>
                <propeller name="rotol_3b">
                    <!-- Tables generated by tools/propeller_map.py from design/rotol_3b.json: NACA TR 658. -->
                    <!-- No inertia published: ESTIMATE. -->
                    <ixx> 40.0 </ixx>
                    <diameter unit="IN"> {DIAMETER * 12:.2f} </diameter>
                    <numblades> 3 </numblades>
                    <gearratio> {1 / GEAR_RATIO:.5f} </gearratio>
                    <!-- Not the fine stop, which the governor in the flight control system holds at {FINE:g} deg. JSBSim's running start opens
                         the throttle fully with the blades frozen at this angle. At the fine stop it ends at 3,650 rpm and tips the aircraft on its nose,
                         at the coarse stop it stalls the engine. -->
                    <minpitch> {START_ANGLE} </minpitch>
                    <maxpitch> {COARSE} </maxpitch>
                    <minrpm> {MIN_RPM * GEAR_RATIO:.1f} </minrpm>
                    <maxrpm> {MAX_RPM * GEAR_RATIO:.1f} </maxrpm>
                    <!-- The flight control system governs. JSBSim's own governor swings from stop to stop in the half-second steps of a running start. -->
                    <constspeed> 0 </constspeed>
                    <table name="C_THRUST" type="internal">
                        <tableData>
{PROPELLER.body("ct")}
                        </tableData>
                    </table>
                    <table name="C_POWER" type="internal">
                        <tableData>
{PROPELLER.body("cp")}
                        </tableData>
                    </table>
                </propeller>
            </thruster>
        </engine>
    </propulsion>
"""


def tip_loss_force():
    """What the propeller tips lose to compressibility, against the thrust (NACA TR 639; see propeller_map.py)."""
    e = "propulsion/engine[0]"
    return f"""        <force name="propeller-tip-loss" frame="BODY">
            <function>
                <product>
                    <max> <property>{e}/thrust-lbs</property> <value> 0 </value> </max>
                    <difference>
                        <table>
                            <independentVar lookup="row">fcs/propeller-advance-ratio</independentVar>
                            <independentVar lookup="column">fcs/propeller-power-coefficient</independentVar>
                            <independentVar lookup="table">fcs/propeller-tip-mach</independentVar>
{PROPELLER.loss_table(" " * 28)}                        </table>
                        <value> 1 </value>
                    </difference>
                </product>
            </function>
            <location unit="IN"> {at(0.45, 0, 0)} </location>
            <direction> <x> 1 </x> <y> 0 </y> <z> 0 </z> </direction>
        </force>
"""


def exhaust_force():
    """Thrust of the six ejector exhausts, in proportion to the power."""
    return f"""        <force name="exhaust" frame="BODY">
            <function>
                <product>
                    <max> <property>propulsion/engine[0]/power-hp</property> <value> 0 </value> </max>
                    <value> {EXHAUST} </value>
                </product>
            </function>
            <location unit="IN"> {at(1.36, 0, 0.12)} </location>
            <direction> <x> 1 </x> <y> 0 </y> <z> 0 </z> </direction>
        </force>
"""


def propeller_state():
    """What the tip loss depends on, from the propeller's true speed."""
    e = "propulsion/engine[0]"
    rpm = op("max", v(300), p(f"{e}/engine-rpm"))
    out = fcs("fcs/propeller-tip-mach", op("quotient", op("product", rpm, v(propeller_map.tip_mach_factor(DIAMETER, GEAR_RATIO))), p("atmosphere/a-fps")))
    out += fcs("fcs/propeller-advance-ratio", op("quotient", p("velocities/vt-fps"), op("product", rpm, v(DIAMETER * GEAR_RATIO / 60))))
    cubed = op("pow", op("product", rpm, v(GEAR_RATIO / 60)), v(3))
    return out + fcs("fcs/propeller-power-coefficient", op("quotient", op("product", p(f"{e}/power-hp"), v(550 / DIAMETER**5)), op("product", p("atmosphere/rho-slugs_ft3"), cubed)))


def engine_channel():
    """Automatic mixture, blower heating and the constant-speed governor, as vehicles/p38g does them."""
    e = "propulsion/engine[0]"
    disc = DIAMETER * GEAR_RATIO / 60
    out = """            <switch name="fcs/mixture-phi">
                <default value="1.20"/>
                <test logic="AND" value="0.0"> fcs/mixture-cmd-norm[0] LT 0.08 </test>
            </switch>
"""
    out += fcs("fcs/mixture-amc", op("product", p("fcs/mixture-phi"), p("atmosphere/P-psf"), v(3.6349e-4)), "fcs/mixture-pos-norm[0]")
    # A gear-driven blower heats the charge by its tip speed, whatever the throttle does.
    out += fcs(f"{e}/charge-density-factor", op("quotient", p("atmosphere/T-R"), op("sum", p("atmosphere/T-R"), op("product", v(CHARGE_RISE), op("pow", op("quotient", p(f"{e}/engine-rpm"), v(MAX_RPM)), v(2))))))
    out += fcs(f"{e}/charge-volumetric-efficiency", op("product", p(f"{e}/charge-density-factor"), v(VE)), f"{e}/volumetric-efficiency")
    out += fcs(f"{e}/governor-rpm-req", op("sum", v(MIN_RPM), op("product", p("fcs/advance-cmd-norm[0]"), op("difference", v(MAX_RPM), v(MIN_RPM)))))
    out += fcs("fcs/governor-advance-ratio", op("quotient", p("velocities/vt-fps"), op("product", p(f"{e}/governor-rpm-req"), v(disc))))
    ready = op("product", op("difference", p(f"{e}/map-inhg"), v(10)), p(f"{e}/charge-density-factor"), v(READY))
    power = op("product", op("max", p(f"{e}/power-hp"), ready), v(550))
    speed = op("pow", op("quotient", p(f"{e}/governor-rpm-req"), v(60 / GEAR_RATIO)), v(3))
    out += fcs("fcs/governor-power-coefficient", op("quotient", power, op("product", op("max", v(1e-4), p("atmosphere/rho-slugs_ft3")), speed, v(DIAMETER**5))))
    out += fcs("fcs/governor-rpm-trim-rate", op("product", op("difference", p(f"{e}/engine-rpm"), p(f"{e}/governor-rpm-req")), v(0.01)))
    out += """            <integrator name="fcs/governor-rpm-trim">
                <input> fcs/governor-rpm-trim-rate </input>
                <c1> 1.0 </c1>
                <clipto> <min> -6.0 </min> <max> 6.0 </max> </clipto>
            </integrator>
"""
    beta = f"""<table>
                    <independentVar lookup="row">fcs/governor-advance-ratio</independentVar>
                    <independentVar lookup="column">fcs/governor-power-coefficient</independentVar>
                    <tableData>
{PROPELLER.body("beta")}
                    </tableData>
                </table>"""
    governed = op("max", v(FINE), op("min", v(COARSE), op("sum", beta, p("fcs/governor-rpm-trim"))))
    return out + fcs("fcs/governor-blade-angle", governed, f"{e}/blade-angle") + propeller_state()


def surface(name, source, low, high, output):
    """A control surface moved in proportion to its command."""
    return f"""            <aerosurface_scale name="{name}">
                <input>{source}</input>
                <range> <min> {low} </min> <max> {high} </max> </range>
                <output>{output}</output>
            </aerosurface_scale>
"""


def moved(name, source, seconds, output):
    """A part driven at a steady rate."""
    return f"""            <kinematic name="{name}">
                <input>{source}</input>
                <traverse>
                    <setting> <position> 0 </position> <time> 0 </time> </setting>
                    <setting> <position> 1 </position> <time> {seconds} </time> </setting>
                </traverse>
                <output>{output}</output>
            </kinematic>
"""


# Share of full aileron the pilot can hold, by dynamic pressure. NACA L-334 found the ailerons very heavy at speed;
# the numbers are ESTIMATES.
HEAVY = [(0, 1.0), (75, 1.0), (125, 0.75), (190, 0.48), (260, 0.30), (400, 0.16), (520, 0.10)]


def undercarriage():
    """Leg positions, oleo travel, wheel turns and castor for the exterior; channel numbers as in tools/gear.py."""
    out = ""
    for unit, word in ((1, "left"), (2, "right")):
        # JSBSim leaves a leg's own position at 1 unless it is written, and the fixed tail wheel has none.
        out += fcs(f"fcs/{word}-leg", p("gear/gear-pos-norm"), f"gear/unit[{unit}]/pos-norm")
    for unit, slide, turn, roll in ((1, 2, 4, WHEEL_ROLL), (2, 3, 5, WHEEL_ROLL), (0, None, 7, TAIL_ROLL)):
        if slide:
            out += fcs(f"fcs/oleo-{unit}", op("max", v(0), op("min", v(1), op("quotient", p(f"gear/unit[{unit}]/compression-ft"), v(gear.STROKE * FT)))), f"systems/door[{slide}]/pos-norm")
        rate = op("ifthen", op("gt", p(f"gear/unit[{unit}]/WOW"), v(0.5)), op("quotient", p(f"gear/unit[{unit}]/wheel-speed-fps"), v(roll)), v(0))
        out += fcs(f"fcs/wheel-rate-{unit}", rate)
        out += f"""            <integrator name="fcs/wheel-turns-{unit}">
                <input> fcs/wheel-rate-{unit} </input>
                <c1> 1.0 </c1>
            </integrator>
"""
        out += fcs(f"fcs/wheel-angle-{unit}", op("fraction", op("sum", op("fraction", p(f"fcs/wheel-turns-{unit}")), v(1))), f"systems/door[{turn}]/pos-norm")
    return out + fcs("fcs/castor", op("sum", v(0.5), op("quotient", p("gear/unit[0]/steering-angle-deg"), v(360))), "systems/door[6]/pos-norm")


def controls():
    """Engine, surfaces, flaps, gear and the extra movements."""
    pitch = op("max", v(-1), op("min", v(1), op("sum", p("fcs/elevator-cmd-norm"), p("fcs/pitch-trim-cmd-norm"))))
    rudder = op("max", v(-1), op("min", v(1), op("sum", p("fcs/rudder-cmd-norm"), p("fcs/yaw-trim-cmd-norm"))))
    return f"""    <flight_control name="FCS: spitfire2a">
        <property value="0.2">fcs/coolant-flap-right-norm</property>
        <channel name="Engine">
{engine_channel()}        </channel>
        <channel name="Pitch">
{fcs("fcs/pitch-sum", pitch)}{surface("fcs/elevator-control", "fcs/pitch-sum", -0.50, 0.40, "fcs/elevator-pos-rad")}        </channel>
        <channel name="Roll">
{fcs("fcs/aileron-force-limited", op("product", p("fcs/aileron-cmd-norm"), lookup("aero/qbar-psf", HEAVY)))}{surface("fcs/left-aileron-control", "fcs/aileron-force-limited", -0.47, 0.42, "fcs/left-aileron-pos-rad")}{surface("fcs/right-aileron-control", "-fcs/aileron-force-limited", -0.47, 0.42, "fcs/right-aileron-pos-rad")}        </channel>
        <channel name="Yaw">
{fcs("fcs/yaw-sum", rudder)}{surface("fcs/rudder-control", "fcs/yaw-sum", -0.48, 0.48, "fcs/rudder-pos-rad")}        </channel>
        <channel name="Pneumatics and hydraulics">
            <!-- No operating times were found: 3 s for the pneumatic split flaps and 9 s for the gear are ESTIMATES. -->
{moved("fcs/flap-drive", "fcs/flap-cmd-norm", 3, "fcs/flap-pos-norm")}{fcs("fcs/flap-angle", op("product", p("fcs/flap-pos-norm"), v(FLAP_DEG)), "fcs/flap-pos-deg")}{moved("fcs/gear-drive", "gear/gear-cmd-norm", 9, "gear/gear-pos-norm")}{moved("systems/radiator-flap", "fcs/coolant-flap-right-norm", 4, "systems/door[1]/pos-norm")}        </channel>
        <channel name="Undercarriage">
{undercarriage()}        </channel>
    </flight_control>
"""


LIFT_SLOPE, LIFT_ZERO = 0.0795, -2.8  # per deg and deg: lifting line at aspect ratio 5.63; mean incidence 1.1 deg on a 2 % cambered section


def lift_table():
    """Lift coefficient by body angle of attack and flap angle: straight, then a rounded stall."""
    slope, zero = LIFT_SLOPE, LIFT_ZERO
    flaps = {0: (0.0, CL_CLEAN), FLAP_DEG: (0.47, CL_FLAP)}
    alphas = [-20, -12, -4, 0, 4, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 20, 22, 25, 30, 40, 90]
    out = [" " * 34 + "".join(f"{f:>10g}" for f in flaps)]
    for a in alphas:
        line = ""
        for shift, peak in flaps.values():
            reach = (peak - shift) / slope + zero  # where the straight line would touch the peak
            knee, top = reach - 2.5, reach + 2.5
            value = slope * (a - zero) + shift
            if knee < a <= top:
                value = peak - slope * (top - a) ** 2 / 10
            elif a > top:
                value = max(peak - 0.030 * (a - top), 0.45 * peak * (90 - a) / 60)
            line += f"{max(value, -0.90):>10.4f}"
        out.append(" " * 24 + f"{math.radians(a):>10.4f}" + line)
    return "\n".join(out)


def term(name, *factors):
    """One coefficient times its state variables."""
    body = "".join(f"                    {v(f) if isinstance(f, (int, float)) else f if f.startswith('<') else p(f)}\n" for f in factors)
    return f"""            <function name="aero/coefficient/{name}">
                <product>
{body}                </product>
            </function>
"""


Q, SW, BW, CW = "aero/qbar-psf", "metrics/Sw-sqft", "metrics/bw-ft", "metrics/cbarw-ft"
QT = "aero/tail-qbar-psf"
WASH = 0.8  # share of the far wake speed that reaches the tail, ESTIMATE
WASHED = 0.135  # half of the 27 % of the wing behind the propeller: share of the lift that feels the wash, ESTIMATE
QW = "aero/wing-qbar-psf"
INDUCED = AREA / (math.pi * SPAN**2)
GROUND = "aero/ground-influence"  # share of the ideal induced drag and angle that the ground takes away
B2, C2 = "aero/bi2vel", "aero/ci2vel"
ROLL, PITCH, YAW = "velocities/p-aero-rad_sec", "velocities/q-aero-rad_sec", "velocities/r-aero-rad_sec"


def tail_terms():
    """Derivatives the sourced tail areas give by strip theory; all ESTIMATES."""
    volume = TAIL_AREA * TAIL_ARM / (AREA * MAC)
    slope = 3.5  # per radian at the tail's aspect ratio of 3.3
    fin = FIN_AREA * FIN_ARM / (AREA * SPAN)
    return {
        "Cmde": -slope * 0.52 * 0.95 * volume, "Cmq": -1.15 * 2 * slope * volume * TAIL_ARM / MAC,
        "Cmadot": -0.45 * 2 * slope * volume * TAIL_ARM / MAC, "Cmalpha": -0.55 * slope * 0.95 * volume + (0.314 - 0.25) * 4.55 + 0.20,
        "Cnb": 2.7 * fin - 0.035, "Cnr": -2 * 2.7 * fin * FIN_ARM / SPAN - 0.015, "Cndr": -2.7 * 0.62 * fin,
    }


def ground_influence():
    """The mirror wing under the ground, by Wieselsberger and Prandtl (NACA TM 77, equations 3 and 4)."""
    # The report's h is the distance to the mirror wing: twice the height that JSBSim gives in spans.
    height = op("max", v(1 / 30), p("aero/h_b-mac-ft"))
    share = op("max", v(0), op("quotient", op("difference", v(1), op("product", v(1.32), height)), op("sum", v(1.05), op("product", v(7.4), height))))
    # The same share of the induced angle is saved: angle = share * INDUCED * lift coefficient, solved with the straight lift curve.
    slope = math.degrees(LIFT_SLOPE)
    gain = op("product", p(GROUND), v(INDUCED * slope))
    lifting = op("max", v(0), op("min", v(0.27), op("difference", p("aero/alpha-rad"), v(math.radians(LIFT_ZERO)))))
    angle = op("sum", p("aero/alpha-rad"), op("quotient", op("product", gain, lifting), op("difference", v(1), gain)))
    return f"""        <function name="{GROUND}">
            {share}
        </function>
        <function name="aero/wing-alpha-rad">
            {angle}
        </function>
"""


def aerodynamics():
    """The six axes."""
    t = tail_terms()
    wave = [(0.0, 0.0), (0.62, 0.0), (0.68, 0.001), (0.72, 0.004), (0.76, 0.012), (0.80, 0.030), (0.85, 0.065)]
    lift = f"""            <function name="aero/coefficient/CLalpha">
                <product>
                    {p(QW)}
                    {p(SW)}
                    <table>
                        <independentVar lookup="row">aero/wing-alpha-rad</independentVar>
                        <independentVar lookup="column">fcs/flap-pos-deg</independentVar>
                        <tableData>
{lift_table()}
                        </tableData>
                    </table>
                </product>
            </function>
""" + term("CLde", Q, SW, "fcs/elevator-pos-rad", 0.32)
    drag = term("CD0", Q, SW, CD0) + term("CDi", Q, SW, "aero/cl-squared", op("difference", v(INDUCED / OSWALD), op("product", v(INDUCED), p(GROUND))))
    drag += term("CDstall", Q, SW, lookup("aero/alpha-rad", [(-0.35, 0.10), (-0.21, 0.0), (0.21, 0.0), (0.31, 0.06), (0.44, 0.18), (1.57, 1.1)]))
    drag += term("CDmach", Q, SW, lookup("velocities/mach", wave))
    drag += term("CDflap", Q, SW, "fcs/flap-pos-norm", 0.070) + term("CDgear", Q, SW, "gear/gear-pos-norm", 0.021)
    drag += term("CDradiator", Q, SW, "systems/door[1]/pos-norm", 0.004) + term("CDbeta", Q, SW, "aero/mag-beta-rad", 0.10)
    side = term("CYb", Q, SW, "aero/beta-rad", -0.55) + term("CYdr", QT, SW, "fcs/rudder-pos-rad", 0.09)
    roll = term("Clb", Q, SW, BW, "aero/beta-rad", -0.075) + term("Clp", Q, SW, BW, B2, ROLL, -0.44)
    roll += term("Clr", Q, SW, BW, B2, YAW, 0.11) + term("Clda", Q, SW, BW, "fcs/left-aileron-pos-rad", 0.105)
    pitch = term("Cm0", Q, SW, CW, 0.015) + term("Cmalpha", Q, SW, CW, "aero/alpha-rad", t["Cmalpha"])
    pitch += term("Cmde", QT, SW, CW, "fcs/elevator-pos-rad", t["Cmde"]) + term("Cmq", Q, SW, CW, C2, PITCH, t["Cmq"])
    pitch += term("Cmadot", Q, SW, CW, C2, "aero/alphadot-rad_sec", t["Cmadot"]) + term("Cmflap", Q, SW, CW, "fcs/flap-pos-norm", -0.05)
    yaw = term("Cnb", Q, SW, BW, "aero/beta-rad", t["Cnb"]) + term("Cnr", QT, SW, BW, B2, YAW, t["Cnr"])
    yaw += term("Cnp", Q, SW, BW, B2, ROLL, -0.03) + term("Cndr", QT, SW, BW, "fcs/rudder-pos-rad", t["Cndr"])
    axes = (("LIFT", lift), ("DRAG", drag), ("SIDE", side), ("ROLL", roll), ("PITCH", pitch), ("YAW", yaw))
    # The tail stands in the propeller wash: far wake speed is twice the induced speed at the disc.
    wake = op("sum", p("velocities/vt-fps"), op("product", v(2 * WASH), p("propulsion/engine[0]/prop-induced-velocity_fps")))
    wash = f"""        <function name="{QT}">
            {op("product", v(0.5), p("atmosphere/rho-slugs_ft3"), op("pow", wake, v(2)))}
        </function>
        <function name="{QW}">
            {op("sum", op("product", v(1 - WASHED), p(Q)), op("product", v(WASHED), p(QT)))}
        </function>
{ground_influence()}"""
    return "    <aerodynamics>\n" + wash + "".join(f"""        <axis name="{n}">\n{body}        </axis>\n""" for n, body in axes) + "    </aerodynamics>\n"


def document():
    """The whole model. Forces act at the tested centre of gravity and the moments above are about the same point."""
    points = "".join(f"""        <location name="{n}" unit="IN"> {at(*w)} </location>\n""" for n, w in (("AERORP", (CG_S, 0, CG_Z)), ("EYEPOINT", (3.98, 0, 0.60)), ("VRP", (CG_S, 0, 0))))
    return f"""<?xml version="1.0"?>
<!-- Generated by vehicles/spitfire2a/tools/flight_model.py; do not edit. -->
<fdm_config name="spitfire2a" version="2.0" release="BETA">
    <fileheader>
        <author>Simulate Reference Flight Dynamics</author>
        <filecreationdate>2026-12-25</filecreationdate>
        <version>0.1</version>
        <description>Supermarine Spitfire Mk IIa, fitted to the A&amp;AEE trials of P7280 in 1940.</description>
    </fileheader>
    <metrics>
        <wingarea unit="FT2"> {AREA:.2f} </wingarea>
        <wingspan unit="FT"> {SPAN:.3f} </wingspan>
        <chord unit="FT"> {MAC:.3f} </chord>
        <htailarea unit="FT2"> {TAIL_AREA} </htailarea>
        <htailarm unit="FT"> {TAIL_ARM} </htailarm>
        <vtailarea unit="FT2"> {FIN_AREA:.2f} </vtailarea>
        <vtailarm unit="FT"> {FIN_ARM:.2f} </vtailarm>
{points}    </metrics>
{mass()}{ground()}{propulsion()}{controls()}    <external_reactions>
{tip_loss_force()}{exhaust_force()}    </external_reactions>
{aerodynamics()}</fdm_config>
"""


def main():
    """Writes the model with LF line endings."""
    path = os.path.join(ROOT, "fdm", "spitfire2a.xml")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(document())
    total = TARE + sum(w[1] for w in LOADS) + sum(t[4] for t in TANKS)
    print(f"loaded {total:.0f} lb, balance at station {CG_S:.3f} m, tare at {tare_at()[0]:.3f} m; {({k: round(x, 3) for k, x in tail_terms().items()})}")


if __name__ == "__main__":
    main()
