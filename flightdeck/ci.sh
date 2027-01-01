#!/usr/bin/env bash
# Standalone CI runner for the `flightdeck/` EFB product boundary.
# Runs only EFB crates (`aircraft-registry`, `flightdeck-briefing`, `flightdeck-core`,
# `flightdeck-link`, `flightdeck-map`, `flightdeck-ownship`, `icao-fpl`) plus `flightdeck-ffi` without touching
# any simulator, vehicle, orbital, or `simulate-app` targets.
#
# Usage:
#   flightdeck/ci.sh                    Run lint + test phases
#   flightdeck/ci.sh --phase <phase>    Run one phase: all | lint | test | release
#   flightdeck/ci.sh --with-swift       Also build xcframework and run SwiftPM tests (macOS)
set -euo pipefail

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$repo_root"

phase="all"
with_swift=0
while [[ $# -gt 0 ]]; do
    case "$1" in
        --phase)
            if [[ $# -lt 2 ]]; then
                echo "usage: $0 [--phase <all|lint|test|release>] [--with-swift]" >&2
                exit 2
            fi
            phase="$2"
            shift 2
            ;;
        --with-swift)
            with_swift=1
            shift
            ;;
        *)
            echo "unknown option: $1" >&2
            echo "usage: $0 [--phase <all|lint|test|release>] [--with-swift]" >&2
            exit 2
            ;;
    esac
done

EFB_CRATES=(
    aircraft-registry
    flightdeck-briefing
    flightdeck-core
    flightdeck-flighttest
    flightdeck-link
    flightdeck-map
    flightdeck-notam
    flightdeck-ownship
    flightdeck-planning
    flightdeck-store
    icao-fpl
)
PKG_FLAGS=()
for pkg in "${EFB_CRATES[@]}"; do
    PKG_FLAGS+=(-p "$pkg")
done

gate() {
    echo "==> $*"
    "$@"
}

with_ffi_lock() {
    local ffi_dir="$repo_root/flightdeck/crates/flightdeck-ffi"
    local ffi_lock="$ffi_dir/Cargo.lock"
    (
        had_lock=0
        backup=""
        if [[ -f "$ffi_lock" ]]; then
            had_lock=1
            backup="$(mktemp)"
            cp "$ffi_lock" "$backup"
        fi
        cleanup_ffi_lock() {
            if [[ "${had_lock:-0}" -eq 1 && -n "${backup:-}" ]]; then
                mv -f "$backup" "$ffi_lock"
            else
                rm -f "$ffi_lock"
            fi
        }
        trap cleanup_ffi_lock EXIT
        cp "$repo_root/Cargo.lock" "$ffi_lock"
        "$@"
    )
}

run_lint() {
    gate cargo fmt --check "${PKG_FLAGS[@]}"
    gate cargo clippy "${PKG_FLAGS[@]}" --all-targets --locked -- -D warnings
    gate cargo clippy "${PKG_FLAGS[@]}" --target wasm32-unknown-unknown --locked -- -D warnings
    RUSTDOCFLAGS="-D missing_docs -D rustdoc::broken_intra_doc_links" \
        gate cargo doc "${PKG_FLAGS[@]}" --no-deps --locked
    gate with_ffi_lock cargo clippy \
        --manifest-path flightdeck/crates/flightdeck-ffi/Cargo.toml \
        --target-dir "$repo_root/target/flightdeck-ffi" \
        --all-targets -- -D warnings
    # Staging builds hold code that the default features leave out.
    gate cargo clippy -p icao-fpl --all-features --all-targets --locked -- -D warnings
    gate with_ffi_lock cargo clippy \
        --manifest-path flightdeck/crates/flightdeck-ffi/Cargo.toml \
        --target-dir "$repo_root/target/flightdeck-ffi" \
        --features staging-env --all-targets -- -D warnings
    gate "$repo_root/flightdeck/scripts/check-swift-perf-guards.sh" "$repo_root"
    gate "$repo_root/flightdeck/scripts/check-swift-style.sh" "$repo_root"
    gate "$repo_root/flightdeck/scripts/check-release-env-gate.sh" "$repo_root"
    gate "$repo_root/flightdeck/scripts/check-release-env-gate.test.sh"
    gate "$repo_root/flightdeck/scripts/fetch-bundle-resources.test.sh"
}

run_test() {
    gate cargo test "${PKG_FLAGS[@]}" --all-targets --locked
    gate with_ffi_lock cargo test \
        --manifest-path flightdeck/crates/flightdeck-ffi/Cargo.toml \
        --target-dir "$repo_root/target/flightdeck-ffi"
    gate cargo test -p icao-fpl --all-features --locked
    gate with_ffi_lock cargo test \
        --manifest-path flightdeck/crates/flightdeck-ffi/Cargo.toml \
        --target-dir "$repo_root/target/flightdeck-ffi" \
        --features staging-env
    if [[ "$with_swift" -eq 1 ]]; then
        gate "$repo_root/flightdeck/build-xcframework.sh"
        gate swift test --package-path "$repo_root/flightdeck/swift/FlightDeckKit"
    fi
}

run_release() {
    gate cargo build "${PKG_FLAGS[@]}" --release --locked
}

case "$phase" in
    all)
        run_lint
        run_test
        ;;
    lint)
        run_lint
        ;;
    test)
        run_test
        ;;
    release)
        run_release
        ;;
    *)
        echo "unknown phase: $phase (expected all, lint, test, or release)" >&2
        exit 2
        ;;
esac

echo "==> flightdeck CI passed ($phase)"
