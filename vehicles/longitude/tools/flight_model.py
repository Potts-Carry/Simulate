#!/usr/bin/env python3
"""Writes fdm/longitude.xml, the JSBSim flight model of the Citation Longitude (Model 700).

Weights, stations, thrust ratings, limits and fuel come from type certificate data sheet
UK.TC.A.00068 issue 1. Aerodynamic coefficients are fitted: no source publishes them. The
targets they are fitted to are in performance/poh_benchmarks.json.

Structural frame: x fuselage station (in aft of datum), y butt line (in right), z inches
above the cabin centreline, as in tools/shape.py.
"""
import math
import os

HERE = os.path.dirname(os.path.abspath(__file__))
IN = 1 / 0.0254
S_FT2, B_FT, C_FT = 537.27, 68.90, 118.99 / 12
LEMAC, MAC = 402.02, 118.99
NOSE_FS = 14.17  # estimated, see design/sources.json
BOW, BOW_FS = 23600.0, 441.0
RATED = 7665.0


def fs(s_m):
    """Fuselage station of a point s_m metres aft of the nose."""
    return NOSE_FS + s_m * IN


def table(rows, cols, data, indent=24):
    """A two-way JSBSim table body."""
    pad = " " * indent
    out = [pad + " " * 10 + "".join(f"{c:>10g}" for c in cols)]
    out += [pad + f"{r:>10g}" + "".join(f"{v:>10.4f}" for v in line) for r, line in zip(rows, data)]
    return "\n".join(out)


def one_way(pairs, indent=24):
    """A one-way JSBSim table body."""
    return "\n".join(" " * indent + f"{a:>10g}{b:>10.4f}" for a, b in pairs)


# Net thrust over the take-off rating, by Mach (row) and altitude (column).
MACHS = [0.0, 0.2, 0.4, 0.6, 0.8, 0.9]
ALTS = [-1000, 0, 10000, 20000, 30000, 36089, 41000, 45000, 51000]
THRUST = [
    [1.02, 1.00, 0.800, 0.600, 0.425, 0.330, 0.262, 0.216, 0.160],
    [0.85, 0.83, 0.690, 0.530, 0.388, 0.306, 0.243, 0.200, 0.149],
    [0.70, 0.69, 0.590, 0.475, 0.360, 0.288, 0.228, 0.188, 0.140],
    [0.62, 0.61, 0.530, 0.440, 0.342, 0.276, 0.219, 0.181, 0.135],
    [0.57, 0.56, 0.500, 0.422, 0.336, 0.272, 0.216, 0.179, 0.133],
    [0.56, 0.55, 0.490, 0.418, 0.334, 0.270, 0.214, 0.177, 0.132],
]
IDLE = [[0.045 * (1 - 1.1 * m) * max(0.2, 1 - h / 60000) for h in ALTS] for m in MACHS]


def lift_table():
    """Lift coefficient by angle of attack and flap angle: linear, then a rounded stall."""
    slope, zero = 0.0875, -1.0
    flaps = {0: (0.0, 1.32, 16.0), 7: (0.16, 1.42, 15.2), 15: (0.36, 1.53, 14.2), 35: (0.73, 1.76, 12.8)}
    alphas = [-20, -12, -4, 0, 4, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 20, 25, 40, 90]
    rows = []
    for a in alphas:
        line = []
        for shift, peak, at in flaps.values():
            linear = slope * (a - zero) + shift
            knee = at - 2 * (at - ((peak - shift) / slope + zero)) if peak else at
            if a <= knee:
                value = linear
            elif a <= at:  # parabola tangent to the line, flat at the peak
                value = peak - slope / (2 * (at - knee)) * (at - a) ** 2
            else:
                value = peak - 0.045 * (a - at) if a < at + 8 else max(0.0, (peak - 0.36) * (90 - a) / (90 - at - 8))
            line.append(max(value, -0.95))
        rows.append(line)
    return table([math.radians(a) for a in alphas], list(flaps), rows)


def contact(kind, name, x, y, z, spring, damp, steer=0.0, brake="NONE"):
    """One ground contact."""
    gear = kind == "BOGEY"
    extra = (
        f"""
            <rolling_friction> 0.016 </rolling_friction>""" if gear else ""
    )
    tail = (
        f"""
            <damping_coeff_rebound unit="LBS/FT/SEC"> {damp * 2:.0f} </damping_coeff_rebound>
            <max_steer unit="DEG"> {steer:.1f} </max_steer>
            <brake_group> {brake} </brake_group>
            <retractable> 1 </retractable>""" if gear else ""
    )
    return f"""        <contact type="{kind}" name="{name}">
            <location unit="IN"> <x> {x:.2f} </x> <y> {y:.2f} </y> <z> {z:.2f} </z> </location>
            <static_friction> 0.80 </static_friction>
            <dynamic_friction> 0.50 </dynamic_friction>{extra}
            <spring_coeff unit="LBS/FT"> {spring:.0f} </spring_coeff>
            <damping_coeff unit="LBS/FT/SEC"> {damp:.0f} </damping_coeff>{tail}
        </contact>
"""


GROUND_Z = (3.58 - 5.91 - 0.0) * IN  # drawn static ground line, in below the centreline
NOSE_X, MAIN_X = fs(1.92), fs(1.92 + 9.63)
NOSE_SAG, MAIN_SAG = 3.0, 4.2  # static oleo and tyre travel, in (estimated)


def ground():
    """Landing gear at the published wheelbase and tread, and the structure behind it."""
    out = contact("BOGEY", "NOSE", NOSE_X, 0, GROUND_Z - NOSE_SAG, 10200, 1400, 80.0)
    for name, y in (("LEFT", -58.0), ("RIGHT", 58.0)):
        out += contact("BOGEY", f"{name}_MAIN", MAIN_X, y, GROUND_Z - MAIN_SAG, 39100, 5500, 0.0, name)
    out += contact("STRUCTURE", "TAIL", fs(17.6), 0, -20.0, 60000, 9000)
    out += contact("STRUCTURE", "BELLY", fs(11.0), 0, -69.5, 90000, 12000)
    out += contact("STRUCTURE", "NOSE_CONE", fs(1.0), 0, -39.0, 60000, 9000)
    for name, y in (("LEFT_WINGTIP", -372.0), ("RIGHT_WINGTIP", 372.0)):
        out += contact("STRUCTURE", name, fs(13.7), y, -27.0, 30000, 5000)
    return out


def engine(index, side, y):
    """One AS907-2-1S and its direct thruster."""
    return f"""        <engine>
            <feed> {index} </feed>
            <turbine_engine name="AS907-2-1S_{side}">
                <milthrust unit="LBS"> {RATED:.1f} </milthrust>
                <bypassratio> 4.2 </bypassratio>
                <tsfc> 0.765 </tsfc>
                <idlen1> 25.0 </idlen1>
                <idlen2> 58.0 </idlen2>
                <maxn1> 96.8 </maxn1>
                <maxn2> 98.6 </maxn2>
                <augmented> 0 </augmented>
                <injected> 0 </injected>
                <function name="IdleThrust">
                    <table>
                        <independentVar lookup="row">velocities/mach</independentVar>
                        <independentVar lookup="column">atmosphere/density-altitude</independentVar>
                        <tableData>
{table(MACHS, ALTS, IDLE)}
                        </tableData>
                    </table>
                </function>
                <function name="MilThrust">
                    <table>
                        <independentVar lookup="row">velocities/mach</independentVar>
                        <independentVar lookup="column">atmosphere/density-altitude</independentVar>
                        <tableData>
{table(MACHS, ALTS, THRUST)}
                        </tableData>
                    </table>
                </function>
            </turbine_engine>
            <thruster>
                <location unit="IN"> <x> {fs(16.2):.2f} </x> <y> {y:.2f} </y> <z> {0.20 * IN:.2f} </z> </location>
                <orient unit="DEG"> <roll> 0 </roll> <pitch> 0 </pitch> <yaw> 0 </yaw> </orient>
                <direct name="nozzle_{side}"/>
            </thruster>
        </engine>
"""


def tank(y):
    """One wing tank."""
    return f"""        <tank type="FUEL">
            <location unit="IN"> <x> 422.39 </x> <y> {y:.1f} </y> <z> -40.0 </z> </location>
            <capacity unit="LBS"> 7255.5 </capacity>
            <contents unit="LBS"> 2750.0 </contents>
            <density unit="LBS/GAL"> 6.70 </density>
        </tank>
"""


def readouts():
    """Gauge properties JSBSim's turbine does not publish itself."""
    out = ""
    for n in (0, 1):
        e = f"propulsion/engine[{n}]"
        out += f"""            <fcs_function name="{e}/itt-c">
                <function>
                    <table>
                        <independentVar lookup="row">{e}/n2</independentVar>
                        <tableData>
                            0.0     15.0
                           20.0    250.0
                           58.0    520.0
                           80.0    680.0
                           92.0    830.0
                           98.6    940.0
                          100.0    955.0
                        </tableData>
                    </table>
                </function>
            </fcs_function>
"""
    return out


def surface(name, source, low, high, output):
    """A control surface moved in proportion to its command."""
    return f"""            <aerosurface_scale name="{name}">
                <input>{source}</input>
                <range> <min> {low} </min> <max> {high} </max> </range>
                <output>{output}</output>
            </aerosurface_scale>
"""


def steering(limit_deg):
    """The nose wheel, turned by the pedals."""
    return f"""            <!-- JSBSim's positive rudder yaws the nose left and its positive steering turns
                 right, so the linkage from the pedals reverses the sign. -->
            <pure_gain name="fcs/nosewheel-steering">
                <input>fcs/rudder-cmd-norm</input>
                <gain> -{limit_deg} </gain>
                <output>fcs/steer-pos-deg</output>
            </pure_gain>
"""


def total(name, inputs):
    """A command summed from pilot, trim and damper, held to full travel."""
    lines = "".join(f"                <input>{i}</input>\n" for i in inputs)
    return f"""            <summer name="{name}">
{lines}                <clipto> <min> -1.0 </min> <max> 1.0 </max> </clipto>
            </summer>
"""


def controls():
    """Flight controls: cable elevator and ailerons, roll spoilers, wired rudder, electric flaps."""
    return f"""    <flight_control name="FCS: longitude">
        <property value="0.0"> fcs/yaw-damper-cmd-norm </property>
        <channel name="Engine readouts">
{readouts()}        </channel>
        <channel name="Pitch">
{total("fcs/pitch-sum", ["fcs/elevator-cmd-norm", "fcs/pitch-trim-cmd-norm"])}            <!-- Control feel, fitted: travel per unit command shrinks as dynamic pressure grows. -->
            <fcs_function name="fcs/pitch-feel">
                <function>
                    <product>
                        <property>fcs/pitch-sum</property>
                        {lookup(Q, [(0, 1.0), (70, 1.0), (130, 0.50), (180, 0.30), (350, 0.20)])}
                    </product>
                </function>
            </fcs_function>
{surface("fcs/elevator-control", "fcs/pitch-feel", -0.50, 0.40, "fcs/elevator-pos-rad")}        </channel>
        <channel name="Roll">
{total("fcs/roll-sum", ["fcs/aileron-cmd-norm", "fcs/roll-trim-cmd-norm"])}{surface("fcs/left-aileron-control", "fcs/roll-sum", -0.35, 0.35, "fcs/left-aileron-pos-rad")}{surface("fcs/right-aileron-control", "-fcs/roll-sum", -0.35, 0.35, "fcs/right-aileron-pos-rad")}        </channel>
        <channel name="Yaw">
            <washout_filter name="fcs/yaw-rate-washed">
                <input>velocities/r-rad_sec</input>
                <c1> 0.30 </c1>
            </washout_filter>
            <pure_gain name="fcs/yaw-damper-demand">
                <input>fcs/yaw-rate-washed</input>
                <gain> 1.6 </gain>
                <clipto> <min> -0.2 </min> <max> 0.2 </max> </clipto>
            </pure_gain>
            <switch name="fcs/yaw-damper-output">
                <default value="0.0"/>
                <test logic="AND" value="fcs/yaw-damper-demand">
                    fcs/yaw-damper-cmd-norm gt 0.5
                    gear/unit[1]/WOW eq 0
                    gear/unit[2]/WOW eq 0
                </test>
            </switch>
{total("fcs/yaw-sum", ["fcs/rudder-cmd-norm", "fcs/yaw-trim-cmd-norm", "fcs/yaw-damper-output"])}{surface("fcs/rudder-control", "fcs/yaw-sum", -0.44, 0.44, "fcs/rudder-pos-rad")}{steering(80.0)}        </channel>
        <channel name="Flaps">
            <fcs_function name="fcs/flap-detents">
                <function>
                    <table>
                        <independentVar lookup="row">fcs/flap-cmd-norm</independentVar>
                        <tableData>
                            0.0000   0.0
                            0.2000   7.0
                            0.4286  15.0
                            1.0000  35.0
                        </tableData>
                    </table>
                </function>
                <output>fcs/flap-pos-deg</output>
            </fcs_function>
            <aerosurface_scale name="fcs/flap-norm">
                <input>fcs/flap-pos-deg</input>
                <domain> <min> 0.0 </min> <max> 35.0 </max> </domain>
                <range> <min> 0.0 </min> <max> 1.0 </max> </range>
                <output>fcs/flap-pos-norm</output>
            </aerosurface_scale>
        </channel>
    </flight_control>
"""


def term(name, *factors):
    """One coefficient times its state variables."""
    body = "".join(
        f"                    <value> {f} </value>\n" if isinstance(f, (int, float)) else
        f"                    {f}\n" if f.startswith("<") else
        f"                    <property>{f}</property>\n"
        for f in factors
    )
    return f"""            <function name="aero/coefficient/{name}">
                <product>
{body}                </product>
            </function>
"""


def lookup(prop, pairs):
    """A one-way table factor."""
    return f"""<table>
                        <independentVar lookup="row">{prop}</independentVar>
                        <tableData>
{one_way(pairs, 28)}
                        </tableData>
                    </table>"""


Q, SW, BW, CW = "aero/qbar-psf", "metrics/Sw-sqft", "metrics/bw-ft", "metrics/cbarw-ft"
P, YR, Q2 = "aero/bi2vel", "velocities/r-aero-rad_sec", "aero/ci2vel"
MACH = "velocities/mach"
SLOPE = [(0.0, 1.0), (0.3, 1.02), (0.5, 1.08), (0.7, 1.20), (0.8, 1.29), (0.85, 1.31), (0.95, 1.18)]


def aerodynamics():
    """The six axes."""
    lift = f"""            <function name="aero/coefficient/CLalpha">
                <product>
                    <property>{Q}</property>
                    <property>{SW}</property>
                    {lookup(MACH, SLOPE)}
                    <table>
                        <independentVar lookup="row">aero/alpha-rad</independentVar>
                        <independentVar lookup="column">fcs/flap-pos-deg</independentVar>
                        <tableData>
{lift_table()}
                        </tableData>
                    </table>
                </product>
            </function>
"""
    lift += term("CLq", Q, SW, Q2, "velocities/q-aero-rad_sec", 7.5)
    lift += term("CLde", Q, SW, "fcs/elevator-pos-rad", 0.42)
    wave = [(0.0, 0.0), (0.74, 0.0), (0.79, 0.0016), (0.82, 0.0042), (0.84, 0.0078), (0.86, 0.0100), (0.88, 0.0190), (0.92, 0.045), (1.0, 0.085)]
    drag = term("CD0", Q, SW, 0.0200)
    drag += term("CDi", Q, SW, "aero/cl-squared", round(1 / (math.pi * 8.84 * 0.82), 5))
    drag += term("CDmach", Q, SW, lookup(MACH, wave))
    drag += term("CDflap", Q, SW, lookup("fcs/flap-pos-deg", [(0, 0), (7, 0.006), (15, 0.017), (35, 0.062)]))
    drag += term("CDgear", Q, SW, "gear/gear-pos-norm", 0.0170)
    drag += term("CDbeta", Q, SW, "aero/mag-beta-rad", 0.16)
    side = term("CYb", Q, SW, "aero/beta-rad", -0.85)
    side += term("CYdr", Q, SW, "fcs/rudder-pos-rad", 0.19)
    roll = term("Clb", Q, SW, BW, "aero/beta-rad", -0.115)
    roll += term("Clp", Q, SW, BW, P, "velocities/p-aero-rad_sec", -0.45)
    roll += term("Clr", Q, SW, BW, P, YR, 0.14)
    roll += term("Clda", Q, SW, BW, "fcs/left-aileron-pos-rad", lookup(MACH, [(0.0, 0.135), (0.5, 0.120), (0.85, 0.075)]))
    roll += term("Cldr", Q, SW, BW, "fcs/rudder-pos-rad", 0.022)
    pitch = term("Cm0", Q, SW, CW, 0.036)
    pitch += term("Cmalpha", Q, SW, CW, "aero/alpha-rad", lookup(MACH, [(0.0, -1.25), (0.7, -1.45), (0.85, -1.75), (0.95, -2.3)]))
    pitch += term("Cmde", Q, SW, CW, "fcs/elevator-pos-rad", lookup(MACH, [(0.0, -1.70), (0.5, -1.60), (0.85, -1.15), (0.95, -0.80)]))
    pitch += term("Cmq", Q, SW, CW, Q2, "velocities/q-aero-rad_sec", -23.0)
    pitch += term("Cmadot", Q, SW, CW, Q2, "aero/alphadot-rad_sec", -8.0)
    pitch += term("Cmflap", Q, SW, CW, "fcs/flap-pos-norm", -0.11)
    pitch += term("Cmgear", Q, SW, CW, "gear/gear-pos-norm", -0.008)
    yaw = term("Cnb", Q, SW, BW, "aero/beta-rad", 0.135)
    yaw += term("Cnp", Q, SW, BW, P, "velocities/p-aero-rad_sec", -0.035)
    yaw += term("Cnr", Q, SW, BW, P, YR, -0.24)
    yaw += term("Cndr", Q, SW, BW, "fcs/rudder-pos-rad", -0.105)
    yaw += term("Cnda", Q, SW, BW, "fcs/left-aileron-pos-rad", 0.004)
    axes = (("LIFT", lift), ("DRAG", drag), ("SIDE", side), ("ROLL", roll), ("PITCH", pitch), ("YAW", yaw))
    body = "".join(f'        <axis name="{n}">\n{b}        </axis>\n' for n, b in axes)
    return f"    <aerodynamics>\n{body}    </aerodynamics>\n"


def model():
    """The whole document."""
    return f"""<?xml version="1.0"?>
<fdm_config name="longitude" version="2.0" release="BETA">
    <!-- Generated by vehicles/longitude/tools/flight_model.py; do not edit. -->
    <fileheader>
        <author>Simulate Reference Flight Dynamics</author>
        <filecreationdate>2026-12-25</filecreationdate>
        <version>0.1</version>
        <description>
            Cessna Citation Longitude (Model 700), two Honeywell AS907-2-1S turbofans of 7,665 lb.
            Weights, limits and stations: type certificate data sheet UK.TC.A.00068 issue 1.
            Aerodynamics and thrust lapse are fitted to published performance; they are not
            manufacturer data.
        </description>
    </fileheader>
    <metrics>
        <wingarea unit="FT2"> {S_FT2} </wingarea>
        <wingspan unit="FT"> {B_FT} </wingspan>
        <chord unit="FT"> {C_FT:.4f} </chord>
        <htailarea unit="FT2"> 138.3 </htailarea>
        <htailarm unit="FT"> 32.5 </htailarm>
        <vtailarea unit="FT2"> 108.0 </vtailarea>
        <vtailarm unit="FT"> 26.5 </vtailarm>
        <location name="AERORP" unit="IN"> <x> {LEMAC + MAC / 4:.2f} </x> <y> 0 </y> <z> -20.0 </z> </location>
        <location name="EYEPOINT" unit="IN"> <x> {fs(3.42):.2f} </x> <y> -20.5 </y> <z> 24.0 </z> </location>
        <location name="VRP" unit="IN"> <x> {LEMAC + MAC / 4:.2f} </x> <y> 0 </y> <z> 0 </z> </location>
    </metrics>
    <mass_balance>
        <!-- Basic operating weight {BOW:.0f} lb (manufacturer). Its station is chosen inside the
             certified envelope; inertias are estimated from radii of gyration. -->
        <ixx unit="SLUG*FT2"> 42000 </ixx>
        <iyy unit="SLUG*FT2"> 113000 </iyy>
        <izz unit="SLUG*FT2"> 148000 </izz>
        <emptywt unit="LBS"> {BOW:.1f} </emptywt>
        <location name="CG" unit="IN"> <x> {BOW_FS} </x> <y> 0 </y> <z> -10.0 </z> </location>
        <pointmass name="Passengers and baggage">
            <weight unit="LBS"> 800.0 </weight>
            <location name="POINTMASS" unit="IN"> <x> 400.0 </x> <y> 0 </y> <z> -10.0 </z> </location>
        </pointmass>
        <pointmass name="Aft baggage">
            <weight unit="LBS"> 0.0 </weight>
            <location name="POINTMASS" unit="IN"> <x> 520.0 </x> <y> 0 </y> <z> -10.0 </z> </location>
        </pointmass>
    </mass_balance>
    <ground_reactions>
{ground()}    </ground_reactions>
    <propulsion>
{tank(-150.0)}{tank(150.0)}{engine(0, "left", -2.02 * IN)}{engine(1, "right", 2.02 * IN)}    </propulsion>
{controls()}{aerodynamics()}</fdm_config>
"""


if __name__ == "__main__":
    with open(os.path.join(HERE, "..", "fdm", "longitude.xml"), "w", encoding="utf-8", newline="\n") as f:
        f.write(model())
