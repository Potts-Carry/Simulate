# Multi-Agent Research Testbed Quickstart

**What happens to flight B if A waits at its stand?** Ten synthetic air taxis
share five pads at JFK, LGA, EWR and Manhattan West. The driver snapshots the
initial observation before dispatch. Three copies run with seed 42 and the same
sensor draws. One runs FCFS, one holds A until 120 s, and one announces at
reset that W1 will close for `[300, 420)` seconds.

## Run from the repository root

```sh
cargo run --locked -p sim-airspace --example airspace
```

With the [Python extension built](../../adapters/sim-py/README.md), run
`python3 -B adapters/sim-py/examples/airspace.py`. Both paths use the same Rust
engine. Once dependencies are built, the experiment runs entirely on a local CPU.

Measured over 600 simulated seconds, with 30-second decisions and 20 windows per branch.

| Branch | B arrives (s) | People delivered | Wait mean / P95 (s) | Backlog | Empty legs completed | Pad use | Overlaps |
|---|---:|---:|---:|---:|---:|---:|---:|
| Baseline | 360 | 18 | 40.00 / 120 | 0 | 2 | 27.50% | 0 |
| Defer A | 300 | 18 | 40.00 / 120 | 0 | 2 | 27.50% | 0 |
| Close W1 | 480 | 17 | 112.94 / 240 | 1 | 2 | 23.50% | 0 |

B gains a minute even though the average wait stays the same. Compare individual
flight IDs as well as totals. Wait covers delivered passengers. Backlog counts
people due and still waiting or airborne. Pad use includes closed time in capacity.

## Swap a policy

```python
import sim_py as sim

env = sim.AirspaceEnv.load("crates/sim-airspace/scenarios/ny_nj.json")
env.reset(42)
saved = env.snapshot()

def policy(frame):
    if frame["at"] == [0, 0]:
        return [sim.defer_departure(frame, "A", 120)]
    return []

jobs = {key: env.fork(saved) for key in ("baseline", "defer", "closure")}
jobs["closure"].close_pad("W1", 300, 420)
runs = sim.run_batch(jobs, policies={"defer": policy})
for key, report in runs.compare().items():
    print(key, report["flights"]["B"]["arrival"]["start"])
data = sim.RolloutDataset(runs.world("defer"), history_s=90, horizons_s=[30, 90])
```

In Rust, implement `Policy::decide` or pass a closure to `rollout`. Read
`frame.candidates`, return timestamped `DeferDeparture` values or an empty list,
and use a fresh policy per job. Each job owns a world of interacting flights.

## Read the data

The CLI verifies replay and writes reports, JSONL and window files under
`target/airspace`. Time pairs are [whole seconds, subsecond ticks] at 46,080,000,000 ticks/s.

| Record | Use |
|---|---|
| `observation` | Delivered schedule, reservations, notices, candidates and masked ECEF position (m) and velocity (m/s). |
| `exogenous`, `submitted`, `execution`, `event` | Driver inputs, chosen holds, lifecycle and actual dispatch operations. |
| `truth`, `end` | Unmasked evaluation samples and final digests. |
| Window | Feed only `history` and `candidates`. Keep `recorded_actions` and valid `targets` as labels. Assign each `split_group_key` to one split. |

V1 uses one leg per aircraft, linear route segments and unlimited stands.
Aircraft energy, separation, diversion and operational safety are N/A.
See [semantics, fixtures and measured scale](airspace-reference.md).
