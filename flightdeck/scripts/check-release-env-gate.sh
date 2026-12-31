#!/usr/bin/env bash
# Static CI gate ensuring Production configs, entitlements, Base.xcconfig, and Swift sources
# cannot leak staging/test hosts, RP IDs, or credentials, and that staging-only code (the filing
# transmission preview, the simulated clearance provider) cannot reach a production build.
set -euo pipefail

repo_root="${1:-$(cd "$(dirname "$0")/../.." && pwd)}"
prod_xcconfig="${repo_root}/flightdeck/App/Config/Production.xcconfig"
base_xcconfig="${repo_root}/flightdeck/App/Config/Base.xcconfig"
prod_entitlements="${repo_root}/flightdeck/App/SourcesPad/FlightDeckPad.Production.entitlements"
kit_sources="${repo_root}/flightdeck/swift/FlightDeckKit/Sources"

fail() {
    echo "check-release-env-gate: FAIL: $*" >&2
    exit 1
}

[[ -f "${prod_xcconfig}" ]] || fail "missing ${prod_xcconfig}"
[[ -f "${base_xcconfig}" ]] || fail "missing ${base_xcconfig}"
[[ -f "${prod_entitlements}" ]] || fail "missing ${prod_entitlements}"

grep -q '^FLIGHTDECK_ENV = production$' "${prod_xcconfig}" || fail "Production.xcconfig missing FLIGHTDECK_ENV = production"
grep -q '^FLIGHTDECK_BUNDLE_ID = systems\.sokoly\.efb$' "${prod_xcconfig}" || fail "Production.xcconfig missing FLIGHTDECK_BUNDLE_ID = systems.sokoly.efb"
grep -q '^CODE_SIGN_ENTITLEMENTS = SourcesPad/FlightDeckPad\.Production\.entitlements$' "${prod_xcconfig}" || fail "Production.xcconfig missing production entitlements"

for cfg_file in "${prod_xcconfig}" "${repo_root}/flightdeck/App/Config/Staging.xcconfig" "${repo_root}/flightdeck/App/SourcesPad/Info.plist"; do
    if grep -iE 'FLIGHTDECK_DEVICE_CREDENTIALS|FlightDeckDeviceCredentials|aerocred' "${cfg_file}"; then
        fail "${cfg_file} contains removed device credential / aerocred reference"
    fi
done

if grep -iE 'api-test|auth-staging|ffspelabs|FLIGHTDECK_STAGING|staging' "${prod_xcconfig}"; then
    fail "Production.xcconfig contains forbidden staging/test token"
fi
if grep -iE 'Local\.xcconfig|Local\.Staging\.xcconfig' "${prod_xcconfig}"; then
    fail "Production.xcconfig must not include local override xcconfig after production settings"
fi

grep -q 'webcredentials:sokoly\.systems' "${prod_entitlements}" || fail "FlightDeckPad.Production.entitlements missing webcredentials:sokoly.systems"
if grep -iE 'staging|test|mode=developer' "${prod_entitlements}"; then
    fail "FlightDeckPad.Production.entitlements contains forbidden staging/test domain or developer mode"
fi

# iOS skips the developer entry unless "Associated Domains Development" is on in the settings of that
# device, and the passkey sign-in then says that the app is not associated with the domain. The plain
# entry works everywhere; the developer entry reads the server itself, before the copy at Apple follows.
for staging_entitlements in SourcesPad/FlightDeckPad.Staging.entitlements Sources/FlightDeckXR.Staging.entitlements; do
    for entry in 'webcredentials:auth-staging.sokoly.systems' 'webcredentials:auth-staging.sokoly.systems?mode=developer'; do
        grep -qF "<string>${entry}</string>" "${repo_root}/flightdeck/App/${staging_entitlements}" \
            || fail "${staging_entitlements} missing ${entry}"
    done
done

if grep -iE 'api-test\.sokoly\.systems|auth-staging\.sokoly\.systems' "${base_xcconfig}"; then
    fail "Base.xcconfig must not hardcode staging hosts"
fi

if grep -rnE --exclude='BuildEnvironment.swift' 'api-test\.sokoly\.systems|auth-staging\.sokoly\.systems' "${kit_sources}"; then
    fail "FlightDeckKit/Sources must not hardcode staging hosts (only BuildEnvironment.swift may list them for rejection)"
fi

crates="${repo_root}/flightdeck/crates"
ffi_src="${crates}/flightdeck-ffi/src"
app_dir="${repo_root}/flightdeck/App"
kit_dir="${repo_root}/flightdeck/swift/FlightDeckKit"

# Cargo unifies features, so one dependency line naming staging-env would turn it on for
# production. Only the declaration that forwards it may mention it.
if grep -nE 'staging-env' "${crates}"/*/Cargo.toml | grep -vE ':[0-9]+:(staging-env = \[|[[:space:]]*#)'; then
    fail "a Cargo.toml enables staging-env outside its own feature declaration"
fi

# Prints the module name of every `mod x;` line in $1 whose preceding line gates it.
staging_modules() {
    awk '
        gated && match($0, /mod [a-z0-9_]+;/) { print substr($0, RSTART + 4, RLENGTH - 5) }
        { gated = ($0 ~ /^[[:space:]]*#\[cfg\(feature = "staging-env"\)\][[:space:]]*$/) }
    ' "$1"
}

staging_modules "${crates}/icao-fpl/src/protocol.rs" | grep -qx 'preview' \
    || fail "icao-fpl protocol::preview is not behind the staging-env feature"

staging_symbols=()
while IFS= read -r parent; do
    while IFS= read -r module; do
        while IFS= read -r symbol; do
            staging_symbols+=("${symbol}")
        done < <(sed -nE 's/.*extern "C" fn (flightdeck_[a-z0-9_]+).*/\1/p' "${parent%.rs}/${module}.rs")
    done < <(staging_modules "${parent}")
done < <(grep -rlF '#[cfg(feature = "staging-env")]' --include='*.rs' "${ffi_src}")
[[ " ${staging_symbols[*]-} " == *" flightdeck_fpl_transmission_preview_json "* ]] \
    || fail "flightdeck_fpl_transmission_preview_json is not behind the staging-env feature"

# Succeeds when one `#if FLIGHTDECK_STAGING` without alternatives encloses all code in $1.
is_staging_only_file() {
    awk '
        /^[[:space:]]*($|\/\/)/ { next }
        closed { bad = 1 }
        /^[[:space:]]*#if/ {
            if (depth == 0 && $0 !~ /^#if FLIGHTDECK_STAGING[[:space:]]*$/) bad = 1
            depth++
            next
        }
        /^[[:space:]]*#else/ { if (depth == 1) bad = 1 }
        /^[[:space:]]*#endif/ { depth--; if (depth == 0) closed = 1; next }
        depth == 0 { bad = 1 }
        END { exit (bad || !closed || depth != 0) }
    ' "$1"
}

for symbol in "${staging_symbols[@]}"; do
    while IFS= read -r source_file; do
        case "${source_file}" in
            "${app_dir}"/*.swift) ;;
            *) fail "${source_file} names staging-only ${symbol}; only gated App sources may" ;;
        esac
        is_staging_only_file "${source_file}" \
            || fail "${source_file} names staging-only ${symbol} but is not wrapped whole in #if FLIGHTDECK_STAGING"
    done < <(grep -rlwF --include='*.swift' --include='*.m' --include='*-Bridging-Header.h' \
        --exclude-dir='.build' "${symbol}" "${app_dir}" "${kit_dir}" || true)
done

# Everything that shows a transmission preview or invents a clearance goes through one of these two
# types, so whatever names them is staging-only as well.
for type in PadTransmissionPreviewSource PadSimulatedClearanceProvider; do
    source_file="${app_dir}/SourcesPad/${type}.swift"
    grep -qE "(struct|class|actor|enum) ${type}\\b" "${source_file}" || fail "${source_file} does not define ${type}"
    while IFS= read -r source_file; do
        is_staging_only_file "${source_file}" \
            || fail "${source_file} names ${type} but is not wrapped whole in #if FLIGHTDECK_STAGING"
    done < <(grep -rlwF --include='*.swift' "${type}" "${app_dir}")
done
# Views that only draw a preview or a simulation do not name those types.
while IFS= read -r source_file; do
    is_staging_only_file "${source_file}" \
        || fail "${source_file} is not wrapped whole in #if FLIGHTDECK_STAGING"
done < <(find "${app_dir}" -name 'PadTransmission*.swift' -o -name 'PadClearanceSimulation*.swift')
if grep -rnE --include='*.swift' '(struct|class|actor|enum) Simulated[A-Za-z]*Clearance' "${kit_sources}"; then
    fail "FlightDeckKit/Sources must not define a simulated clearance provider"
fi

# Staging views can be renamed. Check both the filename and use sites.
session_symbols='ConnextDevGroundProbeRunner|connextGroundProbe|ConnextDevProbeWire|PadConnextGroundProbePage|PadConnextDevLogPage|ConnextDevWireLogger|connextDevLogger|PadFlightReportPage|ConnextFlightReport|flightReport|flightdeck_flight_reports?_json|flightdeck_flight_report_(begin|cancel)|sendDevProbePackets|runAutoCapsSweep|PadConnextDevLogSection|FlightRecordingShare|refreshReport'
while IFS= read -r source_file; do
    is_staging_only_file "$source_file" \
        || fail "$source_file exposes panel diagnostics outside a whole-file #if FLIGHTDECK_STAGING"
done < <(find "$app_dir" -name 'PadConnext*.swift'
         grep -rlwE --include='*.swift' --include='*.m' --include='*.mm' --include='*.h' \
             "$session_symbols" "$app_dir" || true)

echo "check-release-env-gate: ok"
