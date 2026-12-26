#!/usr/bin/env bash
# Build the four native libraries before Gradle packages the canonical APK.
set -euo pipefail
cd "$(dirname "$0")/.."
ndk=${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME to the Android NDK directory}
bin="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
for mapping in aarch64-linux-android:arm64-v8a armv7-linux-androideabi:armeabi-v7a x86_64-linux-android:x86_64 i686-linux-android:x86; do
  target=${mapping%:*}
  abi=${mapping#*:}
  compiler="${target/armv7-/armv7a-}26-clang"
  env "CC_${target//-/_}=$bin/$compiler" "AR_${target//-/_}=$bin/llvm-ar" \
      "CARGO_TARGET_$(tr 'a-z-' 'A-Z_' <<<"$target")_LINKER=$bin/$compiler" \
      RUSTFLAGS="-Clink-arg=-Wl,-z,max-page-size=16384" \
      cargo build --locked --release --target "$target" -p attent-mobile
  dest="app/android/app/src/main/jniLibs/$abi"
  mkdir -p "$dest"
  cp "target/$target/release/libattentracker.so" "$dest/"
done
gradle --no-daemon -p app/android :app:assembleRelease
