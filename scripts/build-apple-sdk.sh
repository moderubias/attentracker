#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
for t in aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios; do
  cargo build --release --locked -p attent-mobile --target "$t"
done
mkdir -p artifacts sim
lipo -create target/{aarch64-apple-ios-sim,x86_64-apple-ios}/release/libattentracker.a -output sim/libattentracker.a
xcodebuild -create-xcframework \
  -library "$PWD/target/aarch64-apple-ios/release/libattentracker.a" -headers "$PWD/sdk/apple" \
  -library "$PWD/sim/libattentracker.a" -headers "$PWD/sdk/apple" \
  -output "$PWD/Attentracker.xcframework"
xcrun --sdk iphonesimulator swiftc -typecheck -sdk "$(xcrun --sdk iphonesimulator --show-sdk-path)" \
  -target arm64-apple-ios15.0-simulator -I sdk/apple sdk/Session.swift
zip -qr artifacts/Attentracker-Apple-SDK.zip Attentracker.xcframework sdk/{Session.swift,README.md} LICENSE LICENSES NOTICE KIYOSHIMA.json
