#!/usr/bin/env bash
# Render the fixed KDOV C172 approaches with the native adapter.
# Usage: scripts/verify-runway-lights.sh [run-name] [comma-separated-scenes]
# The default runs every scene at 1920x1080. SIMULATE_VERIFY_SIZE=1280x720
# exercises the lower-resolution view. The scene list lives in runway_lighting.rs.
set -euo pipefail
cd "$(dirname "$0")/.."
run="${1:-runway-lights}"
if [[ ! "$run" =~ ^[a-zA-Z0-9_-]+$ ]]; then
    echo "Use letters, digits, _ or - in the run name." >&2
    false
fi
export SIMULATE_VERIFY_OUT="$PWD/target/visual-audit/$run"
export SIMULATE_VERIFY_SIZE="${SIMULATE_VERIFY_SIZE:-1920x1080}"
export SIMULATE_VERIFY_SCENES="${2:-}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/tmp/simulate-papi-target}"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
if [[ "$(uname -s)" == Darwin ]]; then
    export WGPU_BACKEND=metal
fi
cargo test --locked -p sim-maplibre -p simulate-app render_runway_lighting_approaches -- --ignored --nocapture
cat "$SIMULATE_VERIFY_OUT/adapter.txt"
if [[ "$(uname -s)" == Darwin ]]; then
    grep -q ' Metal ' "$SIMULATE_VERIFY_OUT/adapter.txt"
fi
printf 'Frames written to %s\n' "$SIMULATE_VERIFY_OUT"
