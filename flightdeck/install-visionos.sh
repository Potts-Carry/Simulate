#!/usr/bin/env bash
# Build FlightDeckXR and install it on connected physical Apple Vision Pro devices.
#
#   flightdeck/install-visionos.sh                  # staging (default), every connected Vision Pro
#   flightdeck/install-visionos.sh <udid> [...]     # these devices only
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ENVIRONMENT="${ENVIRONMENT:-staging}"
CONFIGURATION="${CONFIGURATION:-Staging}"
SCHEME="FlightDeckXR-Staging"
BUNDLE_ID="${BUNDLE_ID:-systems.sokoly.efb.staging}"
DERIVED="${REPO_ROOT}/target/xr-derived"
APP_BUNDLE="${DERIVED}/Build/Products/${CONFIGURATION}-xros/FlightDeckXR.app"
LAUNCH_DELAY_SECS="${LAUNCH_DELAY_SECS:-3}"

if [[ $# -gt 0 ]]; then
  DEVICE_UDIDS=("$@")
else
  DEVICE_UDIDS=()
  while IFS= read -r udid; do
    DEVICE_UDIDS+=("${udid}")
  done < <(xcrun devicectl list devices 2>/dev/null \
    | awk '/connected/ && /Vision Pro/ { for (i = 1; i <= NF; i++) if ($i ~ /^[0-9A-Fa-f-]{24,}$/) print $i }')
  if [[ ${#DEVICE_UDIDS[@]} -eq 0 ]]; then
    echo "No connected Apple Vision Pro found; connect one or pass UDIDs as arguments." >&2
    exit 2
  fi
fi

echo "==> Building FlightDeckFFI.xcframework (${ENVIRONMENT}, incremental)..."
FLIGHTDECK_ENV="${ENVIRONMENT}" "${REPO_ROOT}/flightdeck/build-xcframework.sh"

if [[ "${SKIP_MAPLIBRE_VISIONOS:-0}" != "1" ]]; then
  echo "==> Building visionOS MapLibre renderer (incremental)..."
  "${REPO_ROOT}/flightdeck/scripts/build-visionos-renderer.sh"
fi

echo "==> Generating Xcode project & building signed ${SCHEME} (${CONFIGURATION})..."
cd "${REPO_ROOT}/flightdeck/App"
xcodegen generate

FIRST_UDID="${DEVICE_UDIDS[0]}"
xcodebuild \
  -project FlightDeck.xcodeproj \
  -scheme "${SCHEME}" \
  -configuration "${CONFIGURATION}" \
  -destination "platform=visionOS,id=${FIRST_UDID}" \
  -derivedDataPath "${DERIVED}" \
  -allowProvisioningUpdates \
  build

for udid in "${DEVICE_UDIDS[@]}"; do
  echo "==> Installing FlightDeckXR.app (${BUNDLE_ID}) onto Vision Pro ${udid}..."
  xcrun devicectl device install app --device "${udid}" "${APP_BUNDLE}"
  if [[ "${LAUNCH_DELAY_SECS}" -gt 0 ]]; then
    sleep "${LAUNCH_DELAY_SECS}"
  fi
  echo "==> Launching ${BUNDLE_ID} on ${udid}..."
  xcrun devicectl device process launch --device "${udid}" --terminate-existing "${BUNDLE_ID}"
done
