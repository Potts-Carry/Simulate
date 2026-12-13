#!/usr/bin/env bash
# Exercise the cockpit render graph with fixed camera poses and sunlight.
# Usage: scripts/verify-flight-weather.sh [run-name] [comma-separated-scenes] [frame-limit] [terrain]
# Set SIMULATE_VERIFY_SEQUENCE to 1–600 to capture that many frames per scene at 30 Hz.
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
cargo test --locked -p simulate-app render_flight_weather_scenes -- --ignored --nocapture
echo "Frames written to $SIMULATE_VERIFY_OUT"
