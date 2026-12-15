"""Run three paired NY/NJ counterfactuals with the offline Rust scheduler."""

from pathlib import Path

import sim_py

ROOT = Path(__file__).resolve().parents[3]


def main():
    parent = sim_py.AirspaceEnv.load(ROOT / "crates/sim-airspace/scenarios/ny_nj.json")
    initial = parent.reset(seed=42)
    parent.advance_to(0)  # Public boundary, before the first dispatch.
    saved = parent.snapshot()
    baseline, deferred, closed = (parent.fork(saved) for _ in range(3))
    hold = deferred.defer_departure("A", 120, action_id="defer")
    notice = closed.close_pad("W1", 300, 420, announced_at=0, notice_id="maintenance")
    assert notice["notices"] and parent.observe() == initial

    results = sim_py.run_batch(
        {"baseline": baseline, "defer": deferred, "closure": closed},
        actions={"defer": [hold]},
    )
    comparison = results.compare()
    print("branch   B arrival (s)   delivered   backlog   mean wait (s)   overlaps")
    for label in ("baseline", "defer", "closure"):
        report = comparison[label]
        arrival, _ = report["flights"]["B"]["arrival"]["start"]
        m = report["metrics"]
        print(f"{label:9} {arrival:12} {m['passenger_completions']:11} "
              f"{m['passenger_backlog']:9} {m['mean_wait_s']:15.2f} "
              f"{m['resource_overlaps']:10}")

    output = ROOT / "target/airspace-python"
    output.mkdir(parents=True, exist_ok=True)
    groups = set()
    for label, report in comparison.items():
        path = output / f"{label}.jsonl"
        results.world(label).export_jsonl(path)
        replayed = sim_py.AirspaceEnv.replay_jsonl(path)
        assert replayed.report() == report
        dataset = sim_py.RolloutDataset(replayed, history_s=90, horizons_s=[30, 90])
        groups.add(dataset.split_group_key)
        dataset.export_jsonl(output / f"{label}.windows.jsonl")
        batch = dataset.chunk(start=0, count=4)
        assert batch[0]["at"] == [0, 0] and not dataset[len(dataset) - 1]["targets"][-1]["valid"]
    assert len(groups) == 1
    print("Replay verified. Keep all three branches in the same data split.")


if __name__ == "__main__":
    main()
