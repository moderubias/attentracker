# Attentracker / Observation Studio

Tauri 2 + Svelte 5, powered by `attent-core` (Rust). This is a
**diagnostic prototype**: it detects faces and measures the capture,
preprocessing, inference and postprocessing pipeline. It does **not**
infer productivity, attention, user identity, or phone use.

## Run

```sh
cd app/desktop
bash ../../scripts/fetch-yunet-dynamic.sh
pnpm install
pnpm tauri dev
```

Prerequisites: Rust, pnpm, and Tauri 2 platform libraries (WebKitGTK
4.1 on Linux, WebView2 on Windows). The binary embeds verified YuNet models. Without dynamic weights, only
640 px is available. ATTENT_MODEL_PATH overrides the built-in models.
Packaging remains disabled.

The Rust build script converts `assets/icons/icon.jpg` to an RGBA PNG
before the Tauri context is generated. The resulting PNG is ignored in Git.

## Using the diagnostics

1. Choose a camera, then choose 1/s, 4/s or Max. Other sampling periods
   (0–60000 ms) and input sizes are available under Analysis settings.
2. Enable the optional Wayland idle signal if desired. Press Start monitoring.
3. Show camera preview is opt-in. The frame number identifies the live
   image. The overlay has its own source frame and time difference, capped at
   350 ms when queued. On slow systems, select **Analyzed frames only**
   before enabling preview. This sends the exact image processed by YuNet
   together with its own boxes, at the analysis rate. Leaving Observation or
   hiding the window revokes preview.
4. Stop releases the camera. Pause closes the segment, and Resume starts a
   fresh one without showing old frames. Enabling tray controls is optional.
   Minimize for background use. Closing the window ends monitoring.
5. The local summary separates presence, absence, groups and gaps. Time
   with a usable idle signal overlaps these categories. Settings can
   enable storage of future summaries, delete them or export a numeric
   CSV to Downloads. The file uses Unix milliseconds in UTC. Disabling
   history after confirmation clears local summaries, leaving exports intact.

**Privacy:** without preview, the UI receives only numerical observations.
With preview enabled, in-memory JPEG images are passed to the *local
Tauri WebView only*. No image file is written by the application and no
network upload or remote telemetry is implemented. Users can nevertheless
take screenshots; consider other people in the camera's field of view.

The UI ships Manrope and the Kiyoro SVG mark locally. The mark is the original kiyo.ro asset mark-d4acd8dbab67.svg.

## Diagnostic logging

For reproducible Arch Linux commands, the new UI/IPC watchdog, per-stage fields, and privacy guidance, see [the diagnostics runbook](../../docs/diagnostics.md).


All logs are written by the Rust backend to the terminal running Tauri.
The default logging level reports startup/shutdown, camera negotiation,
preview permission changes, failures, and one performance window approximately
every 5 seconds. Logs can include device names and paths in errors. Do not share raw logs without review.

For a **shareable verbose trace** on Linux, run from `app/desktop`:

```sh
RUST_LOG='warn,attentracker_desktop=info,attent_core=debug,attent_camera=trace,attent_model=trace' \
  pnpm tauri dev 2>&1 | tee "$HOME/attentracker-dai10.log"
```

`attent_core::pipeline` DEBUG entries report one observation per line.
`attent_core::telemetry` INFO entries summarize each ~5-second window:
effective FPS, mean/p50/p95/max inference time, camera/decode/preview
overhead, requested sleep, and any otherwise unaccounted scheduler gap.
`attent_model::inference` TRACE distinguishes tensor creation, actual
Tract execution, and output copies. `attent_camera::capture` TRACE
reports image resolution and capture/decode durations.

To compare scheduling fairly: use the same camera, lighting and preview
setting; run 4/s for at least 30 seconds, stop, then Max
for 30 seconds. Repeat once. Window-to-window variation matters more than
a single instantaneous FPS number. Switch the camera preview OFF for
the first comparison, then ON for a second pair of trials.

**Before sharing the log:** inspect it for filesystem paths, camera device
identifiers, process/environment details and any incidental diagnostic
messages from dependencies. The app never intentionally logs raw camera
pixels or preview payloads, but other tools may print additional output.
There is no automatic upload.

## Performance interpretation

Analysis time includes tensor preparation, inference, postprocessing
and activity classification. Camera acquisition and decode run in parallel.
The independent preview worker reports encoding in preview_window.
The profiler shows up to 4096 latency samples over 30 seconds.

The Tauri development workspace enables `opt-level = 2` only for
selected CV and Tract crates, not the entire GTK/Tauri dependency tree.
This makes runtime measurements more representative than Rust's fully
unoptimized defaults, at the cost of extra compilation and disk usage.
Use the profiler to compare before and after results, rather than assume
a particular speedup. At 0ms, the sequential worker runs continuously; observed
FPS is bounded by the entire model-processing pass and may raise CPU usage.

The Tauri subproject is a separate Cargo workspace. Check it separately:

```sh
cd app/desktop/src-tauri
cargo check
```

For the core workspace from the repository root:

```sh
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
```
