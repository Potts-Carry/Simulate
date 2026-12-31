#!/usr/bin/env bash
# Exercise the real release check against a small, isolated source tree.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
gate="$root/flightdeck/scripts/check-release-env-gate.sh"
mkdir -p "$root/target"
scratch="$(mktemp -d "$root/target/release-gate.XXXXXX")"
trap 'rm -rf "$scratch"' EXIT
app=flightdeck/App
mkdir -p "$scratch/flightdeck/swift/FlightDeckKit/Sources"
for file in "$app"/Config/{Production,Staging,Base}.xcconfig "$app"/SourcesPad/{Info.plist,*.entitlements,PadTransmissionPreviewSource.swift,PadSimulatedClearanceProvider.swift} "$app"/Sources/FlightDeckXR.Staging.entitlements flightdeck/crates/*/Cargo.toml flightdeck/crates/icao-fpl/src/protocol.rs; do
    mkdir -p "$scratch/$(dirname "$file")"
    cp "$file" "$scratch/$file"
done
cp -R flightdeck/crates/flightdeck-ffi/src "$scratch/flightdeck/crates/flightdeck-ffi/"
"$gate" "$scratch"
failed=0
check() {
    local file="$scratch/$app/SourcesPad/$1" body="$2"
    printf '#if FLIGHTDECK_STAGING\n%s\n#endif\n' "$body" > "$file"
    "$gate" "$scratch" >/dev/null
    printf '%s\n' "$body" > "$file"
    if "$gate" "$scratch" >"$scratch/log" 2>&1 || ! grep -qF "$1" "$scratch/log"; then
        echo "missed ungated $1 $body" >&2
        failed=1
    else
        echo "rejected ungated $1 $body"
    fi
    rm "$file"
}
check PadConnextExample.swift 'struct Example {}'
check Example.m 'let example = ConnextDevGroundProbeRunner'
check Example.h 'let example = flightdeck_flight_report_json'
for name in PadConnextDevLogSection FlightRecordingShare ConnextDevProbeWire sendDevProbePackets runAutoCapsSweep flightdeck_flight_report_begin flightdeck_flight_report_cancel flightdeck_flight_report_json refreshReport ConnextDevGroundProbeRunner connextGroundProbe PadConnextGroundProbePage PadConnextDevLogPage ConnextDevWireLogger connextDevLogger PadFlightReportPage ConnextFlightReport flightReport flightdeck_flight_reports_json; do
    check Example.swift "let example = $name"
done
test "$failed" -eq 0
