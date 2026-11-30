#!/usr/bin/env bash
# Build a standalone Android consumer and check the native libraries it ships.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
KOTLIN="$ROOT/bindings/kotlin"
ABI="arm64-v8a"
RUST_LIBRARY="libeasydoge_km_ffi.so"
DISPATCH_LIBRARY="libjnidispatch.so"

if [[ ! -f "$KOTLIN/easydoge-km/src/main/jniLibs/$ABI/$RUST_LIBRARY" ]]; then
  echo "Missing Android Rust library for $ABI. Run ./scripts/build-android-native-libs.sh first." >&2
  exit 1
fi

(cd "$KOTLIN" && ./gradlew :android-consumer-fixture:assembleDebug "$@")
APK="$KOTLIN/android-consumer-fixture/build/outputs/apk/debug/android-consumer-fixture-debug.apk"
entries="$(unzip -Z1 "$APK")"

for library in "$RUST_LIBRARY" "$DISPATCH_LIBRARY"; do
  if ! grep -Fxq "lib/$ABI/$library" <<<"$entries"; then
    echo "Missing lib/$ABI/$library in $APK" >&2
    exit 1
  fi
done

echo "Standalone Android APK contains both native libraries for $ABI."
