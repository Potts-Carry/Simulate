#!/usr/bin/env python3
"""Pack non-default vehicle syspacks into compact SMPK1 .simpack archives + index.json.

Used both by Trunk's post_build hook (`--web`, writing into `$TRUNK_STAGING_DIR/hangar/`)
and standalone (`--out <dir>`) for populating a desktop `~/hangar` folder.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import struct
import sys
import zlib
from pathlib import Path

MAGIC = b"SMPK1\x00\x00\x00"


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def build_simpack(
    pack_id: str,
    name: str,
    family: str,
    family_name: str,
    entries_src: list[tuple[str, Path]],
) -> tuple[bytes, dict]:
    entries_meta: list[dict] = []
    payload = bytearray()
    for rel_path, src_path in entries_src:
        raw = src_path.read_bytes()
        skip_compress = rel_path.endswith(".ao") or raw.startswith(b"AOZ2")
        if skip_compress:
            stored = raw
            compressed = False
        else:
            z = zlib.compress(raw, level=9)
            if len(z) < len(raw):
                stored = z
                compressed = True
            else:
                stored = raw
                compressed = False
        entries_meta.append(
            {
                "path": rel_path,
                "offset": len(payload),
                "stored_len": len(stored),
                "raw_len": len(raw),
                "compressed": compressed,
                "sha256": sha256_hex(raw),
            }
        )
        payload.extend(stored)

    header = {
        "version": 1,
        "id": pack_id,
        "name": name,
        "family": family,
        "family_name": family_name,
        "entries": entries_meta,
    }
    header_json = json.dumps(header, separators=(",", ":")).encode("utf-8")
    blob = bytearray()
    blob.extend(MAGIC)
    blob.extend(struct.pack("<I", len(header_json)))
    blob.extend(header_json)
    blob.extend(payload)
    return bytes(blob), header


def syspack_entries(pkg_dir: Path, extra_files: list[tuple[str, Path]]) -> tuple[dict, list[tuple[str, Path]]]:
    manifest_path = pkg_dir / "syspack.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    entries: list[tuple[str, Path]] = [("syspack.json", manifest_path)]
    for rel in sorted(manifest.get("assets", {}).keys()):
        entries.append((rel, pkg_dir / rel))
    entries.extend(extra_files)
    return manifest, entries


def default_specs(root: Path) -> list[tuple[str, str, str, Path, list[tuple[str, Path]]]]:
    ao_dir = root / "adapters/sim-maplibre/src/usd_aircraft/builtin/data"
    return [
        ("c172p", "c172", "Cessna 172 Skyhawk", root / "vehicles/c172p", [("ao/d_ecjb.ao", ao_dir / "d_ecjb.ao"), ("ao/d_ecjb.light", ao_dir / "d_ecjb.light")]),
        ("p38g", "p38", "Lockheed P-38 Lightning", root / "vehicles/p38g", [("ao/p38g.ao", ao_dir / "p38g.ao"), ("ao/p38g.light", ao_dir / "p38g.light")]),
        ("wp3d", "p3", "Lockheed P-3 / WP-3D Orion", root / "vehicles/wp3d", [("ao/wp3d.ao", ao_dir / "wp3d.ao"), ("ao/wp3d.light", ao_dir / "wp3d.light")]),
        ("x500", "x500", "Holybro X500 V2", root / "vehicles/x500", [("ao/x500.ao", ao_dir / "x500.ao")]),
        ("longitude", "citation", "Cessna Citation", root / "vehicles/longitude", []),
        ("raketa", "raketa", "Raketa", root / "vehicles/raketa", []),
        ("hst", "hst", "Hubble Space Telescope", root / "vehicles/hst", []),
    ]


def resolve_output_dir(args: argparse.Namespace) -> Path:
    if args.out:
        return Path(args.out)
    if args.web:
        staging = os.environ.get("TRUNK_STAGING_DIR")
        if staging:
            return Path(staging) / "hangar"
        return repo_root() / "apps/simulate-app/dist/hangar"
    return repo_root() / "apps/simulate-app/dist/hangar"


def main() -> int:
    parser = argparse.ArgumentParser(description="Stage SMPK1 .simpack archives for lazy hangar loading.")
    parser.add_argument("--web", action="store_true", help="Write to $TRUNK_STAGING_DIR/hangar.")
    parser.add_argument("--out", help="Explicit output directory.")
    args = parser.parse_args()
    # The output path may hold characters that the console's encoding lacks, as on Windows.
    sys.stdout.reconfigure(errors="backslashreplace")

    root = repo_root()
    out_dir = resolve_output_dir(args)
    out_dir.mkdir(parents=True, exist_ok=True)

    index_packs: list[dict] = []
    total_bytes = 0
    for pack_id, family, family_name, pkg_dir, extras in default_specs(root):
        manifest, entries = syspack_entries(pkg_dir, extras)
        name = manifest.get("name", pack_id)
        blob, _header = build_simpack(pack_id, name, family, family_name, entries)
        filename = f"{pack_id}.simpack"
        target = out_dir / filename
        target.write_bytes(blob)
        total_bytes += len(blob)
        index_packs.append(
            {
                "id": pack_id,
                "name": name,
                "family": family,
                "family_name": family_name,
                "file": filename,
                "bytes": len(blob),
                "sha256": sha256_hex(blob),
            }
        )
        print(f"stage-hangar: {filename} ({len(blob):,} bytes)")

    index = {"version": 1, "packs": index_packs}
    (out_dir / "index.json").write_text(json.dumps(index, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(f"stage-hangar: staged {len(index_packs)} packs ({total_bytes:,} bytes total) into {out_dir}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
