# Live preview and activity-state validation (experimental)

This branch (`feature/live-preview-and-activity-states`) is stacked on the
YuNet optimization PR. The 20–30 analyzed-FPS baseline was measured **before**
decoupling camera capture; do not assume equivalent FPS until benchmarked.

## Architecture

- A single camera owner drains the device continuously and skips unnecessary
  decoding at lower analysis rates with preview hidden, retaining only the newest `Arc<CapturedFrame>`.
- The model worker selects the newest **unprocessed** sequence number; old
  frames are intentionally skipped rather than queued.
- A separate bounded, one-slot JPEG encoder receives opt-in samples from the
  camera thread no more than every 85 ms (roughly 12 preview samples/s).
- The UI polls the latest preview every 80 ms, separately from the 400 ms
  status polling. The rendered rate will be lower if the camera, JPEG encoder
  or webview cannot keep up.
- The preview overlays are taken from the most recent analyzed frame, with a
  **350 ms freshness limit**. These are approximate overlays on a newer
  camera frame. The UI shows the source detection sequence and time difference.
- If total frame age exceeds 350 ms, live view can have no overlay at all.
  With preview off, choose **Analyzed frames only** to show the image that
  produced the detections. No frame captured before the current permission
  can enter this mode. Its display rate follows the analysis loop.
- Turning preview off drops its retained encoded image and prevents an
  in-flight encoder result from being published by using a generation fence.
  It does **not** stop monitoring or bypass the camera input required by ML.
- Stop and camera errors now **revoke preview opt-in**, rather than keeping
  the toggle armed for the next Start. A new session requires an explicit
  Show camera preview action after monitoring is running.
- No image or raw key material is written to disk or sent to a remote server.

## State semantics

| State | Evidence | Interpretation |
| --- | --- | --- |
| `Unknown` | Missing/ambiguous signals; multiple faces; no recent OS input evidence | Insufficient evidence |
| `Away` | No face detected continuously for >=8 seconds | Possibly away, not proof of absence |
| `Working` | One face and OS input observed within the recent-activity threshold | Possible computer activity, not productivity |
| `Idling` | One face and OS input idle for >=60 seconds | Possible computer idling |

Kernix 0.14 combines previous support with the latest detector score via a
linear temporal filter. The time constant is 300 ms, minimum support 0.55.
These are explicit heuristic weights. A gap over 2 s, multiple faces or invalid
scores reset the filter. Sparse samples cannot confirm continuous absence.
The optional Wayland observer is off by default.

The activity classifier applies separate entry/exit thresholds: `Working`
needs a confirmed face plus input-idle evidence below **0.9 seconds** to
start; once active it persists through brief input gaps until idle reaches
**5 seconds**. That is intentionally asymmetric to suppress flicker caused
by Wayland's 1-second `Idled` notifications. The classifier still moves
to `Unknown` immediately if OS input evidence becomes unavailable, and
to `Idling` at 60 seconds with a confirmed face. A brief loss of face
evidence is separately tolerated for 750 ms.

The `Working` state requires an **actual OS input-idle signal**. On Linux
Wayland, the worker attempts to connect to
`ext-idle-notify-v1` **version 2** and use
`get_input_idle_notification`; this reports only `idled` and `resumed`
transitions and ignores idle inhibitors. It never sees keystrokes, window
titles, pointers or key content. A 1 s idle event allows an approximate
input-idle duration. Monitoring starts after pressing **Start** and the
observer is dropped on Stop, Error or process exit.

If the compositor does not support version 2, or under an unsupported OS,
the input evidence is unavailable; the UI must report this truthfully.
`Working` and `Idling` will not be inferred. The face-only `Away`
heuristic can still operate. The camera does not identify *which* person
is visible, and the system must not claim such identification.

State changes are logged as `event="activity_transition"` with only
previous/current provisional states, face count, provider name and the
elapsed idle duration (if available). No key identities, mouse coordinates,
window titles or pixels appear in those diagnostic events. The event
diagnoses transitions; it does not validate whether an inference about
actual work or physical absence is correct.

## Offloaded build (no Rust compiler on the laptop)

Use the [isolated remote build instructions](remote-build.md) from
the checkout root. The dynamic model must be present at build time for
160/320 px. Run the downloaded executable on the camera host.

```sh
RUST_LOG='warn,attentracker_desktop=info,attent_core=info,attent_camera=info,attent_model=info,attent_activity=info' \
  "$binary" 2>&1 | tee "$HOME/attentracker-live-preview.log"
```

## On-device acceptance checks

1. Enable the system idle option for the input checks. Choose **320×320**, Max, preview **off**, and observe analyzed FPS
   for >=30 s. Compare against the previous 20–21 FPS result.
2. Enable preview for >=30 s and confirm responsive live video with
   overlays that show their age and source sequence. Face boxes are
   approximations, not model-synchronized overlays.
3. Check `event="capture_window"`, `event="preview_window"`,
   `event="frontend_window"` and `event="monitor_window"`.
   Capture FPS, encoded-preview FPS, frontend rendered-image count and
   analyzed FPS are **different measurements**.
4. Hide preview: camera image disappears immediately. Stop monitoring:
   no more capture/idle readings are made after worker shutdown.
5. Start again. Remain out of frame for >=8 s; observe `Away`. Re-enter the frame
   and see `Unknown` or input-derived `Working/Idling`.
6. On Niri, if `input_source` becomes Wayland, test typing/mouse
   activity. Continuous user activity with ~1-second gaps should not
   alternate `Working`/`Unknown` on every idle notification.
   Then leave input untouched for >=60 s while visible.
   The UI should show provisional `Working` and `Idling`
   appropriately. Do not use automated synthetic input.
7. Toggle Stop/Start repeatedly and verify there is only one active stream
   per session and no preview frames from an old session
   reappear.

```sh
python scripts/throughput-report.py "$HOME/attentracker-live-preview.log"
rg 'capture_window|preview_window|frontend_window|monitor_window|ERROR|WARN|input idle' \
  "$HOME/attentracker-live-preview.log" | tail -n 150
```

If the Wayland provider does not connect, record its `attent_activity::idle`
diagnostic message, `echo "$XDG_SESSION_TYPE"`, and
`echo "${WAYLAND_DISPLAY:-unset}"`; do not enable global keyboard
hooks or require elevated access to `/dev/input` as a workaround.
