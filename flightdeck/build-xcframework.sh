#!/usr/bin/env bash
# Builds the `flightdeck-ffi` Rust static library for macOS (arm64), iOS/iPadOS device,
# iOS/iPadOS Simulator, visionOS device, and visionOS Simulator, then packages
# `target/flightdeck-ffi/FlightDeckFFI.xcframework`.
#
# Usage:
#   flightdeck/build-xcframework.sh              # production (default; staging-env OFF)
#   flightdeck/build-xcframework.sh --staging    # staging (enables --features staging-env)
#   FLIGHTDECK_ENV=staging flightdeck/build-xcframework.sh
set -euo pipefail

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
ffi_dir="$repo_root/flightdeck/crates/flightdeck-ffi"
out_dir="$repo_root/target/flightdeck-ffi"
xcf_path="$out_dir/FlightDeckFFI.xcframework"

env_name="${FLIGHTDECK_ENV:-production}"
for arg in "$@"; do
    case "$arg" in
        --staging)
            env_name="staging"
            ;;
        --production)
            env_name="production"
            ;;
        *)
            echo "unknown option: $arg" >&2
            echo "usage: $0 [--staging|--production]" >&2
            exit 2
            ;;
    esac
done

cargo_features=()
case "$env_name" in
    staging)
        cargo_features=(--features staging-env)
        ;;
    production)
        cargo_features=()
        ;;
    *)
        echo "invalid FLIGHTDECK_ENV: $env_name (expected staging or production)" >&2
        exit 2
        ;;
esac

cleanup() {
    rm -f "$ffi_dir/Cargo.lock"
}
trap cleanup EXIT

cp "$repo_root/Cargo.lock" "$ffi_dir/Cargo.lock"

targets=(
    aarch64-apple-darwin
    aarch64-apple-ios
    aarch64-apple-ios-sim
    aarch64-apple-visionos
    aarch64-apple-visionos-sim
)

rustup target add "${targets[@]}"

export IPHONEOS_DEPLOYMENT_TARGET=17.0
export MACOSX_DEPLOYMENT_TARGET=14.0

for triple in "${targets[@]}"; do
    echo "==> Building flightdeck-ffi ($env_name) for $triple"
    cargo build \
        --manifest-path "$ffi_dir/Cargo.toml" \
        --target "$triple" \
        --target-dir "$out_dir" \
        --release \
        ${cargo_features[@]+"${cargo_features[@]}"}
done

rm -rf "$xcf_path"
echo "==> Packaging $xcf_path"
xcodebuild -create-xcframework \
    -library "$out_dir/aarch64-apple-darwin/release/libflightdeck_ffi.a" \
    -library "$out_dir/aarch64-apple-ios/release/libflightdeck_ffi.a" \
    -library "$out_dir/aarch64-apple-ios-sim/release/libflightdeck_ffi.a" \
    -library "$out_dir/aarch64-apple-visionos/release/libflightdeck_ffi.a" \
    -library "$out_dir/aarch64-apple-visionos-sim/release/libflightdeck_ffi.a" \
    -output "$xcf_path"

"$repo_root/flightdeck/scripts/build-ipad-renderer.sh"
echo "==> Ready ($env_name): $xcf_path"
