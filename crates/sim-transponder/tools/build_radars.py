"""Build the simulator's list of airport beacon radars. See ../data/README.md."""

import csv
import hashlib
import io
from pathlib import Path
import struct
import sys
import zipfile

FOOT = 0.3048
# Surveillance radars carry a beacon antenna; BCN is one without the primary radar. A
# precision approach radar questions nobody.
KINDS = {"ASR", "ARSR", "BCN"}


def tables(path):
    """Rows by table, from the CSV archive inside a 28-day subscription."""
    with zipfile.ZipFile(path) as outer:
        name = next(n for n in outer.namelist() if n.startswith("CSV_Data/") and n.endswith("_CSV.zip"))
        inner = zipfile.ZipFile(io.BytesIO(outer.read(name)))
    found = {}
    for table in ("RDR", "APT_BASE"):
        with inner.open(table + ".csv") as fh:
            found[table] = list(csv.DictReader(io.TextIOWrapper(fh, encoding="utf-8-sig")))
    return found


def catalog(path):
    data = tables(path)
    airports = {row["ARPT_ID"]: row for row in data["APT_BASE"]}
    wanted = [row for row in data["RDR"] if row["RADAR_TYPE"] in KINDS]
    placed = {row["FACILITY_ID"] for row in wanted if row["FACILITY_TYPE"] == "AIRPORT"}
    print(len(placed), "airports;", sum(r["FACILITY_TYPE"] != "AIRPORT" for r in wanted), "radars without a place")
    encoded = bytearray()
    for ident in sorted(placed):
        row = airports[ident]
        encoded.extend(struct.pack("<4siif", ident.encode("ascii"), round(1e7 * float(row["LAT_DECIMAL"])),
                                   round(1e7 * float(row["LONG_DECIMAL"])), float(row["ELEV"]) * FOOT))
    return encoded


if __name__ == "__main__":
    source = Path(sys.argv[1])
    print(hashlib.sha256(source.read_bytes()).hexdigest(), source.name)
    built = catalog(source)
    print(hashlib.sha256(built).hexdigest(), "radars.bin", len(built), "bytes")
    (Path(__file__).resolve().parents[1] / "data" / "radars.bin").write_bytes(built)
