#!/usr/bin/env bash
# Run the paced release cockpit on a local GPU.
# scripts/profile-cockpit.sh [run-name] [comma-separated-scenes] [split|coupled|both] [--strict]
set -euo pipefail
cd "$(dirname "$0")/.."
profile_usage_error() {
    printf '%s\n' "$1" >&2
    return 2
}
run="${1:-cockpit}"
export SIMULATE_PANEL_HZ="${SIMULATE_PANEL_HZ:-60}"
export SIMULATE_VERIFY_SCENES="${2:-swell,cumulus,eye}"
export SIMULATE_VERIFY_SIZE="${SIMULATE_VERIFY_SIZE:-1280x720}"
export SIMULATE_PANEL_FRAMES="${SIMULATE_PANEL_FRAMES:-300}"
if [[ ! $run =~ ^[a-zA-Z0-9_-]+$ || ! $SIMULATE_PANEL_FRAMES =~ ^[1-9][0-9]{1,3}$ ]] ||
    (( SIMULATE_PANEL_FRAMES < 60 || SIMULATE_PANEL_FRAMES > 3600 )); then
    profile_usage_error 'Use a simple run name and SIMULATE_PANEL_FRAMES between 60 and 3600.'
fi
case "${3:-split}" in
    split|coupled) modes=("${3:-split}") ;;
    both) modes=(split coupled) ;;
    *) profile_usage_error 'Use split, coupled or both.' ;;
esac
if [[ -n "${4:-}" && "$4" != --strict ]]; then
    profile_usage_error 'The optional fourth argument is --strict.'
fi

for mode in "${modes[@]}"; do
    export SIMULATE_VERIFY_OUT="$PWD/target/panel-cadence/$run/$mode"
    unset SIMULATE_PANEL_BASELINE
    if [[ $mode == coupled ]]; then export SIMULATE_PANEL_BASELINE=1; fi
    cargo test --release --locked -p simulate-app --bin simulate-app \
        profile_cockpit_cadence -- --ignored --nocapture
    python3 -I - "${4:-}" <<'PY'
import csv
import os
import sys
from pathlib import Path
from statistics import mean

root = Path(os.environ["SIMULATE_VERIFY_OUT"])
print(root, (root / "device.txt").read_text().strip(), (root / "targets.txt").read_text().strip())
failed = []
hz = int(os.environ["SIMULATE_PANEL_HZ"])
for name in os.environ["SIMULATE_VERIFY_SCENES"].split(","):
    with (root / f"{name.strip()}-timing.csv").open() as source:
        rows = list(csv.DictReader(source))

    def series(key):
        return [int(row[key]) for row in rows]

    def intervals(times):
        return [b - a for a, b in zip(times, times[1:])]

    def difference(end, start):
        return [b - a for a, b in zip(start, end)]

    def report(label, micros):
        ordered = sorted(micros)
        percentiles = [ordered[round(p * (len(ordered) - 1))] for p in (.5, .95, .99)]
        print(f"  {label:23} " + " ".join(f"{n/1000:7.2f}" for n in [mean(micros), *percentiles, max(micros)]))

    due, inputs, ready = map(series, ("due_us", "control_us", "ready_us"))
    fresh = series("fresh")
    applied = series("applied_frame")
    applied_at = [inputs[n] for n in applied]
    lagged = sum(n != idx for n, idx in enumerate(applied))
    elapsed = (ready[-1] - ready[0]) / 1e6
    late = [d > 2_000_000 / hz for d in difference(ready, due)]
    misses = sum(late)
    initial = sum(late[:hz])
    if misses and root.name == "split":
        failed.append(name)
    unique = len(set(series("display_ticks")))
    panel_rate = (unique - 1) / elapsed
    world_rate = panel_rate * sum(fresh) / len(fresh)
    print(f"{name.strip()}  instruments {panel_rate:.2f} Hz  world {world_rate:.2f} Hz"
          f"  later than two {hz} Hz refreshes {misses}/{len(rows)} (first second {initial})")
    print(f"  previous input still latched on {lagged}/{len(rows)} samples")
    print("  milliseconds               mean     p50     p95     p99     max")
    report("sample interval", intervals(inputs))
    report("GPU completion interval", intervals(ready))
    report("scheduled to sample", difference(inputs, due))
    report("input to physics", difference(series("physics_us"), applied_at))
    report("input to submission", difference(series("submit_us"), inputs))
    report("input to GPU done", difference(ready, applied_at))
    next_input, world_delay = 0, []
    for idx, done, updated in zip(applied, ready, fresh):
        while updated and next_input <= idx:
            world_delay.append(done - inputs[next_input])
            next_input += 1
    report("input to next world", world_delay)
if failed and "--strict" in sys.argv:
    raise SystemExit(f"Missed the display budget in {', '.join(failed)}")
PY
done
