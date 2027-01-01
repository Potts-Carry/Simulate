#!/usr/bin/env bash
# One great circle and one ellipsoid: distance, course, destination and offset from a leg come
# from `crates/great-circle`; body-fixed coordinates, tangent frames, radii of curvature and rays
# that meet the ground from `crates/geodesy`. This gate rejects, in production Rust and Swift
# outside those crates:
#   1. a radius of the Earth, in metres or nautical miles;
#   2. a length of a degree, which is the same radius for a flat Earth;
#   3. sines and cosines of two latitudes multiplied, which is a haversine or a course written out;
#   4. a distance divided by a radius times the cosine of the latitude, which is a flat offset;
#   5. the flattening of the Earth, or a radius of curvature from the eccentricity.
# Copies disagree: the nav log, the map and the side view then give the same leg three lengths,
# and a flat copy is hundreds of kilometres wrong in the middle of a long leg.
set -euo pipefail

root="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$root"

radius='(6_?37[018]_?[0-9]{3}|3_?4(37|40)\.[0-9])'
degree='11(0_?[5-9][0-9]{2}|1_?(1[13-9]|[03][0-9])[0-9])(\.[0-9]|[^0-9_]|$)'
latitude='[a-z0-9_.]*(lat|phi)[a-z0-9_.()]*'
of_latitude="((sin|cos)\\($latitude\\)|$latitude\\.(sin|cos)\\(\\))"
offset="/ *\\(*[A-Za-z_.]*(adius|ADIUS|BodyR)[A-Za-z_]* *\\* *(cos_?[Ll]at|$of_latitude)"
ellipsoid='298[._]*257|1\.0 - [A-Za-z0-9_.:]*([eE]2|eccentricity_squared)(\(\))? \* '
pattern="(^|[^0-9A-Za-z_.])($radius|$degree)|$of_latitude *\\* *$of_latitude|$offset|$ellipsoid"

# Each allowed exception, with the reason it is not another great circle.
is_allowed() {
    case "$1" in
        # Curvature of the ray or of the grid is part of the model of these.
        crates/sim-radar/src/tail/wind.rs | crates/sim-transponder/src/radar.rs) ;;
        crates/sim-atmosphere/src/regional.rs | crates/sim-weather/src/thermals.rs) ;;
        # Constants of a body, and the radius that Swift gives to the functions in Rust.
        crates/sim-bodies/src/descriptor.rs) ;;
        # The orbit of a rendezvous scenario, which is a height above a radius.
        crates/sim-rpo/src/scenarios.rs) ;;
        flightdeck/swift/FlightDeckKit/Sources/FlightDeckKit/FlightPlanModels.swift) ;;
        # Tests that stand on the globe of the shaders.
        adapters/sim-maplibre/src/atmosphere/field/probe.rs) ;;
        adapters/sim-maplibre/src/atmosphere/field/probe/*) ;;
        # A tangent plane for polygon arithmetic or a fit to a drawing, a few miles wide.
        flightdeck/crates/flightdeck-map/src/georef/apd_graticule.rs) ;;
        flightdeck/crates/flightdeck-map/src/georef/apd_thresholds.rs) ;;
        flightdeck/crates/flightdeck-notam/src/textgeo/corridor.rs) ;;
        flightdeck/swift/FlightDeckKit/Sources/FlightDeckKit/FlightDeckController+ProceduresAndSummary.swift) ;;
        # The flat frame that a storm drifts in, evaluated for every cell of the air.
        crates/sim-weather/src/storms/eval.rs) ;;
        # The map grid of an invented ground, and its inverse.
        crates/sim-scenery/src/lunar.rs) ;;
        *) return 1 ;;
    esac
}

failures=0
fail() {
    echo "check-geometry: $*" >&2
    failures=$((failures + 1))
}

production_sources() {
    find adapters apps crates flightdeck vehicles -type f \( -name '*.rs' -o -name '*.swift' \) \
        -not -path '*/target/*' -not -path '*/.build/*' -not -path '*/tests/*' \
        -not -path '*/Tests/*' -not -name 'tests.rs' -not -name '*Tests.swift' \
        -not -path 'crates/great-circle/*' -not -path 'crates/geodesy/*' 2>/dev/null | sort
}
# The loop below would not notice if xargs did not start.
xargs true </dev/null || fail "xargs does not start; on Windows, a very long PATH can cause that"

# Tests are at the end of a file: a `#[cfg(test)]` module with a body, or a `#[test]` function.
matches='
    FNR == 1 { in_tests = 0; after_cfg = 0 }
    after_cfg && /^[ \t]*mod [a-z_]+ \{/ { in_tests = 1 }
    /^#\[test\]/ { in_tests = 1 }
    { after_cfg = /^[ \t]*#\[cfg\(test\)\]/ }
    !in_tests && !/^[ \t]*\/\// && $0 ~ pattern { print FILENAME ":" FNR ":" $0 }
'
while IFS= read -r hit; do
    [ -n "$hit" ] || continue
    is_allowed "${hit%%:*}" && continue
    fail "geometry outside crates/great-circle and crates/geodesy: $hit"
done < <(production_sources | tr '\n' '\0' | pattern="$pattern" xargs -0 awk '
    BEGIN { pattern = ENVIRON["pattern"] }'"$matches")

if [ "$failures" -ne 0 ]; then
    exit 1
fi
