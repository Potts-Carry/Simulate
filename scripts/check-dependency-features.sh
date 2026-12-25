#!/usr/bin/env bash
# Dependency features Simulate must never build with, as crate:prefix:
#   - jsbsim's features starting with `__`: they serve its oracle tooling
#     only (`__oracle` exposes internals outside its semver promise,
#     `__platform-libm` changes its numerical results).
#   - nyx-space's `premium` feature: proprietary/non-free extensions that must
#     never enter this AGPL-3.0-or-later workspace build graph.
# Feature unification lets any crate in the graph switch a feature on, so
# the check reads the resolved graph rather than Simulate's own manifests. It
# resolves every feature of Simulate's own workspace members, dev-dependencies
# included, for the host and for wasm32, which is a superset of any build.
# `--all-features` would be wrong: a path dependency inside the workspace
# directory becomes an implicit member, and it would switch on the
# forbidden crate's own features.
# Usage: scripts/check-dependency-features.sh [workspace-root]
set -euo pipefail

root="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$root"

python3 -X utf8 -I - <<'PY'
import json
import subprocess
import sys

# Crate -> prefix of the features that it must never be built with.
FORBIDDEN = {"jsbsim": "__", "nyx-space": "premium"}


def output(*command):
    return subprocess.run(command, stdout=subprocess.PIPE, text=True, check=True).stdout


def cargo_metadata(*args):
    return json.loads(output("cargo", "metadata", "--format-version", "1", *args))


def asks_for(package, crate, prefix):
    """Whether a manifest asks for such a feature, directly or through one of its own features."""
    direct = any(
        feature.startswith(prefix)
        for dependency in package["dependencies"]
        if dependency["name"] == crate
        for feature in dependency["features"]
    )
    return direct or any(
        value.startswith((f"{crate}/{prefix}", f"{crate}?/{prefix}"))
        for values in package["features"].values()
        for value in values
    )


# Every feature of every workspace member except the forbidden crates.
workspace = cargo_metadata("--no-deps")
own_features = [
    f"{package['name']}/{feature}"
    for package in workspace["packages"]
    if package["id"] in workspace["workspace_members"] and package["name"] not in FORBIDDEN
    for feature in package["features"]
]
switch_on = ["--features", ",".join(own_features)] if own_features else []
host = next(line for line in output("rustc", "-vV").splitlines() if line.startswith("host: "))

failures = []
for platform in (host.removeprefix("host: "), "wasm32-unknown-unknown"):
    metadata = cargo_metadata(*switch_on, "--filter-platform", platform)
    names = {package["id"]: package["name"] for package in metadata["packages"]}
    for crate, prefix in FORBIDDEN.items():
        resolved = {
            feature
            for node in metadata["resolve"]["nodes"]
            if names.get(node["id"]) == crate
            for feature in node["features"]
            if feature.startswith(prefix)
        }
        if resolved:
            # Name each package that asks for such a feature.
            culprits = {p["name"] for p in metadata["packages"] if asks_for(p, crate, prefix)}
            failures.append(f"{crate} is built with {','.join(sorted(resolved))} on {platform}, "
                            f"enabled by: {','.join(sorted(culprits)) or 'unknown'}")

for failure in failures:
    print(f"check-dependency-features: {failure}", file=sys.stderr)
sys.exit(1 if failures else 0)
PY
echo "check-dependency-features: ok"
