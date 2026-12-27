#!/usr/bin/env bash
# Deterministic unit tests for scripts/ci-scope.py covering docs, EFB, FFI,
# maplibre pin, icao-fpl reverse dependents, simulator packages, and scripts/.
set -euo pipefail

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$repo_root"

tmp_diff="$(mktemp)"
trap 'rm -f "$tmp_diff"' EXIT

assert_scope() {
    local label="$1"
    local expected_mode="$2"
    local expected_sub="$3"
    shift 3
    local out
    out="$(python3 scripts/ci-scope.py "$@")"
    python3 - "$label" "$expected_mode" "$expected_sub" "$out" <<'PY'
import json, sys
label, exp_mode, exp_sub, raw = sys.argv[1:]
data = json.loads(raw)
if data["mode"] != exp_mode:
    raise SystemExit(f"{label}: expected mode={exp_mode!r}, got {data!r}")
if exp_sub and exp_sub not in raw:
    raise SystemExit(f"{label}: expected {exp_sub!r} in {raw}")
PY
}

# 1. Docs-only
assert_scope "docs-only" "docs" "" --files book/src/SUMMARY.md README.md

# 2. Pure EFB crate + Swift
assert_scope "flightdeck-core+swift" "efb" '"efb_bridge": false' \
    --files flightdeck/crates/flightdeck-core/src/lib.rs flightdeck/App/SourcesPad/EarthStyleBuilder.swift

# 3. EFB maplibre bridge (`flightdeck-map` + `efb_map`)
assert_scope "efb-map-bridge" "efb" '"sim_maplibre_efb_only": true' \
    --files flightdeck/crates/flightdeck-map/src/airspace/style/overlay.rs adapters/sim-maplibre/src/efb_map/style.rs

# 4. `icao-fpl` carries reverse dependent `sim-pilotage` while keeping `mode: efb`
assert_scope "icao-fpl-reverse-dep" "efb" '"sim-pilotage"' \
    --files flightdeck/crates/icao-fpl/src/lib.rs

# 5. `maplibre` rev pin in Cargo.toml + Cargo.lock runs the EFB gates, and the simulator in full
cat >"$tmp_diff" <<'EOF'
@@ -172 +172 @@
-maplibre = { git = "https://github.com/luofang34/maplibre-rs-experimental", rev = "0000" }
+maplibre = { git = "https://github.com/luofang34/maplibre-rs-experimental", rev = "1111" }
EOF
for expected in '"sim-maplibre"' '"simulate-app"' '"sim_maplibre_efb_only": false'; do
    assert_scope "maplibre-pin" "efb" "$expected" \
        --toml-diff-file "$tmp_diff" --files Cargo.toml Cargo.lock
done

# 6. Non-EFB `Cargo.toml` edit escalates to `all`
cat >"$tmp_diff" <<'EOF'
@@ -68 +68 @@
-jsbsim = { git = "https://github.com/luofang34/jsbsim-rs", rev = "aaaa" }
+jsbsim = { git = "https://github.com/luofang34/jsbsim-rs", rev = "bbbb" }
EOF
assert_scope "jsbsim-pin" "all" "" \
    --toml-diff-file "$tmp_diff" --files Cargo.toml Cargo.lock

# 7. Simulator vehicle file stays in scoped `packages` and pulls `sim-maplibre`
assert_scope "vehicle-p38g" "packages" '"sim-p38g"' \
    --files vehicles/p38g/src/bays.rs

# 8. Scripts / workflow change escalates conservatively to `all`
assert_scope "scripts-all" "all" "" \
    --files scripts/check-architecture.sh

echo "ci-scope.test: ok (8 cases)"
