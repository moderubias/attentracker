# Android

CameraX analyzes the front camera on a single background executor with the latest-frame strategy. ONNX Runtime executes YuNet and optional NanoDet locally. The Rust JNI bridge uses the same tracker as desktop and accepts 20 ms WebRTC VAD frames when the microphone is enabled. Input evidence is app-local. The interface shows live durations and bars. Desktop preview, history and CSV are not part of this foreground-only app.

Build from the repository root on Linux with JDK 17, Gradle 8.11.1, Android SDK 35 and the NDK (`ANDROID_NDK_HOME`).

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android i686-linux-android
python3 scripts/release-models.py
bash scripts/build-android.sh
```

The release APK in `app/android/app/build/outputs/apk/release` is unsigned until the tag workflow aligns and signs it. The signing key is never part of the checkout. Use only a verified release when installing a public build.

## Release certificate

The SHA-256 of the public APK signing certificate is
`990b3baea700f4d91a41cbd5bbabeb259efcc61266098ee9c2b30141d128c929`.
Use `apksigner verify --print-certs Attentracker-Android.apk` to check the signer. Each APK has a separate file hash listed in SHA256SUMS.
