#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ANDROID_DIR="$ROOT_DIR/kumo-android"
MODE="${1:-debug}"
RUST_FEATURES="${KUMO_RUST_FEATURES:-gguf-vulkan}"

run_in_nix() {
  nix develop "$ANDROID_DIR" --command bash -ec "$1"
}

echo "==> 1/3 Running kumo-core host unit tests..."
run_in_nix "cargo test --manifest-path '$ANDROID_DIR/rust/Cargo.toml'"

echo "==> 2/3 Cross-compiling libkumo_core.so (arm64-v8a, features: $RUST_FEATURES)..."
run_in_nix "
  cd '$ANDROID_DIR/rust'
  cargo ndk -t arm64-v8a -P 28 -o ../app/src/main/jniLibs build --release --features '$RUST_FEATURES'
  install -m 0644 \"\$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/sysroot/usr/lib/aarch64-linux-android/libc++_shared.so\" ../app/src/main/jniLibs/arm64-v8a/libc++_shared.so
"

echo "==> 3/3 Building Android APK ($MODE)..."
if [ "$MODE" = "release" ]; then
  run_in_nix "cd '$ANDROID_DIR' && gradle assembleRelease"
  echo "APK ready: $ANDROID_DIR/app/build/outputs/apk/release/"
else
  run_in_nix "cd '$ANDROID_DIR' && gradle testDebugUnitTest assembleDebug"
  echo "APK ready: $ANDROID_DIR/app/build/outputs/apk/debug/app-debug.apk"
fi
