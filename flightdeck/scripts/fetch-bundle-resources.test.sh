#!/usr/bin/env bash
# Publishes small releases through a stand-in for `gh` and requires fetch-bundle-resources.sh to
# replace what was published again, to keep the rest, and to work without a connection.
set -euo pipefail

script="$(cd "$(dirname "$0")" && pwd)/fetch-bundle-resources.sh"
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
export RELEASES="$scratch/releases" DOWNLOADS="$scratch/downloads" RES_DIR="$scratch/resources"
export FLIGHTBAG_TAG=airac-2026-12-24 FLIGHTBAG_CHART_TAG=airac-charts
unset FLIGHTBAG_DIST FLIGHTBAG_NASR_ZIP
export PATH="$scratch/bin:$PATH"

mkdir -p "$scratch/bin" "$RELEASES/airac-2026-12-24" "$RELEASES/airac-charts" "$RES_DIR/fonts"
touch "$DOWNLOADS" "$RES_DIR/world_basemap.pmtiles" "$RES_DIR/airport_beacons.json"
cat > "$scratch/bin/gh" <<'GH'
#!/usr/bin/env bash
set -euo pipefail
[[ -z "${OFFLINE:-}" ]] || exit 1
case "$1 $2" in
    "release view")
        cd "$RELEASES/$3"
        for asset in *; do echo "$asset sha256:$(shasum -a 256 "$asset" | cut -d' ' -f1)"; done ;;
    "release download")
        [[ -f "$RELEASES/$3/$9" ]] || exit 1
        cp "$RELEASES/$3/$9" "$7/"
        [[ "$9" == *.sha256 ]] || echo "$9" >> "$DOWNLOADS" ;;
    "api "*) echo '{}' ;;
    *) exit 2 ;;
esac
GH
chmod +x "$scratch/bin/gh"

# publish <tag> <asset> <content>
publish() {
    printf '%s' "$3" > "$RELEASES/$1/$2"
    (cd "$RELEASES/$1" && shasum -a 256 "$2" > "$2.sha256")
}

publish_airspace() {
    python3 - "$RELEASES/airac-2026-12-24" "$1" "$(dirname "$script")/stage-airspace.py" <<'PY'
import hashlib, json, pathlib, runpy, struct, sys
folder, name = pathlib.Path(sys.argv[1]), sys.argv[2]
fields = dict.fromkeys(runpy.run_path(sys.argv[3])["FIELDS"], "String")
metadata = json.dumps({"name": name, "vector_layers": [{"id": "airspace", "fields": fields}]}).encode()
header = bytearray(127)
header[:8] = b"PMTiles\x03"
struct.pack_into("<QQ", header, 24, 127, len(metadata))
header[97] = 1
archive = bytes(header) + metadata
(folder / "airspace.pmtiles").write_bytes(archive)
digest = hashlib.sha256(archive).hexdigest()
(folder / "manifest.json").write_text(json.dumps(
    {"airspace_pmtiles": {"sha256_hex": digest, "size_bytes": len(archive)}}))
PY
}

run() { : > "$DOWNLOADS"; "$script" > "$scratch/out" 2>&1 || { cat "$scratch/out" >&2; exit 1; }; }

# expect <case> [asset..]: the last run downloaded these assets and no others.
expect() {
    local case="$1"
    shift
    if ! diff <(printf '%s\n' "$@" | sed '/^$/d' | sort) <(sort "$DOWNLOADS"); then
        echo "fetch-bundle-resources: $case: wrong downloads" >&2
        exit 1
    fi
}

for asset in nasr_waypoints.bin airport_surface.pmtiles cifp_procedures.bin dtpp_plates.bin \
    airport_surface_faa_airport_surface.json cifp_faa_cifp.json dtpp_faa_dtpp.json; do
    publish airac-2026-12-24 "$asset" "first $asset"
done
publish airac-charts chart_faa_ifr_low.json '{"expires_date": "2027-02-18"}'
publish airac-charts chart_faa_ifr_high.json '{"expires_date": "2027-02-18"}'
publish_airspace first

run
[[ "$(wc -l < "$DOWNLOADS")" -eq 11 ]] || { echo "an empty folder must be filled" >&2; exit 1; }
run
expect "nothing was published again" ""

publish airac-2026-12-24 cifp_procedures.bin corrected
publish airac-2026-12-24 cifp_faa_cifp.json '{"correction": {"number": 1}}'
OFFLINE=1 run
expect "without a connection" ""
grep -q "note   cifp_procedures.bin is not checked" "$scratch/out" ||
    { echo "fetch-bundle-resources: a file that was not checked is not reported" >&2; exit 1; }
run
expect "a corrected pack" cifp_procedures.bin cifp_faa_cifp.json
cmp "$RELEASES/airac-2026-12-24/cifp_procedures.bin" "$RES_DIR/cifp_procedures.bin"

publish_airspace corrected
run
expect "a corrected airspace archive" airspace.pmtiles manifest.json
cmp "$RELEASES/airac-2026-12-24/airspace.pmtiles" "$RES_DIR/airspace.pmtiles"

# An archive that was rebuilt on this machine stands for the release it was rebuilt from.
python3 - "$RES_DIR" <<'PY'
import hashlib, json, pathlib, sys
folder = pathlib.Path(sys.argv[1])
manifest = json.loads((folder / "flightbag_nasr_manifest.json").read_text())
record = manifest["airspace_pmtiles"]
archive = (folder / "airspace.pmtiles").read_bytes() + b" "
record.update(rebuilt_from_sha256_hex=record["sha256_hex"], size_bytes=len(archive),
              sha256_hex=hashlib.sha256(archive).hexdigest())
(folder / "airspace.pmtiles").write_bytes(archive)
(folder / "flightbag_nasr_manifest.json").write_text(json.dumps(manifest))
PY
run
expect "an archive that was rebuilt here" ""

# stage_next <edition>: an archive of the release, rebuilt on this machine ahead of its date.
stage_next() {
    mkdir -p "$RES_DIR/nasr-next"
    python3 - "$RELEASES/airac-2026-12-24" "$RES_DIR/nasr-next" "$1" <<'PY'
import hashlib, json, pathlib, sys
release, folder = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
published = (release / "airspace.pmtiles").read_bytes()
archive = published + b" "
(folder / "airspace.pmtiles").write_bytes(archive)
(folder / "flightbag_nasr_manifest.json").write_text(json.dumps({
    "effective_date": sys.argv[3],
    "airspace_pmtiles": {"sha256_hex": hashlib.sha256(archive).hexdigest(), "size_bytes": len(archive),
                         "rebuilt_from_sha256_hex": hashlib.sha256(published).hexdigest()}}))
PY
}

publish_airspace "the next edition"
stage_next 2026-12-24
cp "$RES_DIR/nasr-next/airspace.pmtiles" "$scratch/staged"
run
expect "the upcoming edition became the current one" ""
cmp "$scratch/staged" "$RES_DIR/airspace.pmtiles"
[[ ! -e "$RES_DIR/nasr-next/airspace.pmtiles" ]] ||
    { echo "fetch-bundle-resources: the current edition is still staged as the next one" >&2; exit 1; }

publish_airspace "one more edition"
stage_next 2027-01-21
run
expect "another edition is staged" airspace.pmtiles manifest.json
cmp "$RELEASES/airac-2026-12-24/airspace.pmtiles" "$RES_DIR/airspace.pmtiles"

publish airac-charts chart_faa_ifr_high.json '{"expires_date": "2026-12-24"}'
if "$script" > "$scratch/out" 2>&1 || ! grep -q "chart_faa_ifr_high.json of airac-charts expired" "$scratch/out"; then
    echo "fetch-bundle-resources: an expired chart must stop the build" >&2
    exit 1
fi

echo "fetch-bundle-resources: test ok"
