#!/usr/bin/env bash
# Exercise the cockpit render graph with fixed camera poses and sunlight.
# Usage: scripts/verify-flight-weather.sh [run-name] [comma-separated-scenes] [frame-limit] [terrain]
# Set SIMULATE_VERIFY_SEQUENCE to 1–600 to capture that many frames per scene at 30 Hz.
# SIMULATE_VERIFY_PAN_DEG=55 sweeps the camera once during that sequence.
# SIMULATE_VERIFY_COCKPIT=1 includes the cockpit and instrument overlays.
# SIMULATE_VERIFY_SIZE=1920x1080 selects the target resolution (default 1280x720).
# SIMULATE_PROFILE_FRAMES=N measures N moving frames in release after warmup.
# Add SIMULATE_PROFILE_LATENCY=1 to wait for the GPU after every submission.
set -euo pipefail
cd "$(dirname "$0")/.."
run="${1:-flight}"
if [[ ! "$run" =~ ^[a-zA-Z0-9_-]+$ ]]; then
    echo "Use letters, digits, _ or - in the run name." >&2
    exit 2
fi
export SIMULATE_VERIFY_OUT="$PWD/target/visual-audit/$run"
export SIMULATE_VERIFY_SCENES="${2:-}"
export SIMULATE_VERIFY_FRAMES="${3:-${SIMULATE_VERIFY_FRAMES:-240}}"
if [[ "${4:-}" == "terrain" ]]; then
    export SIMULATE_VERIFY_NO_WATER=1
fi
export CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
set -- cargo test --locked -p simulate-app
if [[ -n "${SIMULATE_PROFILE_FRAMES:-}" ]]; then
    if ! [[ "$SIMULATE_PROFILE_FRAMES" =~ ^[1-9][0-9]{0,3}$ ]] || (( SIMULATE_PROFILE_FRAMES > 3600 )); then
        echo "SIMULATE_PROFILE_FRAMES must be 1 to 3600." >&2
        exit 2
    fi
    # A previous invocation may have measured more scenes under this run name.
    start_file=$(mktemp)
    trap 'rm -f "$start_file"' EXIT
    set -- "$@" --release
fi
"$@" render_flight_weather_scenes -- --ignored --nocapture
if [[ -n "${SIMULATE_PROFILE_FRAMES:-}" ]]; then
    for result in "$SIMULATE_VERIFY_OUT"/*-profile.txt; do
        if [[ -f "$result" && "$result" -nt "$start_file" ]]; then cat "$result"; fi
    done
fi
echo "Frames written to $SIMULATE_VERIFY_OUT"
