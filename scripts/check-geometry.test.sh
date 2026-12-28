#!/usr/bin/env bash
# Plants one copy of the geometry per rule in a scratch tree and requires
# check-geometry.sh to reject each one, and to accept the clean tree.
set -euo pipefail

script="$(cd "$(dirname "$0")" && pwd)/check-geometry.sh"
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT
rust="$scratch/tree/crates/a/src/model.rs"
swift="$scratch/tree/flightdeck/App/View.swift"

clean_tree() {
    rm -rf "$scratch/tree"
    mkdir -p "$scratch/tree/crates/a/src/model" "$scratch/tree/crates/great-circle/src" \
        "$scratch/tree/crates/geodesy/src" "$scratch/tree/flightdeck/App"
    printf 'fn length(a: LatLon, b: LatLon) -> f64 {\n    Sphere::EARTH.distance_m(a, b)\n}\n' > "$rust"
    printf 'let range = 111_120.0\nlet ceiling = 110_000.0\n' > "$swift"
    echo 'const EARTH_MEAN_RADIUS_M: f64 = 6_371_008.8;' > "$scratch/tree/crates/great-circle/src/sphere.rs"
    echo 'const F: f64 = 1.0 / 298.257_223_563;' > "$scratch/tree/crates/geodesy/src/ellipsoid.rs"
}

expect_pass() {
    "$script" "$scratch/tree" > /dev/null 2>&1 || { echo "FAIL: $1 rejected"; exit 1; }
}

expect_reject() {
    local name="$1" file="$2" line="$3"
    clean_tree
    printf '%s\n' "$line" >> "$file"
    if "$script" "$scratch/tree" > /dev/null 2>&1; then
        echo "FAIL: $name was not rejected"
        exit 1
    fi
}

clean_tree
expect_pass "clean tree"
expect_reject "radius in metres" "$rust" 'const R: f64 = 6_371_000.0;'
expect_reject "radius without separators" "$swift" 'return 2 * 6371000 * asin(h)'
expect_reject "equatorial radius" "$rust" 'let north_m = d_lat_rad * 6_378_137.0;'
expect_reject "radius in nautical miles" "$rust" 'const R: f64 = 3_440.065;'
expect_reject "metres in a degree" "$rust" 'let north_m = d_lat * 111_320.0;'
expect_reject "metres in a degree of Swift" "$swift" 'let d = hypot(dLat * 110_540, 0)'
expect_reject "haversine" "$rust" 'let h = s * s + lat1.cos() * lat2.cos() * t * t;'
expect_reject "course" "$rust" 'let x = lat1.cos() * lat2.sin() - lat1.sin() * lat2.cos() * dlon.cos();'
expect_reject "course from radians" "$rust" 'let y = lat1.to_radians().sin() * lat2.to_radians().cos();'
expect_reject "flat offset" "$rust" 'let d_lon = east_m / (radius_m * lat.to_radians().cos().max(0.01));'
expect_reject "flat offset of Swift" "$swift" 'let dLon = reachM / (bodyRadiusM * cosLat)'
expect_reject "haversine of Swift" "$swift" 'let h = s * s + cos(lat1) * cos(lat2) * t * t'
expect_reject "flattening" "$swift" 'static let flattening = 1.0 / 298.257_223_563'
expect_reject "radius of curvature" "$rust" 'let w2 = 1.0 - WGS84_E2 * lat_rad.sin().powi(2);'
expect_reject "radius of curvature of Swift" "$swift" 'let n = a / sqrt(1.0 - e2 * sinLat * sinLat)'

# Tests may state the number that they expect.
clean_tree
echo 'const R: f64 = 6_371_000.0;' > "$scratch/tree/crates/a/src/model/tests.rs"
printf '\n#[cfg(test)]\nmod tests {\n    const R: f64 = 6_371_000.0;\n}\n' >> "$rust"
expect_pass "test code"
