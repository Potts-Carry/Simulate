"""Build the simulator's offline radio catalog. See ../data/README.md."""

import csv
import hashlib
import io
from pathlib import Path
import struct
import sys
import zipfile


def read_rows(path, member):
    with zipfile.ZipFile(path) as archive:
        name = next(n for n in archive.namelist() if Path(n).name == member)
        with archive.open(name) as fh:
            yield from csv.DictReader(io.TextIOWrapper(fh, encoding="utf-8-sig"))


# The FAA's codes for a back course that is usable, with or without restrictions.
USABLE_BACK_COURSE = {"Y", "N", "R"}


def variation(row, key):
    return float(row[key]) * (-1 if row[key + "_HEMIS"] == "W" else 1)


def antenna(lat, lon, ft):
    return round(1e7 * float(lat)), round(1e7 * float(lon)), float(ft or 0) * 0.3048


def site(row, elevation="SITE_ELEVATION"):
    return antenna(row["LAT_DECIMAL"], row["LONG_DECIMAL"], row[elevation])


def ils_key(row):
    return tuple(row[k] for k in ("SITE_NO", "RWY_END_ID", "ILS_LOC_ID", "SYSTEM_TYPE_CODE"))


def localizers(path):
    glides = {
        ils_key(row): row for row in read_rows(path, "ILS_GS.csv")
        if row["COMPONENT_STATUS"].startswith("OPERATIONAL") and row["G_S_ANGLE"]
    }
    # Every system in this table is built around a localizer, an LDA or SDF too.
    for row in read_rows(path, "ILS_BASE.csv"):
        if not row["COMPONENT_STATUS"].startswith("OPERATIONAL") or not row["APCH_BEAR"]:
            continue
        gs = glides.get(ils_key(row))
        slope = (*site(gs), float(gs["G_S_ANGLE"])) if gs else (0, 0, 0, 0)
        kind = "B" if row["BK_COURSE_STATUS_CODE"] in USABLE_BACK_COURSE else "I"
        yield (
            round(1000 * float(row["LOC_FREQ"])), "I" + row["ILS_LOC_ID"], kind,
            *site(row), variation(row, "MAG_VAR"), float(row["APCH_BEAR"]), *slope,
        )


def vors(nasr, world):
    for row in read_rows(nasr, "NAV_BASE.csv"):
        if row["NAV_TYPE"] not in {"VOR/DME", "VOR", "VORTAC"}:
            continue
        if not row["NAV_STATUS"].startswith("OPERATIONAL"):
            continue
        service = {"VL": "V", "VH": "W"}.get(row["ALT_CODE"], row["ALT_CODE"] or "L")
        yield (
            round(1000 * float(row["FREQ"])), row["NAV_ID"], service, *site(row, "ELEV"),
            variation(row, "MAG_VARN"), 0, 0, 0, 0, 0,
        )
    with world.open(encoding="utf-8-sig") as fh:
        for row in csv.DictReader(fh):
            if row["iso_country"] in {"US", "PR", "GU", "VI", "MP", "AS", "UM"}:
                continue
            if row["type"] not in {"VOR-DME", "VOR", "VORTAC"}:
                continue
            freq = int(row["frequency_khz"])
            if not 108000 <= freq < 118000 or freq % 50 or is_loc(freq):
                continue
            if not row["ident"].isascii() or not row["ident"].isalnum():
                continue
            position = antenna(row["latitude_deg"], row["longitude_deg"], row["elevation_ft"])
            mag = float(row["slaved_variation_deg"] or row["magnetic_variation_deg"] or 0)
            yield (freq, row["ident"], "L", *position, mag, 0, 0, 0, 0, 0)


def is_loc(khz):
    return khz < 112000 and (khz // 100) % 2 == 1


def catalog(folder):
    nav, ils, global_nav = (folder / name for name in ("NAV.zip", "ILS.zip", "navaids.csv"))
    for path in (nav, ils, global_nav):
        print(hashlib.sha256(path.read_bytes()).hexdigest(), path.name)
    records = sorted([*vors(nav, global_nav), *localizers(ils)])
    encoded = bytearray()
    for freq, ident, kind, *values in records:
        if is_loc(freq) != (kind in "BI") or freq % 50 or not 1 <= len(ident) <= 4:
            raise ValueError((freq, ident, kind))
        encoded.extend(struct.pack("<4sBc iif ff iiff", ident.encode("ascii"), (freq - 108000) // 50,
                                   kind.encode("ascii"), *values))
    print(len(records), "stations,", sum(s[2] in "BI" for s in records), "localizers,",
          sum(s[2] == "B" for s in records), "of them with a back course,",
          sum(s[-1] > 0 for s in records), "glide slopes")
    return encoded


if __name__ == "__main__":
    data = catalog(Path(sys.argv[1]))
    (Path(__file__).resolve().parents[1] / "data" / "radios.bin").write_bytes(data)
