#!/usr/bin/env bash
# One clock per run: every tick-to-time conversion goes through
# `sim_spacetime::SimEpoch`, and scenario start times live in one table
# (`ScenarioProfile::start_utc_unix_s`). This gate rejects, in non-test code:
#   1. a hand-rolled `fn utc_at(` outside sim-spacetime;
#   2. an epoch constant (`const *EPOCH*: f64` / `const *UTC*: f64`) outside
#      sim-spacetime and the scenario profile table;
#   3. the clock of the standard library in a crate of the EFB (`flightdeck/crates`).
# Copies of a start time drift apart: the sky, the dynamics and the displays
# then disagree about when the flight is. The web page is built from the EFB
# crates, too, and there the clock of the standard library stops the program.
set -euo pipefail

root="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$root"

# Each allowed exception, with the reason it is not a second clock.
# sim-core rigid body: advances the start UTC its caller took from SimEpoch, and only
# the atmosphere reads it, so a leap second inside one flight cannot matter.
allow_utc_at='^crates/sim-core/src/rigid_body\.rs:'

failures=0
fail() {
    echo "check-clock: $*" >&2
    failures=$((failures + 1))
}

production_sources() {
    find crates adapters apps vehicles -type f -name '*.rs' \
        -not -path '*/target/*' -not -path '*/tests/*' -not -name 'tests.rs' \
        -not -path 'crates/sim-spacetime/*' 2>/dev/null | sort
}
efb_sources() {
    find flightdeck/crates -type f -path '*/src/*' -name '*.rs' \
        -not -path '*/tests/*' -not -name 'tests.rs' 2>/dev/null | sort
}
# The loops below would not notice if xargs did not start.
xargs true </dev/null || fail "xargs does not start; on Windows, a very long PATH can cause that"

while IFS= read -r hit; do
    [ -n "$hit" ] || continue
    if [[ "$hit" =~ $allow_utc_at ]]; then
        continue
    fi
    fail "hand-rolled clock (use SimEpoch::utc_at): $hit"
done < <(production_sources | xargs grep -nE '\bfn utc_at\(' 2>/dev/null || true)

while IFS= read -r hit; do
    [ -n "$hit" ] || continue
    case "$hit" in
        crates/sim-scenario/src/profile.rs:*) continue ;;
        # CelesTrak GP orbital element reference epoch for NORAD 20580, not a simulation start clock.
        vehicles/hst/src/orbit.rs:*) continue ;;
        # Reference time of the GPS slot table in the performance standard. No flight starts by it.
        crates/sim-gnss/src/constellation.rs:*:"const EPOCH_UNIX_S: f64"*) continue ;;
    esac
    fail "epoch constant outside the scenario profile table: $hit"
done < <(production_sources | xargs grep -nE 'const [A-Z0-9_]*(EPOCH|UTC)[A-Z0-9_]*: f64' 2>/dev/null || true)

# `web_time` has the same names, and the character before `time` tells them apart.
std_clock='(^|[^_[:alnum:]])time::(\{[^}]*)?(SystemTime|Instant|UNIX_EPOCH)'
while IFS= read -r hit; do
    [ -n "$hit" ] || continue
    fail "clock of the standard library in an EFB crate (use web_time): $hit"
done < <(efb_sources | xargs grep -nE "$std_clock" 2>/dev/null || true)

if [ "$failures" -ne 0 ]; then
    exit 1
fi
