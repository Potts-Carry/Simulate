"""Propeller, exhausts, coolers, intake, blisters, mast, pitot head and landing gear.

Positions are solved points or readings of m11, m16, w01 and w02 laid flat; ESTIMATE marks the rest.
"""
import math

from shape import HALF, TOP, Part, curve, hull_x, lerp, orient, spread, table, wing_point, LEAD, TRAIL, world


def add(a, b, k=1.0):
    """a plus k times b."""
    return tuple(p + k * q for p, q in zip(a, b))


def cross(a, b):
    """Vector product."""
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    """Length one."""
    n = math.sqrt(sum(c * c for c in a))
    return tuple(c / n for c in a)


def lathe(part, start, end, profile, count=32, zone=None):
    """Solid of revolution: profile rows are distance along the axis and radius."""
    axis = unit(add(end, start, -1))
    side = unit(cross(axis, (0, 0, 1) if abs(axis[2]) < 0.9 else (1, 0, 0)))
    up = cross(side, axis)
    rows = []
    for d, r in profile:
        middle = add(start, axis, d)
        rows.append([add(add(middle, side, r * math.cos(2 * math.pi * (k % count) / count)), up, r * math.sin(2 * math.pi * (k % count) / count)) for k in range(count + 1)])
    part.solid(rows, True, zone)


def tube(part, a, b, r, r2=None, count=16):
    """A round bar."""
    size = math.sqrt(sum(c * c for c in add(b, a, -1)))
    lathe(part, a, b, [(0.0, r), (size, r if r2 is None else r2)], count)


BLADE_ROOT, HUB = 0.26, 0.485  # hub plane read from m16
RADIUS = 3.2766 / 2  # 10 ft 9 in, table in sources.json
# Radius, chord, blade angle at fine pitch, thickness ratio. Chord read from w01 and m16, twist and thickness ESTIMATE.
BLADE = ((0.26, 0.130, 58, 0.55), (0.36, 0.165, 54, 0.32), (0.50, 0.205, 49, 0.20), (0.75, 0.232, 41, 0.13), (1.00, 0.232, 34, 0.10), (1.25, 0.212, 29, 0.085),
         (1.45, 0.170, 25.5, 0.075), (1.56, 0.120, 24, 0.07), (1.615, 0.070, 23.5, 0.07), (1.6383, 0.012, 23, 0.07))


def propeller(kind):
    """Spinner and three blades. The Merlin XII turns the propeller clockwise as the pilot sees it."""
    radius = curve(table(kind))
    first = table(kind)[0][0]
    cone = Part("Propeller/Spinner", "propeller_spinner", "Spinner")
    run = [first + (0.64 - first) * (i / 30) ** 2 for i in range(31)]
    lathe(cone, world(0, 0, 0), world(0, 1, 0), [(s, max(radius(s), 0.001)) for s in run] + [(0.650, radius(0.64) - 0.004)], 48)
    column = [curve([(r[0], r[k]) for r in BLADE]) for k in (1, 2, 3)]
    blades = Part("Propeller/Blades", "propeller_blades", "Blade")
    for n in range(3):
        turn, rows = math.radians(120 * n), []
        for r in [0.20] + spread(BLADE_ROOT, 1.45, 0.07) + [1.5, 1.54, 1.575, 1.6, 1.62, 1.632, RADIUS]:
            chord, angle, thick = (c(max(r, BLADE_ROOT)) for c in column)
            a = math.radians(angle)
            ring = []
            for u, sign in [(u / 10, 1) for u in range(10, 0, -1)] + [(u / 10, -1) for u in range(10)]:
                u = (1 - math.cos(math.pi * u)) / 2
                t = sign * chord * thick * 0.5 * math.sqrt(max(0.0, 1 - (2 * u - 1) ** 2)) * (1.0 - 0.35 * u)
                c = (u - 0.42) * chord
                # leading edge turns towards the starboard side at the top and faces forward
                x, s = -c * math.cos(a) - t * math.sin(a), HUB + c * math.sin(a) - t * math.cos(a)
                ring.append((x * math.cos(turn) + r * math.sin(turn), s, r * math.cos(turn) - x * math.sin(turn)))
            rows.append([world(*p) for p in ring + ring[:1]])
        first = len(blades.t)
        blades.solid(rows)
        orient(blades, first)
    return [orient(cone), blades]


def loft(name, role, material, sections, flip=False, zone=None):
    """Closed loft through rings given as (x, s, z) lists."""
    part = Part(name, role, material)
    part.solid([[world(*p) for p in ring + ring[:1]] for ring in sections], flip, zone)
    return orient(part)


def oval(x, s, z, w, h, power=2.0, count=28, tilt=0.0):
    """Superellipse across the airframe; `tilt` moves the lower half aft per metre of height."""
    out = []
    for k in range(count):
        a = 2 * math.pi * k / count
        c, d = math.cos(a), math.sin(a)
        dz = h / 2 * math.copysign(abs(d) ** (2 / power), d)
        out.append((x + w / 2 * math.copysign(abs(c) ** (2 / power), c), s - tilt * dz, z + dz))
    return out


def exhausts():
    """Three ejectors a side, solved rear end EXR and stations from m16 and w01."""
    out = []
    for side in (1, -1):
        for n, (a, b) in enumerate(((0.862, 1.205), (1.195, 1.535), (1.525, 1.856))):
            rings = []
            for f, w, h in ((0.0, 0.03, 0.03), (0.012, 0.055, 0.052), (0.04, 0.076, 0.070), (0.09, 0.092, 0.084), (0.16, 0.100, 0.090), (0.6, 0.100, 0.090), (0.93, 0.084, 0.082), (1.0, 0.082, 0.080), (1.0, 0.066, 0.064), (0.88, 0.060, 0.058)):
                s = a + (b - a) * f
                rings.append(oval(side * (hull_x(s, 0.12) + 0.040 + 0.062 * f), s, 0.122 - 0.010 * f, w, h, 2.4))
            out.append(loft(f"Engine/{'Right' if side > 0 else 'Left'}Exhaust{n + 1}", "cabin_exterior", "Exhaust", rings, zone=lambda i, j: "Dark" if i >= 8 else None))
    return out


def radiator():
    """Starboard coolant radiator duct with its hinged exit flap; corners RADO and RADI are solved."""
    def ring(s, bottom, x0=0.640, x1=1.222, inset=0.0, top=-0.60):
        x0, x1, bottom, top = x0 + inset, x1 - inset, bottom + inset, top - inset
        r, out = 0.055, []
        slope = 0.1035 * 0.5  # the bottom follows the wing's rise only in part, m04
        for cx, cz, first in ((x1 - r, bottom + r + slope * 0.3, -90), (x0 + r, bottom + r - slope * 0.3, -180)):
            out.append([(cx + r * math.cos(math.radians(first + 90 * k / 5)), s, cz + r * math.sin(math.radians(first + 90 * k / 5))) for k in range(6)])
        low = out[1] + out[0]
        return low + [(x1, s, top), (x0, s, top)]
    lip = ((2.880, -0.935), (2.94, -0.948), (3.07, -0.958), (3.25, -0.952), (3.50, -0.915), (3.655, -0.885))
    rake = lambda ring_, k: [(x, s + k * (z + 0.94), z) for x, s, z in ring_]  # the lip leans forward at the top
    rings = [rake(ring(2.920, -0.930, inset=0.022), -0.22), rake(ring(2.880, -0.930, inset=0.018), -0.22), rake(ring(2.867, -0.932, inset=0.006), -0.22)]
    rings += [rake(ring(s, z), -0.22 * max(0.0, 1 - (s - 2.875) / 0.4)) for s, z in lip]
    rings += [ring(3.660, -0.880), ring(3.670, -0.868, inset=0.012), ring(3.60, -0.868, inset=0.014)]
    duct = loft("Cooling/RadiatorDuct", "wing_hardware", "SkinLower", rings, zone=lambda i, j: "Dark" if i in (0, len(rings) - 2) else None)
    dark = orient_end(duct, "Dark")
    plate = lambda s, z, t: [(0.652, s, z), (1.210, s, z + 0.016), (1.210, s, z + 0.016 + t), (0.652, s, z + t)]
    flap = loft("Cooling/RadiatorFlap", "wing_hardware", "SkinLower", [plate(3.672, -0.884, 0.006), plate(3.80, -0.915, 0.006), plate(3.975, -0.950, 0.005)])
    cheeks = []
    for x in (0.655, 1.207):
        lift = 0.016 if x > 1 else 0.0
        side = lambda e: [(x + e, 3.672, -0.884 + lift), (x + e, 3.965, -0.948 + lift), (x + e, 3.930, -0.86 + lift), (x + e, 3.690, -0.80 + lift)]
        cheeks.append(loft(f"Cooling/RadiatorCheek{'Outer' if x > 1 else 'Inner'}", "wing_hardware", "SkinLower", [side(-0.002), side(0.002)]))
    return [dark, flap] + cheeks


def orient_end(part, material, ends=2):
    """Paints the two end caps, which close the openings."""
    centres = {}  # the triangles of one cap share its middle point
    for i, t in enumerate(part.t):
        for v in t:
            centres.setdefault(v, []).append(i)
    fans = sorted((v for v in centres), key=lambda v: (-len(centres[v]), v))[:ends]
    for v in fans:
        if len(centres[v]) >= 12:
            for i in centres[v]:
                part.zone[i] = material
    return part


def oil_cooler():
    """Port oil cooler: round lip at OILF, body faired to the wing, narrower outlet pipe."""
    x = -1.0
    rows = ((2.86, 0.124, 0.124, -0.836), (2.80, 0.130, 0.130, -0.836), (2.79, 0.146, 0.146, -0.836), (2.80, 0.160, 0.160, -0.836), (2.86, 0.176, 0.174, -0.833),
            (3.0, 0.192, 0.196, -0.826), (3.25, 0.200, 0.210, -0.812), (3.5, 0.190, 0.205, -0.800), (3.75, 0.165, 0.185, -0.785), (3.93, 0.140, 0.165, -0.775), (3.955, 0.130, 0.155, -0.775), (3.90, 0.118, 0.140, -0.775))
    rings = [oval(x, s, z, w, h, 2.0, 32) for s, w, h, z in rows]
    body = loft("Cooling/OilCooler", "wing_hardware", "SkinLower", rings, zone=lambda i, j: "Dark" if i in (0, len(rings) - 2) else None)
    pylon = [[(x - w, s, z), (x + w, s, z), (x + w, s, -0.60), (x - w, s, -0.60)] for s, w, z in ((2.88, 0.055, -0.80), (2.98, 0.088, -0.80), (3.25, 0.097, -0.80), (3.6, 0.086, -0.78), (3.885, 0.054, -0.715))]
    return [orient_end(body, "Dark"), loft("Cooling/OilCoolerFairing", "wing_hardware", "SkinLower", pylon)]


def intake():
    """Carburettor air intake on the centreline: an upright-sided oval lip at INT with a long tail."""
    rows = ((2.06, 0.178, 0.092, -0.845), (2.015, 0.184, 0.098, -0.845), (2.008, 0.198, 0.112, -0.845), (2.02, 0.208, 0.120, -0.845), (2.10, 0.214, 0.128, -0.840),
            (2.30, 0.212, 0.145, -0.822), (2.55, 0.190, 0.145, -0.800), (2.75, 0.150, 0.120, -0.790), (2.95, 0.06, 0.05, -0.790))
    rings = [oval(0.0, s, z, w, h, 3.0, 32) for s, w, h, z in rows]
    return [orient_end(loft("Engine/AirIntake", "cabin_exterior", "SkinLower", rings, zone=lambda i, j: "Dark" if i == 0 else None), "Dark")]


def blister(name, x, s0, s1, z, tall, out, material="Skin", lean=0.0):
    """A streamlined bulge on the hull side."""
    rings = []
    for i in range(13):
        f = i / 12
        g = max(0.02, math.sin(math.pi * f ** 0.72) ** 0.75) if 0 < f < 1 else 0.02
        s = s0 + (s1 - s0) * f
        zc = z + lean * (s - s0)
        at = hull_x(s, zc) if zc < TOP(s) - 0.01 else 0.0
        rings.append(oval(math.copysign(at, x), s, zc, 2 * out * g, tall * g, 2.0, 20))
    return loft(name, "cabin_exterior", material, rings)


def scoop(name, z, s0, s1, tall, out):
    """A small forward-facing air scoop on the starboard cowling, solved from m04 and m17."""
    rings = [oval(hull_x(s, z), s, z, 2 * out * g, tall * h, 2.0, 20) for s, g, h in
             [(s0 + 0.03, 0.7, 0.8), (s0, 0.85, 0.88), (s0, 1.0, 1.0)] + [(s0 + (s1 - s0) * f, max(0.03, 1 - f**2.2), max(0.05, 1 - f**2.6)) for f in (0.2, 0.4, 0.6, 0.75, 0.87, 0.95, 1.0)]]
    return orient_end(loft(name, "cabin_exterior", "Skin", rings, zone=lambda i, j: "Dark" if i == 0 else None), "Dark", 1)


def nose_fittings():
    """Coffman starter blister to starboard, small outlet pipe to port and the cam-cover bumps."""
    out = [blister("Engine/CoffmanBlister", 1, 0.765, 0.985, -0.112, 0.105, 0.034, lean=-0.10)]
    out.append(blister("Engine/CoffmanBlisterFront", 1, 0.745, 0.86, -0.105, 0.06, 0.02))
    pipe = Part("Engine/PortOutlet", "cabin_exterior", "Skin")
    tube(pipe, world(-hull_x(1.15, -0.13) + 0.012, 1.150, -0.132), world(-hull_x(1.36, -0.14) - 0.006, 1.360, -0.140), 0.030, 0.024)
    out.append(orient(pipe))
    out.append(blister("Engine/PortUpperBump", -1, 1.80, 2.02, 0.352, 0.062, 0.030))  # solved from m07, m10 and m16
    out.append(blister("Engine/PortLowerBump", -1, 1.86, 2.00, 0.268, 0.048, 0.024))
    out += [scoop("Engine/StarboardLowerScoop", 0.363, 1.955, 2.095, 0.060, 0.030), scoop("Engine/StarboardUpperScoop", 0.410, 1.945, 2.045, 0.040, 0.022)]
    return out


def aerials():
    """Mast behind the canopy, pitot head under the port wing, tail light."""
    mast = Part("Fuselage/Mast", "cabin_exterior", "Skin")
    ring = lambda s, z, c, t: [world(t / 2 * math.sin(2 * math.pi * (k % 16) / 16), s - c / 2 * math.cos(2 * math.pi * (k % 16) / 16), z) for k in range(17)]
    mast.solid([ring(4.885, 0.66, 0.080, 0.036), ring(4.872, 1.05, 0.046, 0.022), ring(4.862, 1.34, 0.020, 0.012), ring(4.860, 1.366, 0.010, 0.008)])
    out = [orient(mast)]
    x = -4.495  # solved from m04, m10 and m16
    top = wing_point(-x, (2.86 - LEAD(-x)) / (TRAIL(-x) - LEAD(-x)), -1)[1]
    post = [[(x - 0.006, a, z), (x + 0.006, a, z), (x + 0.006, b, z), (x - 0.006, b, z)] for a, b, z in ((2.79, 2.93, top + 0.03), (2.81, 2.915, -0.555))]
    out.append(loft("Wing/PitotMast", "wing_hardware", "SkinLower", post))
    head = Part("Wing/PitotHead", "wing_hardware", "Metal")
    lathe(head, world(x, 2.68, -0.563), world(x, 2.91, -0.563), [(0.0, 0.006), (0.01, 0.010), (0.10, 0.013), (0.215, 0.013), (0.23, 0.006)], 12)
    out.append(orient(head))
    for side, word, colour in ((1, "Right", "NavGreen"), (-1, "Left", "NavRed")):
        lamp = Part(f"Wing/{word}NavLight", "wing_hardware", colour)
        s, z = wing_point(5.36, 0.0, 0)
        lathe(lamp, world(side * 5.36, s - 0.022, z), world(side * 5.36, s + 0.05, z), [(0.0, 0.004), (0.006, 0.014), (0.022, 0.021), (0.05, 0.020)], 14)
        out.append(orient(lamp))
    lamp = Part("Tail/TailLight", "rudder", "Metal")
    lathe(lamp, world(0, 9.179, 0.362), world(0, 9.08, 0.362), [(0.0, 0.004), (0.01, 0.012), (0.04, 0.018), (0.09, 0.018)], 12)
    out.append(orient(lamp))
    return out


TYRE, TYRE_WIDTH = 0.285, 0.19  # m04, m07 and i08, about 10 mm; the NACA circle is 0.317
HUB_X, HUB_S, HUB_Z = 0.889, 2.420, -1.598  # extended and unloaded, solved from m10; track 5 ft 10 in
# Rounded part of the gear cover, metres forward of and down the leg axis, read on the cover plane in m10 and m11 (10 mm apart)
COVER_AFT = ((0.0, -0.095), (0.4, -0.140), (0.7, -0.177), (1.0, -0.221))
COVER_AFT_DOWN = ((0.0, 0.590), (0.4, 0.645), (0.7, 0.691), (1.0, 0.792))
COVER_FORE = ((0.0, 0.095), (0.2, 0.180), (0.4, 0.275), (0.6, 0.355), (0.8, 0.378), (1.0, 0.364))
COVER_FORE_DOWN = ((0.0, 0.560), (0.2, 0.585), (0.4, 0.645), (0.6, 0.760), (0.8, 0.860), (1.0, 0.961))
COVER_OUT, COVER_DISH = -0.052, 0.026  # the strip lies inboard of the leg; the front rim is dished towards the wheel (m10 both sides, m11)
PIVOT, FOOT = (0.754, 2.575, -0.700), (0.784, 2.425, -1.600)  # leg axis solved from m04, m07 and m10


def torus(part, centre, axis, radius, half, count=40):
    """Tyre with a rounded shoulder."""
    shoulder = [(-half * 0.55, radius * 0.60), (-half * 0.92, radius * 0.70), (-half, radius * 0.82), (-half * 0.86, radius * 0.93), (-half * 0.5, radius * 0.99), (0, radius),
                (half * 0.5, radius * 0.99), (half * 0.86, radius * 0.93), (half, radius * 0.82), (half * 0.92, radius * 0.70), (half * 0.55, radius * 0.60)]
    lathe(part, add(centre, axis, -1), centre, [(1 + d, r) for d, r in shoulder], count)


def main_gear(side):
    """Leg, wheel and fairing of one side, extended and unloaded."""
    word = "Right" if side > 0 else "Left"
    hub, pivot, foot = world(side * HUB_X, HUB_S, HUB_Z), world(side * PIVOT[0], *PIVOT[1:]), world(side * FOOT[0], *FOOT[1:])
    axle = unit((side, 0, 0.05))
    leg = Part(f"Gear/{word}Leg", "cabin_exterior", "Metal")
    direction = add(foot, pivot, -1)
    for a, b, r in ((0.0, 0.62, 0.040), (0.60, 0.635, 0.047), (0.62, 1.0, 0.031)):
        tube(leg, add(pivot, direction, a), add(pivot, direction, b), r, count=20)
    tube(leg, add(foot, axle, -0.045), add(hub, axle, 0.06), 0.034)
    tyre = Part(f"Gear/{word}Tyre", "cabin_exterior", "Rubber")
    torus(tyre, hub, axle, TYRE, TYRE_WIDTH / 2)
    wheel = Part(f"Gear/{word}Wheel", "cabin_exterior", "Metal")
    lathe(wheel, add(hub, axle, -0.07), add(hub, axle, 0.07), [(0.0, 0.128), (0.012, 0.146), (0.128, 0.146), (0.13, 0.134), (0.105, 0.124), (0.10, 0.055), (0.13, 0.050), (0.135, 0.03)], 40)
    # flat cover on the inboard side: a strip along the leg, then part of a disc cut off level with the hub
    down = unit(direction)
    fore = unit(cross(down, axle))
    if fore[1] < 0:
        fore = tuple(-c for c in fore)
    size = math.sqrt(sum(c * c for c in direction))
    face = add(pivot, axle, COVER_OUT)
    edges = [((-0.095, d), (0.095, d)) for d in spread(0.03, 0.55, 0.13)]
    edges += [((curve(COVER_AFT)(t), curve(COVER_AFT_DOWN)(t)), (curve(COVER_FORE)(t), curve(COVER_FORE_DOWN)(t))) for t in spread(0.02, 1.0, 0.07)]
    ring = lambda aft, front, t: [add(add(add(face, down, d), fore, k), axle, e + COVER_DISH * min(1.0, max(0.0, (k - 0.095) / 0.26)) ** 2) for (k, d), e in ((aft, 0.0), (front, 0.0), (front, -t), (aft, -t))]
    cover = Part(f"Gear/{word}Cover", "cabin_exterior", "SkinLower")
    cover.solid([(lambda r: r + r[:1])(ring(aft, front, 0.010)) for aft, front in edges])
    return [orient(p) for p in (leg, tyre, wheel, cover)]


def tail_wheel():
    """Fixed castoring tail wheel, read from m16."""
    leg = Part("Gear/TailLeg", "cabin_exterior", "Metal")
    tube(leg, world(0, 8.150, -0.110), world(0, 8.385, -0.300), 0.030, 0.026)
    for side in (1, -1):
        a = [(side * 0.052, 8.36, -0.30), (side * 0.052, 8.41, -0.40), (side * 0.052, 8.60, -0.38), (side * 0.052, 8.58, -0.32)]
        first = len(leg.t)
        ring = lambda k: [world(x + k, s, z) for x, s, z in a + a[:1]]
        leg.solid([ring(-0.004), ring(0.004)])
        orient(leg, first)
    first = len(leg.t)
    ring = lambda x: [world(x, s, z) for s, z in ((8.36, -0.285), (8.345, -0.34), (8.40, -0.405), (8.43, -0.33), (8.36, -0.285))]
    leg.solid([ring(-0.055), ring(0.055)])
    orient(leg, first)
    tyre = Part("Gear/TailTyre", "cabin_exterior", "Rubber")
    torus(tyre, world(0, 8.560, -0.351), (1, 0, 0), 0.122, 0.045, 32)
    hub = Part("Gear/TailHub", "cabin_exterior", "Metal")
    lathe(hub, world(-0.046, 8.560, -0.351), world(0.046, 8.560, -0.351), [(0.0, 0.02), (0.008, 0.074), (0.084, 0.074), (0.092, 0.02)], 24)
    return [leg, orient(tyre), orient(hub)]


def build(spinner, gear):
    """Every detail part."""
    parts = propeller(spinner) + exhausts() + radiator() + oil_cooler() + intake() + nose_fittings() + aerials() + tail_wheel()
    return parts + (main_gear(1) + main_gear(-1) if gear else [])
