<div align="center">
  <img src="app/desktop/src/assets/kiyoro.svg" width="56" alt="Kiyoro">
  <h1>Attentracker</h1>
  <p><strong>A local activity timeline for study and work.</strong></p>
  <p>See when you were typing, reading, away or possibly distracted. Keep the underlying images and audio on your device.</p>

  [![Checks](https://github.com/moderubias/attentracker/actions/workflows/check.yml/badge.svg)](https://github.com/moderubias/attentracker/actions/workflows/check.yml)
  [![Release](https://img.shields.io/github/v/release/moderubias/attentracker?color=087d72)](https://github.com/moderubias/attentracker/releases/latest)
  [![Rust](https://img.shields.io/badge/Rust-2024-202c29)](https://www.rust-lang.org/)
  [![Kiyoshima Open](https://img.shields.io/badge/Kiyoshima-Open-087d72)](KIYOSHIMA.json)

  **[Download](https://github.com/moderubias/attentracker/releases/latest) · [На русском](README.ru.md) · [Rust & iOS SDK](sdk/README.md) · [Join testing](https://t.me/moderubias)**
</div>

## Скачать приложение · Download

| Устройство | Готовый файл |
| --- | --- |
| **Windows 10 / 11** · большинство компьютеров | [Скачать для Windows · ZIP](https://github.com/moderubias/attentracker/releases/latest/download/Attentracker-windows-x86_64.zip) |
| **Ubuntu 24.04** · Intel и AMD | [Установить для Linux · DEB](https://github.com/moderubias/attentracker/releases/latest/download/Attentracker-linux-x86_64.deb) |
| **Android 8+** | [Скачать для Android · APK](https://github.com/moderubias/attentracker/releases/latest/download/Attentracker-Android.apk) |
| **Mac** | [Apple Silicon](https://github.com/moderubias/attentracker/releases/latest/download/Attentracker-macos-arm64.zip) · [Intel](https://github.com/moderubias/attentracker/releases/latest/download/Attentracker-macos-x86_64.zip) |
| **ARM64 и другие варианты Linux** | [Windows ARM64](https://github.com/moderubias/attentracker/releases/latest/download/Attentracker-windows-arm64.zip) · [Linux ARM64](https://github.com/moderubias/attentracker/releases/latest/download/Attentracker-linux-arm64.deb) · [Все файлы](https://github.com/moderubias/attentracker/releases/latest) |

**Для тестировщиков.** Нажмите ссылку для своей системы. На Windows распакуйте весь ZIP и откройте **Attentracker.exe**. На Ubuntu откройте DEB через установщик приложений. Ни Git, ни Rust устанавливать не нужно.

Выберите камеру, включите «Учитывать простой системы» для активной работы или «Считать чтение у экрана работой» для чтения. Нажмите **Начать наблюдение**, затем **Активность**. Телефон и микрофон включаются отдельно. Для смены языка откройте **Settings → Language → Русский**.

[Подробная инструкция и обратная связь](README.ru.md) · [Написать тестировщикам](https://t.me/moderubias)

![Activity timeline with eight state totals, time-range controls and a local CSV export](docs/screenshots/timeline.png)

*Desktop interface with simulated observations. The estimated work total combines active input and quieter work periods.*

## Start a session

1. Select your camera. Enable only the signals you want to use.
2. Choose **Start monitoring**. Live preview is off by default. To inspect exact detections on slower hardware, select **Analyzed frames only** before showing the preview.
3. Open **Activity** to inspect the last 5, 15, 30 or 60 minutes. Hover over an interval or focus it with the keyboard. Select a state to highlight it.
4. **Stop** releases the sensors. The summary remains visible. Enable local history before your next session if you want to keep summaries.

The desktop timeline shows sampled observations. The Rust session clock accounts for all elapsed time, including unknown intervals. An input source being available and a face being visible can overlap. They are never added together to calculate work time.

## What the timer counts

| State | Evidence |
| --- | --- |
| `ActiveWorking` | One confirmed face and recent input, up to 900 ms old. |
| `Working` | A short pause after active input, or at least three seconds of roughly frontal face geometry with reading mode enabled. |
| `PossiblePhoneUse` | A persistent phone detection near one face. Small or distant phones are easily missed. |
| `MultipleFacesPresent` | More than one face. Individual attribution stops. |
| `PossibleConversation` | Sustained speech with one face visible. Requires microphone opt-in. Media playback can also trigger it. |
| `Idling` | A visible face with at least one minute of input inactivity, unless another enabled signal takes priority. |
| `Away` | No face detected for at least eight seconds of sufficiently frequent observations. |
| `Unknown` | Startup, missing signals, unreliable detections or gaps. |

**These are estimates.** A face detector cannot know what you are thinking. A visible phone may be unused. Speech detection cannot identify a speaker. Use the timeline for personal reflection. See [signal rules and limitations](docs/session-insights.md).

## Downloads

| Target | Package | Notes |
| --- | --- | --- |
| Windows 10 and 11 | ZIP · x86-64 / ARM64 | Extract and run `Attentracker.exe`. Requires WebView2. |
| Linux | DEB or tar.gz · x86-64 / ARM64 | Built on Ubuntu 24.04. Needs WebKitGTK 4.1, GTK 3, ALSA and camera access. |
| macOS | ZIP · Apple Silicon / Intel | Contains an ad hoc signed app. No Apple notarization. |
| Android 8+ | Signed universal APK | Front camera, on-device analysis, per-state timers. Only monitors while visible. |
| Rust | SDK archive | Source crate, example and local API reference. |
| iOS developers | XCFramework | C interface and Swift wrapper for device and simulator. No iPhone application. |

Downloads are provided through [GitHub Releases](https://github.com/moderubias/attentracker/releases). Compare the file digest with `SHA256SUMS`. The project is in public testing. Windows builds have no Authenticode signature.

<details>
<summary><strong>Desktop controls</strong></summary>

![Desktop setup and sensor controls](docs/screenshots/dashboard.png)

The **Profiler** separates inference latency from acquisition and JPEG encoding. The camera and preview use independent workers. You can keep analysis running without requesting images in the UI.

</details>

## Privacy by default

- No account, video upload or remote telemetry. Desktop frames and transient microphone samples stay in memory.
- The camera starts on your command. System idle, phone analysis, microphone and reading mode are separate options. No keystroke contents, window titles, transcripts or face identities are collected.
- Closing the desktop window ends capture. Hiding preview alone leaves analysis running. Android stops on pause and observes touches only inside the app.
- Desktop history is off by default. If enabled, up to 100 summaries are stored locally. Records older than 30 days are removed on launch. Exported CSV files remain under your control. Device names and paths can appear in diagnostic logs.
- Get permission from people who may be in view or audible. Do not share private recordings or raw logs when [reporting a problem](https://github.com/moderubias/attentracker/issues/new).

## Build with Rust

The [developer guide](sdk/README.md) includes an executable example, signal units, the session clock and the Apple API. Numeric input lets you bring your own detectors.

```toml
[dependencies]
attent-activity = { git = "https://github.com/moderubias/attentracker", tag = "v0.2.0" }
```

```rust
use attent_activity::{ActivityState, Observation, Tracker};

fn main() -> Result<(), &'static str> {
    let mut tracker = Tracker::new();
    let sample = Observation {
        faces: Some(1), face_score: Some(0.94), idle_ms: Some(40),
        ..Default::default()
    };
    tracker.observe(0, sample)?;
    assert_eq!(tracker.observe(500, sample)?, ActivityState::ActiveWorking);
    println!("Estimated work: {} ms", tracker.totals_at(1500)?.work_ms());
    Ok(())
}
```

| Layer | Implementation |
| --- | --- |
| Camera | Nokhwa, bounded V4L2 reads on Linux, CameraX on Android |
| Vision | YuNet faces and landmarks, NanoDet-Plus phone proposals, Tract on desktop, ONNX Runtime on Android |
| Activity | [Kernix 0.14](https://github.com/moderubias/kernix) temporal filtering with explicit weights and conservative rules, WebRTC VAD |
| UI | Tauri 2 and Svelte 5 on desktop, native Android with a shared Rust engine |
| Input | Windows last-input time, macOS CoreGraphics, Linux X11 or supported Wayland idle protocol |

### From source

Install stable Rust, Python 3, Node 24, pnpm 12 and [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). Linux also requires libclang, V4L2 and ALSA development packages. From the repository root:

```sh
python3 scripts/release-models.py
cargo run -p attent-activity --example session
cargo test --locked --workspace
pnpm --dir app/desktop install --frozen-lockfile
pnpm --dir app/desktop tauri dev
```

The build-time downloader checks model hashes. The application does not fetch models at runtime. See [desktop](app/desktop/README.md), [Android](app/android/README.md), [model provenance](models/EXPERIMENTAL.md) and [CI/CD](.github/workflows/release.yml).

## Help us test

Developed by the **[Kiyoro team](https://kiyo.ro)** in collaboration with [StudyProcessYuki](https://t.me/StudyProcessYuki) and the study group community. We particularly welcome Windows 10/11 and Linux testers. Please include your OS, camera type, enabled signals, expected state and observed result. Contact [@moderubias](https://t.me/moderubias) or [open an issue](https://github.com/moderubias/attentracker/issues).

The project uses AI-assisted development. Generated code is reviewed and tested. Reproducible reports and contributions are welcome.

## License

**[Kiyoshima Open](KIYOSHIMA.json)** · [MIT](LICENSES/MIT.txt) **or** [Apache-2.0](LICENSES/Apache-2.0.txt), at your option. The [license declaration](LICENSE) and component texts control. See [NOTICE](NOTICE) and [third-party licenses](LICENSES/third-party) for models, fonts and other bundled components.
