# `sim-py` — Python Bindings for Simulate

`sim-py` exposes [forkable airspace experiments](../../book/src/airspace.md),
orbital dynamics, astronomical time-scale conversions, CCSDS Navigation Data
Messages (`OPM`, `OMM`, `OEM`, `APM`, `AEM`, `CDM`, `TDM`), NAIF SPICE binary
kernels (`DAF/SPK`, `DAF/CK`), H3 coverage and Monte Carlo sampling via PyO3
`0.30.1`. This adapter has its own Cargo workspace.

## Building with `maturin`

```bash
cd adapters/sim-py
maturin develop --release
```

## Building and Verifying Directly with Cargo (macOS)

From the repository root, pass Apple linker flags so CPython symbols resolve
dynamically at import time. The parity test runs the Rust CLI on the two-flight
and NY/NJ fixtures.

```bash
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
RUSTFLAGS="-C link-arg=-undefined -C link-arg=dynamic_lookup" \
  cargo build --manifest-path adapters/sim-py/Cargo.toml

mkdir -p target/python
ln -sf "$(cd "$CARGO_TARGET_DIR" && pwd)/debug/libsim_py.dylib" target/python/sim_py.so
export PYTHONPATH="$PWD/target/python${PYTHONPATH:+:$PYTHONPATH}"
python3 -B adapters/sim-py/tests/python_smoke.py
python3 -B adapters/sim-py/examples/airspace.py
python3 -B adapters/sim-py/tests/airspace_parity.py
```

## Running Rust Tests & Clippy

```bash
cargo test --manifest-path adapters/sim-py/Cargo.toml --no-default-features --features auto-initialize
cargo clippy --manifest-path adapters/sim-py/Cargo.toml --all-targets --no-default-features --features auto-initialize -- -D warnings
```

## Airspace

`AirspaceEnv.load(path)` accepts overrides for `step_ms`, `horizon_s`, `aircraft`
and `trial`. Supply whole seconds or `[seconds, subsecond_ticks]` for clock
arguments. `env.defer_departure("A", 120)` builds a command. Submit a list of
commands to `step`, `advance_to` or `run_batch`. The driver applies `close_pad`
immediately or queues it with `announced_at`. Snapshots stay in memory.

`run_batch({"run": env}, policies={"run": policy})` works on independent copies.
An optional `actions` mapping supplies the first decision for named jobs.
The callback receives a public dictionary with candidates and returns a list of
deferrals. Use separate state for each callback. Without callbacks, stepping
stays in Rust. `results.compare()` returns reports or individual error messages.
Use `results.world("run")` for export and `RolloutDataset` for chunked histories
and labels. The extension requires no machine learning packages.

For the optional 120 Hz fixed-wing background, add `--features episode-bridge`
to the Cargo build above. In a fresh interpreter, `sim_py.AIRSPACE_EPISODE_BRIDGE`
then reports `True`. The same parity test also verifies three branches of
`crates/sim-airspace/scenarios/delaware.json`, including native controls,
delayed motion reports, a mid-flight fork and cross-process replay.
