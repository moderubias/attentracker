# Build an activity tracker

Use **attent-activity** to classify numeric observations. Use **attent-core** for the native camera pipeline, including optional local microphone and OS input adapters. The Android app and Apple SDK use the same Rust state machine.

## Rust

Add this dependency to an edition 2024 crate with a current stable Rust compiler.

```toml
[dependencies]
attent-activity = { git = "https://github.com/moderubias/attentracker", tag = "v0.2.0" }
```

```rust
use attent_activity::{ActivityState, Observation, Tracker};

fn main() -> Result<(), &'static str> {
    let mut session = Tracker::new();
    let sample = Observation {
        faces: Some(1),
        face_score: Some(0.94),
        idle_ms: Some(40),
        ..Default::default()
    };
    session.observe(0, sample)?;
    assert_eq!(session.observe(500, sample)?, ActivityState::ActiveWorking);
    let elapsed = session.totals_at(1500)?;
    assert_eq!(elapsed.work_ms(), 1000);
    assert_eq!(elapsed.elapsed_ms(), 1500);
    Ok(())
}
```

Run `cargo run -p attent-activity --example session` from the repository root for a complete [simulation](../crates/attent-activity/examples/session.rs). The downloadable Rust SDK includes a Cargo archive and generated API documentation. Extract the inner `.crate` as a gzip tarball, then use a local Cargo path dependency for that directory.

### Input contract

- One tracker per session. Timestamps are nondecreasing **milliseconds from session start**, e.g. `start.elapsed().as_millis() as u64`. A backwards timestamp returns an error and does not change totals.
- `faces` is the number of detected faces. Zero is an observed empty frame. None is missing camera evidence. For one face supply a finite `face_score` in 0–1.
- `idle_ms` is time since last input. Use None when unavailable. Never substitute a continuous stream of zeros for an unsupported source.
- `nearby_phone` is a COCO cell phone detection score **after** spatial filtering relative to the person. A distant object must not count. `speech` is a local voice activity decision, not a speaker label.
- Set `reading` only with user permission and supporting face geometry. It can count passive screen viewing as estimated work even without keyboard input. It cannot measure gaze or concentration.
- `totals_at` is a snapshot. Each sample closes the previous interval. At most two seconds of a gap accrue to the old state. Remaining time is Unknown. `reset` starts a new session. Work equals ActiveWorking plus Working. Do not double-count face presence or input availability.
- `ActivityState::ALL` defines the ABI order. Priority is group, sustained nearby phone, sustained speech, recent input, reading, then the conservative temporal rules. Invalid or missing evidence stays unknown.

### Desktop pipeline

Use `attent-core` from the same Git tag. Enumerate `attent_camera::AttentCamera::devices()` before selecting a camera. Call `Monitor::start(MonitorConfig { ... })` with an explicitly chosen model file or an embedded byte slice. The settings include `input_enabled`, `reading_enabled`, `microphone_enabled` and an optional `phone_model`. A successful call starts a worker. Poll `snapshot()` until Running or Error. Read `snapshot.session.state_ms` for durations. Preview requires a separate `set_preview_mode(true, analyzed_only)` call and expires if no preview is requested for three seconds. Call `stop()` and wait for Stopped or Error before starting again. See [the Tauri bindings](../app/desktop/src-tauri/src/main.rs) and [monitor](../crates/attent-core/src/monitor.rs).

## iPhone and iPad developers

There is no iPhone app. Download **Attentracker-Apple-SDK.zip** from [Releases](https://github.com/moderubias/attentracker/releases/latest). Add the static `Attentracker.xcframework` to Xcode with **Do Not Embed**, link CoreGraphics, and add [Session.swift](Session.swift) to your app target. The framework contains arm64 device and arm64/x86_64 simulator slices. The header [Attentracker.h](apple/Attentracker.h) is also usable from C and Objective-C.

```swift
let session = Session()
let first = session.observe(ms: 0, faces: 1, confidence: 0.94, idleMs: 40)
let active = session.observe(ms: 500, faces: 1, confidence: 0.94, idleMs: 40)
let milliseconds = session.durationMs(state: active, at: 1500)
```

Use `ProcessInfo.processInfo.systemUptime` relative to session start. Errors return -1. C callers must release handles with `at_destroy`. Supply observations from your own permission-controlled adapters such as AVFoundation or Vision. The SDK opens no sensors and grants no system-wide input access. Use per-app interaction signals or mark idle unavailable. Add the relevant usage descriptions to the host app, stop capture on backgrounding, and tell users what is being observed.

| ABI | State | ABI | State |
|---:|---|---:|---|
| 0 | Unknown | 4 | MultipleFacesPresent |
| 1 | ActiveWorking | 5 | PossibleConversation |
| 2 | Working | 6 | Idling |
| 3 | PossiblePhoneUse | 7 | Away |
