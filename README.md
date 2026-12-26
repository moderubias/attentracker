# Attentracker

Local-first desktop activity observation prototype in Rust.

**Current functionality:** single-owner background camera capture (Nokhwa),
YuNet detection through Tract, last-frame-only inference, opt-in live local
preview with approximate recent face bounding boxes/landmarks, numerical
latency telemetry, and conservative, provisional activity states in
Tauri 2 + Svelte. On compatible Wayland compositors (ext-idle-notify-v1
version 2), input-idle *transitions*, not input contents, contribute
additional evidence during a monitoring session.

The desktop includes English and Russian UI, a local session summary,
optional aggregate history (100 entries, 30 days), CSV export, tray
controls, and start/stop from any view. Kernix 0.14 filters temporal
evidence using explicit weights. There is no trained productivity,
identity, phone, gaze, audio or conversation classifier. Packaging
and cross-platform input observers remain future work.

## Architecture

- `crates/attent-camera`: RGB capture, metadata, letterbox preprocessing.
- `crates/attent-model`: ONNX inference and YuNet postprocessing.
- `crates/attent-core`: model/capture workers, one-slot latest-frame buffer,
  opt-in asynchronous preview, numerical observation snapshots, lifecycle.
- `crates/attent-activity`: temporal classifier and optional Wayland
  input-idle transition observer (Linux); unsupported platforms remain Unknown.
- `crates/attent-bin`: one-frame diagnostic command.
- `app/desktop`: optional Tauri 2 desktop prototype (separate Cargo workspace).

## Throughput experiments

Measured in the original sequential pipeline on the reference i3 laptop:
about **20.9 analyzed FPS at 320px** and **29.5 FPS at 160px** (release,
preview disabled). Those figures are baselines, not guarantees for the new
concurrent camera implementation; it requires a fresh on-device benchmark.
See [performance.md](docs/performance.md) and
[live-preview-activity.md](docs/live-preview-activity.md).

## Run

```sh
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo run -p attent-bin -- --list
# Select an available device, e.g. index 0
cargo run -p attent-bin -- --camera 0 --side 640
```

For the graphical window on Linux, install Tauri 2 system dependencies
(including WebKitGTK 4.1). Then:

```sh
bash scripts/fetch-yunet-dynamic.sh
cd app/desktop
pnpm install
pnpm tauri dev
```

Desktop installers are not yet available. Desktop builds embed
checksum-verified YuNet weights. Fetch the dynamic
model before building for 160/320 px. A checkout with only the fixed
model offers 640 px. ATTENT_MODEL_PATH explicitly overrides the embedded
model for all sizes. A production Tauri binary can be compiled on another Linux machine with
`cargo build --release --features tauri/custom-protocol`; see
[remote-build.md](docs/remote-build.md).

Camera indices can change. Select the device by name or enter its index.
The default target sampling period is 250 ms.

## Privacy and interpretation

Camera and optional Wayland input-idle monitoring begin only when the
user presses Start. Without preview, the UI receives only numerical data.
When explicitly enabled, fresh camera images are encoded in memory for the
**local** WebView. Face overlays are based on the most recent completed ML
observation and can be slightly older than the displayed image; the UI
labels their age. Disabling preview clears its image buffer; no image
uploads, remote telemetry or video files are implemented.

A face in view is **not** proof of work or productivity. The provisional
`Away` state means only that no face has been detected for eight seconds;
it is not proof of physical absence. `Working` means recent verified OS
input with one visible face, not task relevance or identity. Without input
evidence, `Working` and `Idling` cannot be assigned. Camera errors give
`Unknown`; input content and audio are never recorded.

This is early-stage software, not a security guarantee. Review camera
permissions, platform behavior and dependencies before use.

## Model and licensing

Project source is licensed under `MIT OR Apache-2.0`.
Bundled/third-party model weights and dependencies retain their own
licenses. Verify the specific YuNet model attribution and redistribution
terms before distributing packaged binaries.

Optional NanoDet-Plus and Silero VAD weights may be downloaded separately
with `bash scripts/fetch-optional-models.sh all`. They are **not loaded or
integrated** in the running application. See [experimental model notes](models/EXPERIMENTAL.md)
for provenance, integrity limitations, and integration requirements.

## Verification

The camera preprocessing and YuNet postprocessing have unit tests,
and the optional integration test runs single-face, mirrored-pair and blank-frame checks.
Run `bash scripts/test-recognition.sh` after fetching dynamic YuNet.
It downloads the pinned [NASA astronaut photograph from scikit-image](https://scikit-image.org/docs/stable/api/skimage.data.html#skimage.data.astronaut) to a temporary file.
The revised preview and timing instrumentation still require desktop
integration tests on the target machine.
