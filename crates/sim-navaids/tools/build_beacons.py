"""Build the simulator's DME, NDB, marker and course-width catalog. See ../data/README.md."""

import csv
import hashlib
import io
import math
from pathlib import Path
import struct
import sys
import zipfile

FOOT = 0.3048
NAUTICAL_MILE = 1852.0
# Powers and ranges of the NDB classes in the FAA's own NAV record layout, by watts.
NDB_RANGES_NM = ((50.0, 25.0), (2000.0, 50.0), (math.inf, 75.0))
LOCATOR_RANGE_NM = 15.0
# FAA standard service volumes for DME, by the first letter of the class.
DME_RANGES_NM = {"T": 25.0, "L": 40.0, "H": 130.0}
MARKERS = {"OM": "O", "MM": "M", "IM": "I"}
# Annex 10: full scale is this far off the centre line at the threshold, and at most 3 degrees.
HALF_WIDTH_AT_THRESHOLD_M = 0.155 / 0.00145
WIDEST_HALF_WIDTH_DEG = 3.0
# LDA and SDF, with and without DME. Their courses need not lead over the threshold, so its
# distance says nothing about their beams.
DIRECTIONAL_AIDS = {"LA", "DD", "SF", "SD"}
# Assumed for those with no width listed: the most common one, and the widest allowed.
USUAL_AID_WIDTH_DEG = 6.0
# Assumed path of an approach that lists no glide slope. Over the outer markers of those that
# list one, a path of 3 degrees to the threshold is 0.95 to 1.13 times as high as theirs.
NOMINAL_PATH_DEG = 3.0


def tables(path):
    """Rows by table, from the CSV archive inside a 28-day subscription."""
    with zipfile.ZipFile(path) as outer:
        name = next(n for n in outer.namelist() if n.startswith("CSV_Data/") and n.endswith("_CSV.zip"))
        inner = zipfile.ZipFile(io.BytesIO(outer.read(name)))
    found = {}
    for table in ("NAV_BASE", "ILS_BASE", "ILS_GS", "ILS_DME", "ILS_MKR", "APT_RWY_END"):
        with inner.open(table + ".csv") as fh:
            found[table] = list(csv.DictReader(io.TextIOWrapper(fh, encoding="utf-8-sig")))
    return found


def listed_widths(path):
    """Course widths in degrees, by identifier and frequency in hertz, from the FAA's coded
    procedures: ARINC 424 localizer records, which are the subsection I of section P."""
    found = {}
    with zipfile.ZipFile(path) as archive, archive.open("FAACIFP18") as fh:
        for line in io.TextIOWrapper(fh, encoding="ascii"):
            if line.startswith("S") and line[4:6] == "P " and line[12] == "I" and line[83:87].strip():
                found[line[13:17].strip(), int(line[22:27]) * 10_000] = int(line[83:87]) / 100
    return found


def working(row, key="COMPONENT_STATUS"):
    return row[key].startswith("OPERATIONAL")


def ils_key(row):
    return row["SITE_NO"], row["RWY_END_ID"]


def site(row, elevation, prefix=""):
    return (float(row[prefix + "LAT_DECIMAL"]), float(row[prefix + "LONG_DECIMAL"]),
            float(row[elevation] or 0) * FOOT)


def paired_hz(channel):
    """The VHF channel a DME channel is paired with, or None for the unpaired ones."""
    number, mode = int(channel[:-1]), channel[-1]
    if 17 <= number <= 59:
        khz = 108_000 + 100 * (number - 17)
    elif 70 <= number <= 126:
        khz = 112_300 + 100 * (number - 70)
    else:
        return None
    return 1000 * (khz + (50 if mode == "Y" else 0))


def dmes(data):
    for row in data["NAV_BASE"]:
        if not row["CHAN"] or not working(row, "NAV_STATUS"):
            continue
        hz = paired_hz(row["CHAN"])
        if hz is None:
            continue
        prefix = "TACAN_DME_" if row["TACAN_DME_LAT_DECIMAL"] else ""
        reach = DME_RANGES_NM[(row["DME_SSV"] or "L").removeprefix("D")[0]]
        yield "D", row["NAV_ID"], hz, *site(row, "ELEV", prefix), reach, 0.0
    for row in data["ILS_DME"]:
        hz = paired_hz(row["CHANNEL"]) if row["CHANNEL"] else None
        if hz and working(row):
            yield "D", "I" + row["ILS_LOC_ID"], hz, *site(row, "SITE_ELEVATION"), DME_RANGES_NM["T"], 0.0


def ndbs(data):
    for row in data["NAV_BASE"]:
        if row["NAV_TYPE"] not in {"NDB", "NDB/DME"} or not working(row, "NAV_STATUS"):
            continue
        code = row["NDB_CLASS_CODE"]
        if row["PWR_OUTPUT"]:
            reach = next(nm for watts, nm in NDB_RANGES_NM if float(row["PWR_OUTPUT"]) < watts)
        elif code.startswith(("LOM", "LMM")):
            reach = LOCATOR_RANGE_NM
        else:
            reach = {"M": 25.0, "HH": 75.0}.get("HH" if code.startswith("HH") else code[:1], 50.0)
        yield "N", row["NAV_ID"], round(1000 * float(row["FREQ"])), *site(row, "ELEV"), reach, 0.0


def separation_m(a, b):
    north = math.radians(a[0] - b[0]) * 6_371_000
    east = math.radians(a[1] - b[1]) * 6_371_000 * math.cos(math.radians(a[0]))
    return math.hypot(north, east)


def threshold(end):
    """Where aircraft land on a runway end, which may be a displaced threshold."""
    if end["LAT_DISPLACED_THR_DECIMAL"]:
        return float(end["LAT_DISPLACED_THR_DECIMAL"]), float(end["LONG_DISPLACED_THR_DECIMAL"])
    return float(end["LAT_DECIMAL"]), float(end["LONG_DECIMAL"])


def markers(data):
    glides = {ils_key(row): row for row in data["ILS_GS"] if row["G_S_ANGLE"]}
    courses = {ils_key(row): row for row in data["ILS_BASE"] if row["APCH_BEAR"]}
    ends = {ils_key(row): row for row in data["APT_RWY_END"]}
    for row in data["ILS_MKR"]:
        kind, glide, course = MARKERS.get(row["ILS_COMP_TYPE_CODE"]), glides.get(ils_key(row)), courses.get(ils_key(row))
        if kind is None or course is None or not working(row):
            continue
        if glide:
            foot, angle = site(glide, "SITE_ELEVATION"), float(glide["G_S_ANGLE"])
        else:
            foot, angle = threshold(ends[ils_key(row)]), NOMINAL_PATH_DEG
        height = separation_m(site(row, "SITE_ELEVATION"), foot) * math.tan(math.radians(angle))
        east = float(course["MAG_VAR"]) * (-1 if course["MAG_VAR_HEMIS"] == "W" else 1)
        yield (kind, row["ILS_LOC_ID"], 75_000_000, *site(row, "SITE_ELEVATION"),
               (float(course["APCH_BEAR"]) + east) % 360, height)


def widths(data, listed):
    ends = {ils_key(row): row for row in data["APT_RWY_END"]}
    for row in data["ILS_BASE"]:
        if not working(row):
            continue
        ident, hz = "I" + row["ILS_LOC_ID"], round(1e6 * float(row["LOC_FREQ"]))
        if (ident, hz) in listed:
            half = listed[ident, hz] / 2
        elif row["SYSTEM_TYPE_CODE"] in DIRECTIONAL_AIDS:
            half = USUAL_AID_WIDTH_DEG / 2
        else:
            reach = separation_m(site(row, "SITE_ELEVATION"), threshold(ends[ils_key(row)]))
            half = math.degrees(math.atan(HALF_WIDTH_AT_THRESHOLD_M / reach))
        yield ("W", ident, hz, *site(row, "SITE_ELEVATION"), min(half, WIDEST_HALF_WIDTH_DEG), 0.0)


def catalog(subscription, procedures):
    data, listed = tables(subscription), listed_widths(procedures)
    records = sorted({*dmes(data), *ndbs(data), *markers(data), *widths(data, listed)},
                     key=lambda r: (r[0], r[2], r[1], r[3], r[4]))
    encoded = bytearray()
    for kind, ident, hz, lat, lon, elevation, first, second in records:
        if not 1 <= len(ident) <= 4 or not ident.isascii():
            raise ValueError((kind, ident))
        encoded.extend(struct.pack("<c4sIiifff", kind.encode("ascii"), ident.encode("ascii"), hz,
                                   round(1e7 * lat), round(1e7 * lon), elevation, first, second))
    for kind in "DNOMIW":
        print(kind, sum(r[0] == kind for r in records))
    return encoded


if __name__ == "__main__":
    sources = [Path(name) for name in sys.argv[1:]]
    for source in sources:
        print(hashlib.sha256(source.read_bytes()).hexdigest(), source.name)
    built = catalog(*sources)
    print(hashlib.sha256(built).hexdigest(), "beacons.bin", len(built), "bytes")
    (Path(__file__).resolve().parents[1] / "data" / "beacons.bin").write_bytes(built)
