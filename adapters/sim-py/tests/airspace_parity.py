"""Compare real CPython extension runs against independently run Rust CLI streams."""

import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

import sim_py

ROOT = Path(__file__).resolve().parents[3]
SCENARIOS = ROOT / "crates/sim-airspace/scenarios"


def policy(frame):
    assert not {"manifest", "seed", "truth", "targets", "split_group_key"} & frame.keys()
    for field in ("ports", "flights", "motion", "notices", "candidates"):
        assert all(r["available_at"] <= frame["at"] for r in frame[field])
    if frame["at"] == [0, 0]:
        return [sim_py.defer_departure(frame, "A", 120, action_id="defer")]
    return []


def broken(_frame):
    raise ValueError("deliberate per-job failure")


def read_rows(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def check(scenario, pad, start, duration, out):
    out.mkdir()
    bridge = scenario.name == "delaware.json"
    features = ["--features", "episode-bridge"] if bridge else []
    subprocess.run(
        ["cargo", "run", "--quiet", "--locked", "-p", "sim-airspace", *features, "--example",
         "airspace", "--", "--scenario", str(scenario), "--closure-s", str(duration),
         "--seed", "42", "--out", str(out)],
        check=True, cwd=ROOT,
    )
    rust = json.loads((out / "comparison.json").read_text())
    parent = sim_py.AirspaceEnv.load(scenario)
    initial = parent.reset(42)
    assert parent.advance_to([0, 0])["observation"] == initial
    saved = parent.snapshot()
    baseline, deferred, closed = (parent.fork(saved) for _ in range(3))
    closed.close_pad(pad, start, start + duration, notice_id="maintenance")
    jobs = {"closure": closed, "bad": baseline, "defer": deferred, "baseline": baseline,
            "bad-input": baseline, "bad-world": None}
    results = sim_py.run_batch(
        jobs, actions={"bad-input": [{"missing": 1}]}, policies={"defer": policy, "bad": broken}
    )
    python = results.compare()
    assert "deliberate per-job failure" in python.pop("bad")["error"]
    assert "error" in python.pop("bad-input")
    assert "AirspaceEnv" in python.pop("bad-world")["error"]
    assert parent.observe() == initial and baseline.observe() == initial
    assert python == rust
    for label, report in python.items():
        world = results.world(label)
        path = out / f"python-{label}.jsonl"
        world.export_jsonl(path)
        rows = read_rows(path)
        reference = read_rows(out / f"{label}.jsonl")
        assert rows == reference, label
        assert rows[-1]["data"]["event_digest"] == report["event_digest"]
        assert sim_py.AirspaceEnv.replay_jsonl(out / f"{label}.jsonl").report() == report
        dataset = sim_py.RolloutDataset(world, 90, [30, 90])
        assert dataset.chunk(0, len(dataset)) == read_rows(out / f"{label}.windows.jsonl")
        assert dataset.split_group_key == rust["baseline"]["manifest"]["split_group_key"]

    actions = [deferred.defer_departure("A", 120, "defer")]
    step = deferred.advance_to(600, actions)
    recorded = read_rows(out / "defer.jsonl")
    assert step["events"] == [r["data"] for r in recorded if r["stream"] == "event"]
    assert step["outcomes"] == [r["data"] for r in recorded if r["stream"] == "execution"]
    assert [outcome["stage"] for outcome in step["outcomes"]] == [
        "submitted", "accepted", "effective", "completed"
    ]
    assert step["at"] == rust["defer"]["metrics"]["at"]
    assert deferred.restore(saved) == initial
    try:
        deferred.step(actions + actions)
    except ValueError as error:
        assert "duplicate" in str(error)
    else:
        raise AssertionError("duplicate command was accepted")
    assert deferred.observe() == initial
    assert deferred.step(actions)["at"] == [30, 0]
    if bridge:
        assert not any(m["entity_id"] == "FW" for m in initial["motion"])
        assert any(m["entity_id"] == "FW" for m in deferred.observe()["motion"])
        assert deferred.truth()["aircraft"][-1]["episode"]["step"] == 3600
        mid = deferred.snapshot()
        assert deferred.fork(mid).step() == deferred.step()
    assert parent.reset(42) == initial
    assert parent.rollout(policy) == rust["defer"]["metrics"]
    if pad == "D":
        assert [python[k]["flights"]["B"]["arrival"]["start"][0]
                for k in ("baseline", "defer", "closure")] == [180, 120, 240]


def main():
    build = ROOT / "target"
    build.mkdir(exist_ok=True)
    with TemporaryDirectory(dir=build) as tmp:
        check(SCENARIOS / "two_flights.json", "D", 120, 60, Path(tmp) / "fixture")
        check(SCENARIOS / "ny_nj.json", "W1", 300, 120, Path(tmp) / "ny_nj")
        if sim_py.AIRSPACE_EPISODE_BRIDGE:
            check(SCENARIOS / "delaware.json", "E1", 90, 30, Path(tmp) / "delaware")
    count = 9 if sim_py.AIRSPACE_EPISODE_BRIDGE else 6
    print(f"Rust/Python parity passed for {count} branches, including replay and windows.")


if __name__ == "__main__":
    main()
