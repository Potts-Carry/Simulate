#!/usr/bin/env bash
# Exercise the cockpit render graph with fixed camera poses and sunlight.
# Usage: scripts/verify-flight-weather.sh [run-name] [comma-separated-scenes] [frame-limit] [terrain]
# Set SIMULATE_VERIFY_SEQUENCE to 1–600 to capture that many frames per scene at 30 Hz.
# Scripted tracks include cloud-pass, sunset-pass, metar-climb, rain-descent,
# fog-breakout, tower-profile, eye-tour, eye-rim and twilight-bank. With frozen weather,
# cloud-hold stays still and cloud-turn pans 30 degrees. Tracks default to 180 frames.
# SIMULATE_VERIFY_HOLD_AT=235 freezes a scripted track at frame 235 (zero based)
# and writes 64 samples plus luma RMS. Keep the original SIMULATE_VERIFY_SEQUENCE
# so the camera reaches the same point. Offline views use the corridor epoch.
# flank-high,flank-compact look up 10 degrees from 680 m MSL. They default
# to a still. A sequence holds for the first quarter, then pitches and banks.
# The two names force their respective tiers, including during profiling.
# Only live and live-climb request current AWC weather. Each saves its report.
# metar-climb follows the same heading and sun with a fixed observation.
# SIMULATE_VERIFY_COMPACT=1 repeats a scene with the compact atmosphere.
# With 2+ frames cloud-hold records adjacent-frame luma RMS in cloud-hold-rms.txt.
# SIMULATE_VERIFY_PAN_DEG=55 sweeps the camera once during a regular flight sequence.
# SIMULATE_VERIFY_COCKPIT=1 includes instruments. Use cloud-entry for an in-flight pass.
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
