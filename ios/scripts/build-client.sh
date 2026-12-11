#!/usr/bin/env bash
# Builds the app's executable (ios/host: nostalRE's client + the in-process server launcher) for iOS.
# Needs the server frameworks first (build-servers.sh <target>).
# Usage: ios/scripts/build-client.sh sim|device [--debug]
# Output: build/cargo/<rust-target>/<profile>/nostalre-ios
set -euo pipefail
source "$(dirname "$0")/common.sh"

target="${1:?usage: build-client.sh sim|device [--debug]}"
case "$target" in
	sim) rust_target=aarch64-apple-ios-sim ;;
	device) rust_target=aarch64-apple-ios ;;
	*) echo "unknown target: $target" >&2; exit 1 ;;
esac
profile=release; args=(--release)
[ "${2:-}" = --debug ] && { profile=debug; args=(); }

export NOSTALRE_SERVER_FRAMEWORKS="$BUILD/servers-$target/frameworks"
[ -d "$NOSTALRE_SERVER_FRAMEWORKS/NostalreMap.framework" ] || { echo "build-servers.sh $target first" >&2; exit 1; }
# bp: NOSTALRE_CARGO_TARGET_DIR gives each target its own dir (building sim and device at
# once; one shared dir would serialise them on cargo's lock)
export CARGO_TARGET_DIR="${NOSTALRE_CARGO_TARGET_DIR:-$BUILD/cargo}"
export IPHONEOS_DEPLOYMENT_TARGET="$IOS_MIN"
# C built by the cc crate for the app (not for build scripts): Lua's os.execute without system() (header comment)
export TARGET_CFLAGS="-include $IOS_DIR/host/compat/ios_c_compat.h"

cd "$IOS_DIR/host"
rustc --version
cargo --version
cargo build --target "$rust_target" "${args[@]}"
exe="$CARGO_TARGET_DIR/$rust_target/$profile/nostalre-ios"
ls -la "$exe"
otool -L "$exe"
echo "Built: $exe"
