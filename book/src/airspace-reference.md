# Airspace semantics and CPU measurements

The [Quickstart](airspace.md) runs the NY/NJ comparison. Use the smaller
fixture to check a policy change by hand. Run these commands from the repository root.

```sh
cargo run --locked -p sim-airspace --example airspace -- \
  --scenario crates/sim-airspace/scenarios/two_flights.json --closure-s 60 --out target/two-flights
cargo run --locked -p sim-airspace --example airspace -- --replay target/two-flights/defer.jsonl
```

Both origins are free at zero. Each leg takes 120 s and D has a single pad
with 60 s occupancy. The CLI records the following actual times in seconds.

| Decision at zero | A departs | A arrives | B departs | B arrives |
|---|---:|---:|---:|---:|
| FCFS | 0 | 120 | 60 | 180 |
| Hold A until 120 | 120 | 240 | 0 | 120 |
| Close D for [120, 180) | 60 | 180 | 120 | 240 |

## World and decision order

One `AirspaceEnv` simulates N interacting aircraft. A batch runs B independent
worlds with their own policies, clocks, calendars and input logs. A job id never
enters a random key. A failed job returns an error under its own id. Give each
job an independent policy instance and keep state outside the callback immutable.
The driver owns the snapshots, notices, truth, evaluation and any learned weights.

The schema in `crates/sim-airspace/scenarios/ny_nj.json` uses a UTC start
mapped through `SimEpoch`, a `step_ms` decision period, and an aligned
`horizon_s`. All simulation instants use master ticks. Each aircraft id starts at
one origin and is assigned exactly one leg. Flight ids, aircraft ids, vertiport
ids and pad ids are each unique within their respective sets. Routes start and
end at port positions. Intermediate waypoints are equally spaced in flying time.
Positions follow straight ECEF segments between WGS84 points, with the outgoing
segment velocity at interior waypoints and zero velocity on stands. Heights are
ellipsoidal metres. Airspace separation, terrain clearance, battery use, turnaround,
passenger transfers and stand queues are N/A.

The clock uses 46,080,000,000 ticks per second. For example, `[60, 1]` means
one tick after the first minute. A deferral sets an absolute earliest departure,
so a second hold on the same flight must extend the first. V1 supports holds
and closure endpoints through 4,294,967,295 seconds from reset.

At a decision time `t` the following order applies.

1. Process origin releases, destination releases, landings, elapsed holds,
   queued announcements, closure ends and closure starts, in that order.
   Within a class use ascending id. Same-tick driver injections follow call order.
   Deliver due motion reports and publish the frame. An immediate notice updates
   that frame without taking another measurement. Reading it consumes nothing.
2. Validate all commands at `t` before any mutation. Reuse of a command id,
   conflicts on a flight, non-ground targets and holds that fail to extend the
   current lower bound are errors. Record submitted, accepted and effective
   stages in action-id order within each stage. Completion means the hold elapsed.
3. If a hold changes or an announcement intersects a ground booking, withdraw
   **both** slots of every unlaunched flight and rerun FCFS. Retain departed
   aircraft's commitments even if an outage subsequently covers their landing.
   No airborne diversion is modeled. A new plan excludes all announced closure
   intervals, including future ones. Opening a pad needs no extra replan.
4. Choose the earliest feasible liftoff, then ascending flight id, then ascending
   pad id at each end. Book origin and destination together. Each consumed
   interval is `[start, end)` from liftoff or touchdown. If a destination conflicts,
   wait on the origin stand and check both ends again. Stands are unlimited.
5. Release departures at `t`, then process intervening events at their exact
   ticks. An off-grid announcement can trigger immediate replanning. At the next
   decision process step 1 only. Departures exactly there remain actionable.
   A multi-step advance uses empty commands after the first decision.

Natural completion requires all scheduled arrivals and pad releases. The first
decision observing that condition ends the run. Exhausting the horizon with
work remaining truncates it. The final frame has no candidates. For customized
experiments, the CLI uses the first flight in id order and the first destination
pad. The closure begins at scheduled touchdown. For a larger summary-only run try

```sh
cargo run --locked --release -p sim-airspace --example airspace -- \
  --seed 17 --aircraft 100 --step-ms 15000 --horizon-s 4200 --summary
```

## Information, recovery and windows

The dispatch desk publishes the schedule at reset and reports operational
phase and reservations immediately. Reservations are forecasts until the actual
events occur. Flight entries point to aircraft, ports and booked pads. Join on
those ids to find competitors without materializing aircraft pairs. Each entry
carries `entity_id`, `observed_at`, `available_at`, `source`, `valid` and `missing`.
Motion entries are the most recent reports with `available_at <= t`.
An awaiting or dropped report has null vectors and true masks. Before first
delivery only scheduled aircraft have placeholders.

Sensor dropout and position error use separate `TrialRng` streams keyed by seed,
trial, process, aircraft id and absolute sample tick. Siblings share the noise
draws even when motion differs. The driver stores pending deliveries and the
last delivered batch. An opaque snapshot includes the complete mutable ledger,
queue, input log, counters, terminal state and optional native episode. Immutable
scenario data is shared. Reset discards all of this run's state. Policy callbacks
live only for a rollout. To branch a recurrent policy, initialize it from the
shared public history or separately checkpoint its private memory in the driver.

A schema-v1 JSONL header carries the scenario and lineage manifest. The footer
binds final state and event digests. Replay reapplies the inputs and checks every
frame and transition, including the parent checkpoint when present. State hashing
excludes lineage, job names, paths and wall time. These are four consecutive lines
from the deferred fixture's stream.

```jsonl
{"stream":"submitted","data":[{"id":"defer","at":[0,0],"flight_id":"A","until":[120,0]}]}
{"stream":"execution","data":{"sequence":1,"action_id":"defer","at":[0,0],"stage":"submitted"}}
{"stream":"execution","data":{"sequence":2,"action_id":"defer","at":[0,0],"stage":"accepted"}}
{"stream":"execution","data":{"sequence":3,"action_id":"defer","at":[0,0],"stage":"effective"}}
```

`rollout` accepts an evaluator sink or `None` for summaries. A batch can mix
the two modes via `BatchJob::with_sink`. A failed sink affects only its job.
Summary mode retains the sparse input log and necessary state. Export and `RolloutDataset` reconstruct
one timeline offline from the last reset. A history contains public observations
in the closed interval ending at the decision. `history_complete` marks whether
the requested look-back has elapsed. Targets require distinct positive offsets
on the decision grid. Out-of-range targets are invalid with null truth. The last
state supplies labels only. Group by `split_group_key` (configuration, seed and
trial) before fitting preprocessing. Keep exogenous inputs, execution records,
truth, recorded actions, lineage and group keys out of policy features.

## Live fixed-wing background

```sh
cargo test --locked -p sim-airspace --features episode-bridge --test bridge
cargo run --locked -p sim-airspace --features episode-bridge --example airspace -- \
  --scenario crates/sim-airspace/scenarios/delaware.json --closure-s 30 --out target/airspace-delaware
```

The Delaware fixture adds a `cruise` object to two scheduled legs. One live
kinematic `CorridorNominalCruise` episode advances at 120 Hz, completing 3,600
native steps per 30-second decision. The background aircraft consumes no pad
slots. Controls latch at native step indices. A mismatched profile epoch or
nonintegral period ratio is rejected. Ground contact ends the world at that
native tick. Otherwise the episode runs to the horizon. Only delivered motion
reports reach policies. The direct episode parity test also covers restore and
replay. This validates clock integration. It supplies no eVTOL aerodynamics,
ATC or safety assurance.

## Metrics and measured scale

Arrivals through the cutoff count passengers. Mean and nearest-rank P95 are
passenger-weighted actual takeoff minus scheduled takeoff for completed service
legs. Incomplete legs never contribute a fabricated wait. Due people still on the
ground or airborne count as backlog. Zero-passenger legs have separate counts.
Utilization divides actual occupancy clipped to `[0, cutoff)` by elapsed time
times installed pads, including closed time. An empty denominator yields null.
The overlap check counts intersecting pairs on the same pad, including bookings.

```sh
cargo run --locked --release -p sim-airspace --example airspace_scale
cargo run --locked --release -p sim-airspace --example airspace_scale -- --fixed-pads
```

Measured on a Mac mini (Apple M4, 4 performance and 6 efficiency cores, 16 GB,
macOS 27.2, arm64, Rust 1.99.1). One CPU thread, release profile, seed 42,
summary-only FCFS, no file sink or Python, with the fixture's sensor noise and
delay. Each row is an actual run size. Every registered aircraft departed and
landed exactly once. Peak is measured on every liftoff and touchdown. All rows
had **zero overlaps**.

The first workload repeats the timetable and grows shared pad capacity proportionally
at the same four ports. This stresses concurrent traffic at 30-second decisions.
The second holds five pads fixed, uses 300-second decisions and allows the queue
to drain. The pad counts in the first workload are synthetic stress parameters.
Decision spacing affects the number of sensor samples and observations produced.

| Registered | Pads | Step s | Departed | Peak airborne | Sim s | Wall s | Events | Events/s | Snapshot µs | Fork µs |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 5 | 30 | 10 | 9 | 600 | 0.000630 | 50 | 79,307 | 41.54 | 1.58 |
| 100 | 50 | 30 | 100 | 90 | 600 | 0.004861 | 500 | 102,855 | 288.88 | 7.58 |
| 1,000 | 500 | 30 | 1,000 | 900 | 600 | 0.032764 | 5,000 | 152,606 | 2,139.29 | 63.04 |
| 10,000 | 5,000 | 30 | 10,000 | 9,000 | 600 | 0.334952 | 50,000 | 149,275 | 22,097.50 | 610.25 |
| 10 | 5 | 300 | 10 | 9 | 600 | 0.000109 | 50 | 460,655 | 36.38 | 1.33 |
| 100 | 5 | 300 | 100 | 27 | 4,200 | 0.003231 | 500 | 154,737 | 272.50 | 7.17 |
| 1,000 | 5 | 300 | 1,000 | 27 | 38,100 | 0.184888 | 5,000 | 27,043 | 2,108.67 | 57.04 |
| 10,000 | 5 | 300 | 10,000 | 27 | 375,600 | 18.026013 | 50,000 | 2,774 | 20,836.33 | 566.79 |

Wall time is the median of three complete rollouts after one warm-up, excluding
initialization and reset, including sampling, dispatch, event hashing and final
metrics. Each repeat checks the metrics and event digest. Events/s uses the
unrounded interval and counts one reservation, takeoff, landing and two releases
per flight. Snapshot and fork are separate medians of seven calls after the
first decision step with active calendars. Snapshot includes canonical hashing.
Fork starts from a saved value. Destruction is outside both timings. Short
measurements are especially sensitive to host scheduling.
