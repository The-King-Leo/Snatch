#!/usr/bin/env bash
set -e

cd "$(dirname "$0")/../snatch-core"

echo "🦀 Building snatch-core for Android (arm64-v8a & armeabi-v7a)..."
cargo ndk -t arm64-v8a -t armeabi-v7a \
  -o ../android-app/app/src/main/jniLibs \
  build --release

echo "🔗 Generating Kotlin UniFFI bindings..."
cargo run --bin uniffi-bindgen generate \
  --library ../android-app/app/src/main/jniLibs/arm64-v8a/libsnatch_core.so \
  --language kotlin \
  --out-dir ../android-app/app/src/main/java

echo "✅ Done! .so libs and Kotlin bindings are wired into android-app!"