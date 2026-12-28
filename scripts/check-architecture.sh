#!/usr/bin/env bash
# Architectural boundary, dependency DAG, export hygiene, and domain-naming gate:
#   1. Enforces Cargo dependency DAG: sim-spacetime, sim-orbital, sim-analysis, and sim-mission
#      must never pull in sim-core, jsbsim, sim-scenery, flightbag, sim-render, wgpu,
#      hifitime, or Navigate's filter, visual and sky crates (its SPK reader in
#      navigate-astrodynamics is the one shared ephemeris reader), and must respect the strict DAG
#      sim-spacetime -> {sim-orbital, sim-analysis} -> sim-mission, and sim-core reaches
#      the orbital stack only through sim-universe.
#   2. Verifies every workspace member that does not inherit `[workspace.lints]` repeats the
#      forbidden lint table. How sibling repositories are pinned is
#      check-sibling-sources.sh's rule.
#   3. Verifies top-level lib.rs in sim-spacetime, sim-orbital, sim-analysis, and sim-mission
#      use private `mod ...;` and explicit `pub use` (no `pub mod` or `pub use ...::*;`).
#   4. Keeps one world: `sim-bodies` holds the body catalog and the only adapter onto
#      `world-potential`'s spherical-harmonic synthesis; `sim-geo` (the field traits and
#      simulator coordinate/origin extensions over `geodesy`) stays on `geodesy`, `glam` and
#      `world-core` alone; the orbital tier and the tier bridge read the catalog,
#      the devices read the fields a caller hands them, and no crate carries a harmonic
#      evaluator of its own.
#   5. Rejects process/legacy naming (`gate*`, `audit*`, `probe*`, `gmat*`) in test filenames
#      and public APIs, as well as misleading `HaloSeed` / `target_l2_halo_orbit` aliases.
#   6. Keeps the avionics crates free of the JSBSim flight model: built on their own,
#      sim-avionics-bay, sim-avionics-panel (with its maps too) and sim-indicate take
#      sim-core and sim-pack without their `jsbsim` features.
set -euo pipefail

root="${1:-$(cd "$(dirname "$0")/.." && pwd)}"
cd "$root"

failures=0
fail() {
    echo "check-architecture: $*" >&2
    failures=$((failures + 1))
}

# 1 & 2. Inspect cargo metadata and root Cargo.toml via python3
python3 -X utf8 - <<'PY' || failures=$((failures + 1))
import json
import subprocess
import sys
import tomllib
from pathlib import Path

meta_raw = subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1"], text=True
)
meta = json.loads(meta_raw)

nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
pkg_by_id = {p["id"]: p for p in meta["packages"]}
id_by_name = {
    p["name"]: p["id"]
    for p in meta["packages"]
    if p["id"] in meta["workspace_members"]
}

def runtime_closure(crate_name: str) -> set[str]:
    start = id_by_name[crate_name]
    visited = set()
    stack = [start]
    while stack:
        cur = stack.pop()
        if cur in visited:
            continue
        visited.add(cur)
        for dep in nodes[cur].get("deps", []):
            # Exclude dev-only dependencies from library runtime closure
            kinds = [k.get("kind") for k in dep.get("dep_kinds", [])]
            if kinds and all(k == "dev" for k in kinds):
                continue
            stack.append(dep["pkg"])
    return {pkg_by_id[i]["name"] for i in visited if i != start}

errors = []

forbidden_foundation = {
    "sim-core",
    "jsbsim",
    "sim-scenery",
    "flightbag",
    "flightbag-airports",
    "flightbag-core",
    "sim-render",
    "wgpu",
    "navigate-celestial",
    "navigate-fusion",
    "navigate-visual",
    "hifitime",
}

for crate in (
    "sim-analysis-contract",
    "sim-bodies",
    "sim-spacetime",
    "sim-orbital",
    "sim-analysis",
    "sim-mission",
):
    if crate not in id_by_name:
        errors.append(f"missing required workspace crate `{crate}`")
        continue
    closure = runtime_closure(crate)
    bad = sorted(closure & forbidden_foundation)
    if bad:
        errors.append(
            f"`{crate}` must not depend on runtime/scenery/render/navigate crates, found: {bad}"
        )

if "sim-spacetime" in id_by_name:
    st_closure = runtime_closure("sim-spacetime")
    for higher in ("sim-analysis-contract", "sim-orbital", "sim-analysis", "sim-mission"):
        if higher in st_closure:
            errors.append(f"`sim-spacetime` must not depend on `{higher}`")

if "sim-analysis-contract" in id_by_name:
    ac_closure = runtime_closure("sim-analysis-contract")
    if "sim-spacetime" not in ac_closure:
        errors.append("`sim-analysis-contract` must depend on `sim-spacetime`")
    for higher in ("sim-orbital", "sim-analysis", "sim-mission"):
        if higher in ac_closure:
            errors.append(f"`sim-analysis-contract` must not depend on `{higher}`")

if "sim-orbital" in id_by_name:
    orb_closure = runtime_closure("sim-orbital")
    if "sim-spacetime" not in orb_closure:
        errors.append("`sim-orbital` must depend on `sim-spacetime`")
    for higher in ("sim-analysis", "sim-mission"):
        if higher in orb_closure:
            errors.append(f"`sim-orbital` must not depend on `{higher}`")

if "sim-analysis" in id_by_name:
    ana_closure = runtime_closure("sim-analysis")
    if "sim-spacetime" not in ana_closure:
        errors.append("`sim-analysis` must depend on `sim-spacetime`")
    for peer in ("sim-orbital", "sim-mission"):
        if peer in ana_closure:
            errors.append(
                f"`sim-analysis` must remain propagator-agnostic and not depend on `{peer}`"
            )

# One world. A body's fields, air and limits are data in sim-bodies' catalog, which sits
# above the providers it names (sim-atmosphere, sim-spacetime) and below everything that
# flies or senses. It is the only crate that links world-potential, so gravity and
# magnetism have one synthesis; sim-geo holds the field traits and world-core interop alone.
workspace_ids = set(meta["workspace_members"])
direct = {
    p["name"]: {d["name"] for d in p["dependencies"]}
    for p in meta["packages"]
    if p["id"] in workspace_ids
}
for crate, deps in sorted(direct.items()):
    if "world-potential" in deps and crate != "sim-bodies":
        errors.append(
            f"`{crate}` must not depend on `world-potential`; read fields through sim-bodies"
        )
if direct.get("sim-geo", set()) != {"geodesy", "glam", "world-core"}:
    errors.append(
        f"`sim-geo` must depend on `geodesy`, `glam` and `world-core` alone, found: {sorted(direct.get('sim-geo', set()))}"
    )
if "sim-bodies" in id_by_name:
    bodies_closure = runtime_closure("sim-bodies")
    for req in ("sim-geo", "sim-atmosphere", "sim-spacetime", "world-potential"):
        if req not in bodies_closure:
            errors.append(f"`sim-bodies` must depend on `{req}`")
    for higher in ("sim-orbital", "sim-analysis", "sim-mission", "sim-universe", "sim-devices"):
        if higher in bodies_closure:
            errors.append(f"`sim-bodies` must not depend on `{higher}`")
    # sim-devices reads the field a caller hands it through sim-geo's traits and names no body.
    for reader in ("sim-orbital", "sim-universe"):
        if reader in id_by_name and "sim-bodies" not in runtime_closure(reader):
            errors.append(f"`{reader}` must read bodies from `sim-bodies`")
else:
    errors.append("missing required workspace crate `sim-bodies`")

# Flight dynamics and orbital propagation meet only in sim-universe, which
# owns the one frame change between them; a second bridge would hand vessels
# over with its own orientation model and they would jump.
if "sim-core" in id_by_name:
    core_closure = runtime_closure("sim-core")
    for orbital in ("sim-orbital", "sim-mission", "sim-universe"):
        if orbital in core_closure:
            errors.append(f"`sim-core` must not depend on `{orbital}`; bridge through sim-universe")
if "sim-universe" in id_by_name:
    uni_closure = runtime_closure("sim-universe")
    for req in ("sim-core", "sim-orbital", "sim-spacetime"):
        if req not in uni_closure:
            errors.append(f"`sim-universe` must depend on `{req}`")

# Avionics read sim-core's time and state types, and their maps sim-pack's packages, but no
# flight model. The closures above come from the whole workspace, where the simulator switches
# `jsbsim` on for every member, so this asks cargo for each crate alone.
for crate, features in (
    ("sim-avionics-bay", ""),
    ("sim-avionics-panel", ""),
    ("sim-avionics-panel", "maps"),
    ("sim-indicate", ""),
):
    if crate not in id_by_name:
        errors.append(f"missing required workspace crate `{crate}`")
        continue
    tree = subprocess.check_output(
        ["cargo", "tree", "--locked", "-p", crate, "--features", features, "-e", "normal",
         "--target", "all", "--prefix", "none", "--format", "{p}"],
        text=True,
    )
    if any(line.split(" ")[0] == "jsbsim" for line in tree.splitlines()):
        built = f"`{crate}` with `{features}`" if features else f"`{crate}`"
        errors.append(
            f"{built} must not depend on `jsbsim`; take sim-core and sim-pack without that feature"
        )

if "sim-mission" in id_by_name:
    mis_closure = runtime_closure("sim-mission")
    for req in ("sim-spacetime", "sim-orbital"):
        if req not in mis_closure:
            errors.append(f"`sim-mission` must depend on `{req}`")

# Product boundary: keep every EFB (`flightdeck/crates/*`) crate strictly decoupled from
# all `sim-*`, `aviate-*`, `pilotage-*`, `jsbsim`, and simulator app crates so
# `flightdeck/` can be split into a standalone `SokolySystems/FlightDeck` repository cleanly.
efb_crates = sorted(
    pkg["name"]
    for pkg in meta["packages"]
    if pkg["id"] in workspace_ids
    and "/flightdeck/crates/" in pkg["manifest_path"].replace("\\", "/")
)
for required_efb in ("flightdeck-ownship", "flightdeck-link", "flightdeck-map", "flightdeck-core", "icao-fpl", "aircraft-registry"):
    if required_efb not in efb_crates:
        errors.append(f"missing required EFB crate `{required_efb}`")
for efb_crate in efb_crates:
    efb_closure = runtime_closure(efb_crate)
    if efb_crate == "flightdeck-pilotage":
        bad_efb = sorted(
            dep
            for dep in efb_closure
            if dep.startswith(("sim-", "aviate"))
            or dep in {"jsbsim", "simulate-app", "ironbird", "flightdeck-core"}
        )
    else:
        bad_efb = sorted(
            dep
            for dep in efb_closure
            if dep.startswith(("sim-", "aviate", "pilotage"))
            or dep in {"jsbsim", "simulate-app", "ironbird"}
        )
    if bad_efb:
        errors.append(
            f"`{efb_crate}` must remain decoupled from simulator/FC crates, found: {bad_efb}"
        )

if "flightdeck-link" in id_by_name:
    link_closure = runtime_closure("flightdeck-link")
    for higher in ("flightdeck-map", "flightdeck-core"):
        if higher in link_closure:
            errors.append(f"`flightdeck-link` must not depend on `{higher}`")
if "flightdeck-map" in id_by_name:
    map_closure = runtime_closure("flightdeck-map")
    # A panel that only reads charts takes the map crate without any radio link.
    for other in ("flightdeck-core", "flightdeck-link"):
        if other in map_closure:
            errors.append(f"`flightdeck-map` must not depend on `{other}`")

forbidden_aircraft_heavy_deps = {
    "flightbag-core",
    "flightbag",
    "flightbag-airports",
    "world-core",
    "libm",
    "jsbsim",
    "simulate-app",
    "ironbird",
}
for lightweight_efb_crate in ("icao-fpl", "aircraft-registry"):
    if lightweight_efb_crate not in id_by_name:
        errors.append(f"missing required EFB crate `{lightweight_efb_crate}`")
        continue
    lw_closure = runtime_closure(lightweight_efb_crate)
    if "flightbag-aircraft" not in lw_closure:
        errors.append(
            f"`{lightweight_efb_crate}` must depend on zero-dep `flightbag-aircraft`"
        )
    bad_lw = sorted(
        dep
        for dep in lw_closure
        if dep in forbidden_aircraft_heavy_deps
        or dep.startswith(("sim-", "aviate", "pilotage"))
    )
    if bad_lw:
        errors.append(
            f"`{lightweight_efb_crate}` must not pull heavy Flightbag/world/sim crates, found: {bad_lw}"
        )

ffi_toml_path = Path("flightdeck/crates/flightdeck-ffi/Cargo.toml")
if ffi_toml_path.is_file():
    with ffi_toml_path.open("rb") as ff:
        ffi_toml = tomllib.load(ff)
    ffi_deps = set(ffi_toml.get("dependencies", {}).keys())
    bad_ffi = sorted(
        dep
        for dep in ffi_deps
        if dep.startswith(("sim-", "aviate", "pilotage"))
        or dep in {"jsbsim", "simulate-app", "ironbird"}
    )
    if bad_ffi:
        errors.append(
            f"`flightdeck/crates/flightdeck-ffi/Cargo.toml` must not depend on simulator/FC crates, found: {bad_ffi}"
        )
else:
    errors.append(f"missing EFB FFI manifest `{ffi_toml_path}`")

with Path("Cargo.toml").open("rb") as f:
    cargo_toml = tomllib.load(f)

# Core crates under `crates/*` stay FC/GCS/EFB-independent; Aviate, Pilotage, and FlightDeck
# belong outside `crates/*`. Core crates and headless apps must also never reach `sim-maplibre`
# or any `*-visual-*` display-only provider crate.
headless_apps = ("wargame-harness", "nav-trial", "ironbird", "link-replay")
for member in cargo_toml.get("workspace", {}).get("members", []):
    if not member.startswith("crates/"):
        continue
    with (Path(member) / "Cargo.toml").open("rb") as mf:
        mt = tomllib.load(mf)
    crate_name = mt["package"]["name"]
    if crate_name in id_by_name:
        closure = runtime_closure(crate_name)
        bad_fc = sorted(
            dep
            for dep in closure
            if dep.startswith(("aviate", "pilotage", "flightdeck"))
        )
        if bad_fc:
            errors.append(
                f"core crate `{crate_name}` must stay FC/GCS/EFB-independent, found: {bad_fc}"
            )
        bad_visual = sorted(
            dep
            for dep in closure
            if dep == "sim-maplibre"
            or ("-visual-" in dep and not dep.startswith("navigate-"))
        )
        if bad_visual:
            errors.append(
                f"core crate `{crate_name}` must not depend on display-only visual crate(s): {bad_visual}"
            )
for app_name in headless_apps:
    if app_name not in id_by_name:
        continue
    app_closure = runtime_closure(app_name)
    bad_visual = sorted(
        dep
        for dep in app_closure
        if dep == "sim-maplibre"
        or ("-visual-" in dep and not dep.startswith("navigate-"))
    )
    if bad_visual:
        errors.append(
            f"headless app `{app_name}` must not depend on display-only visual crate(s): {bad_visual}"
        )

required_forbid_clippy = (
    "unwrap_used",
    "expect_used",
    "panic",
    "todo",
    "unimplemented",
    "unreachable",
    "exit",
    "mem_forget",
    "get_unwrap",
)
for member in cargo_toml.get("workspace", {}).get("members", []):
    member_toml_path = Path(member) / "Cargo.toml"
    with member_toml_path.open("rb") as mf:
        mt = tomllib.load(mf)
    lints = mt.get("lints", {})
    if lints.get("workspace") is True:
        continue
    rust_lints = lints.get("rust", {})
    clippy_lints = lints.get("clippy", {})
    if rust_lints.get("unsafe_code") != "forbid":
        errors.append(f"`{member_toml_path}` must set `lints.rust.unsafe_code = \"forbid\"`")
    for lint_name in required_forbid_clippy:
        if clippy_lints.get(lint_name) != "forbid":
            errors.append(
                f"`{member_toml_path}` must set `lints.clippy.{lint_name} = \"forbid\"` (found {clippy_lints.get(lint_name)!r})"
            )

if errors:
    for e in errors:
        print(f"check-architecture: {e}", file=sys.stderr)
    sys.exit(1)
PY

# 3. Export hygiene in foundation/domain crates
for lib in \
    crates/sim-analysis-contract/src/lib.rs \
    crates/sim-spacetime/src/lib.rs \
    crates/sim-orbital/src/lib.rs \
    crates/sim-analysis/src/lib.rs \
    crates/sim-mission/src/lib.rs
do
    if grep -nE '^[[:space:]]*pub[[:space:]]+mod[[:space:]]+' "$lib" >/dev/null; then
        fail "$lib: use private 'mod ...;' with explicit 'pub use' instead of 'pub mod'"
    fi
    if grep -nE '^[[:space:]]*pub[[:space:]]+use[[:space:]]+.*::\*;' "$lib" >/dev/null; then
        fail "$lib: glob re-export 'pub use ...::*;' is forbidden"
    fi
done

# files_matching <pattern> <find arguments...>: the files with a line that matches.
# One grep reads them all. Starting one for each file takes minutes on Windows.
files_matching() {
    local pattern="$1"
    shift
    find "$@" -print0 | xargs -0 grep -lE "$pattern" | sort
}
# The loops below would not notice if xargs did not start.
xargs true </dev/null || fail "xargs does not start; on Windows, a very long PATH can cause that"

# 4. One harmonic synthesis. A recurrence over Legendre functions or solid harmonics
#    outside world-potential is a second gravity or magnetic model waiting to disagree
#    with the first, and a production call to the World Magnetic Model from a simulated
#    device is a second truth field.
while IFS= read -r src_file; do
    fail "$src_file: harmonic synthesis belongs to world-potential, reached through sim-bodies"
done < <(files_matching 'fn[[:space:]]+[a-z0-9_]*(spherical_harmonic|solid_harmonic|legendre|normalized_vw|cunningham)[a-z0-9_]*[[:space:]]*[(<]' \
    crates adapters apps vehicles -name '*.rs' -type f -not -name 'tests.rs' -not -path '*/tests/*')
while IFS= read -r src_file; do
    fail "$src_file: simulated fields come from sim-bodies, not a model crate directly"
done < <(files_matching 'world_geomag|world_potential' \
    crates/sim-devices crates/sim-orbital crates/sim-universe crates/sim-core \
    -path '*/src/*' -name '*.rs' -type f -not -name 'tests.rs' -not -path '*/tests/*')

# 5. Domain naming hygiene on test filenames and public APIs
while IFS= read -r test_file; do
    base="${test_file##*/}"
    case "$base" in
        gate* | audit* | probe* | gmat*)
            fail "$test_file: use domain-specific test filename instead of process/legacy prefix ($base)"
            ;;
    esac
done < <(find crates adapters vehicles apps -path '*/tests/*.rs' -type f | sort)

while IFS= read -r src_file; do
    fail "$src_file: forbidden legacy/misleading public symbol name (Gmat / HaloSeed / target_l2_halo_orbit)"
done < <(files_matching 'pub[[:space:]]+(fn|struct|enum|trait|type)[[:space:]]+[A-Za-z0-9_]*(Gmat|gmat|HaloSeed|target_l2_halo_orbit)' \
    crates adapters vehicles -name '*.rs' -type f)

# 6. GPU texture readback / COPY_SRC / map_async allowlist (display-only pixel leakage guard)
allowed_readback_paths=(
    "crates/sim-render/src/vector_pass/target.rs"
    "crates/sim-render/src/aperture/target.rs"
    "crates/sim-render/src/flock/target.rs"
    "adapters/sim-maplibre/src/hangar_preview/gpu.rs"
    "adapters/sim-maplibre/src/water/shoreline.rs"
    "adapters/sim-maplibre/src/weather_pass/node.rs"
    "adapters/sim-maplibre/src/weather_pass/gpu.rs"
    "adapters/sim-maplibre/src/runtime/readback.rs"
    "apps/simulate-app/src/gallery.rs"
)
while IFS= read -r src_file; do
    allowed=0
    for ok_path in "${allowed_readback_paths[@]}"; do
        if [ "$src_file" = "$ok_path" ]; then
            allowed=1
            break
        fi
    done
    if [ "$allowed" -eq 0 ]; then
        fail "$src_file: unaudited GPU readback/COPY_SRC/map_async usage (display-only boundary)"
    fi
done < <(files_matching 'copy_texture_to_buffer|TextureUsages::COPY_SRC|\.map_async\(' \
    crates adapters apps vehicles flightdeck -path '*/src/*.rs' -type f \
    -not -name 'tests.rs' -not -name '*_tests.rs' -not -path '*/tests/*')

if [ "$failures" -gt 0 ]; then
    echo "check-architecture: $failures violation(s)" >&2
    exit 1
fi
echo "check-architecture: ok"
