#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use attent_core::{FramePreview, Monitor, MonitorConfig, MonitorPhase, MonitorSnapshot};
use tauri::{Manager, State};
use tracing::{error, info, trace, warn};
use tracing_subscriber::EnvFilter;

const STALL_THRESHOLD: Duration = Duration::from_secs(5);
static EXPECTED_INTERVAL_MS: AtomicU64 = AtomicU64::new(250);
struct StatusWatchdog {
    frames: u64,
    last_progress: Instant,
    last_warning: Option<Instant>,
}
static STATUS_WATCHDOG: Mutex<Option<StatusWatchdog>> = Mutex::new(None);

fn check_status_progress(snapshot: &MonitorSnapshot) {
    let Ok(mut guard) = STATUS_WATCHDOG.lock() else {
        return;
    };
    if snapshot.phase != MonitorPhase::Running {
        *guard = None;
        return;
    }
    let expected_interval_ms = EXPECTED_INTERVAL_MS.load(Ordering::Relaxed);
    let adaptive_threshold = STALL_THRESHOLD.max(Duration::from_millis(
        expected_interval_ms.saturating_mul(3),
    ));
    match guard.as_mut() {
        Some(previous) if previous.frames == snapshot.frames_analyzed => {
            if previous.last_progress.elapsed() >= adaptive_threshold
                && previous
                    .last_warning
                    .is_none_or(|t| t.elapsed() >= STALL_THRESHOLD)
            {
                previous.last_warning = Some(Instant::now());
                warn!(
                    target: "attentracker_desktop::watchdog",
                    frames_analyzed = snapshot.frames_analyzed,
                    no_progress_ms = previous.last_progress.elapsed().as_secs_f64() * 1000.0,
                    target_interval_ms = expected_interval_ms,
                    stall_threshold_ms = adaptive_threshold.as_millis() as u64,
                    "monitor reports running but has not published a new observation"
                );
            }
        }
        _ => {
            *guard = Some(StatusWatchdog {
                frames: snapshot.frames_analyzed,
                last_progress: Instant::now(),
                last_warning: None,
            });
        }
    }
}

/// Aggregate-only frontend metrics. Never contains images, pixels or camera payloads.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct FrontendWindow {
    polls: u32,
    busy_skips: u32,
    poll_errors: u32,
    preview_requests: u32,
    preview_updates: u32,
    preview_no_change: u32,
    preview_errors: u32,
    rendered_images: u32,
    status_latency_sum_ms: f64,
    status_latency_max_ms: f64,
    preview_latency_sum_ms: f64,
    preview_latency_max_ms: f64,
    preview_payload_chars: u64,
    last_received_sequence: u64,
    last_rendered_sequence: u64,
    preview_enabled: bool,
    phase: String,
}

#[tauri::command]
fn report_frontend_telemetry(report: FrontendWindow) {
    info!(
        target: "attentracker_desktop::frontend",
        event = "frontend_window",
        phase = %report.phase,
        preview_enabled = report.preview_enabled,
        polls = report.polls,
        busy_skips = report.busy_skips,
        poll_errors = report.poll_errors,
        preview_requests = report.preview_requests,
        preview_updates = report.preview_updates,
        preview_no_change = report.preview_no_change,
        preview_errors = report.preview_errors,
        rendered_images = report.rendered_images,
        status_ipc_avg_ms = report.status_latency_sum_ms / f64::from(report.polls.max(1)),
        status_ipc_max_ms = report.status_latency_max_ms,
        preview_ipc_avg_ms = report.preview_latency_sum_ms / f64::from(report.preview_requests.max(1)),
        preview_ipc_max_ms = report.preview_latency_max_ms,
        preview_payload_chars = report.preview_payload_chars,
        last_received_sequence = report.last_received_sequence,
        last_rendered_sequence = report.last_rendered_sequence,
        "frontend polling, image rendering and Tauri IPC summary"
    );
}

#[tauri::command]
fn monitor_status(monitor: State<'_, Monitor>) -> MonitorSnapshot {
    let snapshot = monitor.snapshot();
    check_status_progress(&snapshot);
    trace!(
        target: "attentracker_desktop::ipc",
        phase = ?snapshot.phase,
        frames_analyzed = snapshot.frames_analyzed,
        "monitor status requested"
    );
    snapshot
}

const PHONE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/nanodet.onnx"));
#[tauri::command]
fn phone_available() -> bool {
    !PHONE.is_empty()
}

#[tauri::command]
fn open_kiyoro() -> Result<(), String> {
    // Never pass arbitrary renderer-provided URLs to a shell.
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = std::process::Command::new("rundll32.exe");
        c.arg("url.dll,FileProtocolHandler");
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(target_os = "linux")]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg("https://kiyo.ro")
        .spawn()
        .map(|mut child| {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        })
        .map_err(|e| e.to_string())
}

const FIXED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/yunet.onnx"));
const DYNAMIC: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/yunet-dynamic.onnx"));

fn select_model(
    side: u32,
    custom: Option<PathBuf>,
) -> Result<(PathBuf, Option<&'static [u8]>), String> {
    if !matches!(side, 160 | 320 | 640) {
        return Err("Unsupported YuNet input".into());
    }
    if let Some(path) = custom {
        if !path.is_file() {
            return Err("YuNet: ATTENT_MODEL_PATH is not a file".into());
        }
        return Ok((path, None));
    }
    if side == 640 {
        return Ok(("embedded/yunet.onnx".into(), Some(FIXED)));
    }
    if DYNAMIC.is_empty() {
        return Err("YuNet: this build supports 640 px only".into());
    }
    Ok(("embedded/yunet-dynamic.onnx".into(), Some(DYNAMIC)))
}

#[tauri::command]
fn model_sizes() -> Vec<u32> {
    if DYNAMIC.is_empty() && std::env::var_os("ATTENT_MODEL_PATH").is_none() {
        vec![640]
    } else {
        vec![160, 320, 640]
    }
}

#[tauri::command]
async fn camera_devices() -> Result<Vec<(u32, String)>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let devices = attent_camera::AttentCamera::devices().map_err(|e| e.to_string())?;
        Ok(devices
            .into_iter()
            .filter_map(|d| Some((d.index().as_index().ok()?, d.human_name())))
            .collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn start_monitor(
    camera_index: u32,
    interval_ms: u64,
    model_input_side: u32,
    input_enabled: bool,
    microphone_enabled: bool,
    phone_enabled: bool,
    reading_enabled: bool,
    camera_name: Option<String>,
    monitor: State<'_, Monitor>,
) -> Result<(), String> {
    if phone_enabled && !phone_available() {
        return Err("NanoDet model unavailable".into());
    }
    let (model_path, embedded_model) = select_model(
        model_input_side,
        std::env::var_os("ATTENT_MODEL_PATH").map(PathBuf::from),
    )?;
    info!(
        target: "attentracker_desktop::ipc",
        model_input_side,
        embedded = embedded_model.is_some(),
        "selected ONNX model"
    );
    info!(
        target: "attentracker_desktop::ipc",
        camera_index,
        interval_ms,
        model_input_side,
        "Start monitoring clicked"
    );
    match monitor.start(MonitorConfig {
        camera_index,
        sample_interval: Duration::from_millis(interval_ms),
        model_input_side,
        model_path,
        embedded_model,
        input_enabled,
        microphone_enabled,
        reading_enabled,
        phone_model: phone_enabled.then_some(PHONE),
        camera_name,
    }) {
        Ok(()) => {
            EXPECTED_INTERVAL_MS.store(interval_ms, Ordering::Relaxed);
            Ok(())
        }
        Err(err) => {
            error!(target: "attentracker_desktop::ipc", error = %err, "start command failed");
            Err(err.to_string())
        }
    }
}

#[tauri::command]
fn stop_monitor(monitor: State<'_, Monitor>) -> Result<(), String> {
    info!(target: "attentracker_desktop::ipc", "Stop monitoring clicked");
    monitor.stop().map_err(|err| {
        error!(target: "attentracker_desktop::ipc", error = %err, "stop command failed");
        err.to_string()
    })
}

/// Camera images leave the Rust worker only after an explicit UI opt-in.
#[tauri::command]
fn set_preview_enabled(enabled: bool, analyzed: Option<bool>, monitor: State<'_, Monitor>) {
    monitor.set_preview_mode(enabled, analyzed.unwrap_or(false));
}

#[tauri::command]
fn monitor_preview(after_sequence: u64, monitor: State<'_, Monitor>) -> Option<FramePreview> {
    let image = monitor.preview(after_sequence);
    trace!(
        target: "attentracker_desktop::ipc",
        after_sequence,
        returned_preview = image.is_some(),
        "preview polled"
    );
    if let Some(ref frame) = image {
        trace!(
            target: "attentracker_desktop::ipc",
            sequence = frame.sequence,
            payload_bytes = frame.data_url.len(),
            "preview returned to local UI"
        );
    }
    image
}

#[tauri::command]
fn set_tray(app: tauri::AppHandle, enabled: bool, russian: bool) -> Result<(), String> {
    const ID: &str = "attentracker";
    if !enabled {
        app.remove_tray_by_id(ID);
        return Ok(());
    }
    if app.tray_by_id(ID).is_some() {
        return Ok(());
    }
    let menu = tauri::menu::MenuBuilder::new(&app)
        .text(
            "show",
            if russian {
                "Открыть Attentracker"
            } else {
                "Open Attentracker"
            },
        )
        .text(
            "stop",
            if russian {
                "Остановить камеру"
            } else {
                "Stop camera"
            },
        )
        .build()
        .map_err(|e| e.to_string())?;
    let icon = app
        .default_window_icon()
        .ok_or("Missing application icon")?
        .clone();
    tauri::tray::TrayIconBuilder::with_id(ID)
        .icon(icon)
        .menu(&menu)
        .tooltip("Attentracker")
        .build(&app)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct SummaryRow {
    ended: u64,
    elapsed_ms: u64,
    one_ms: u64,
    multiple_ms: u64,
    absent_ms: u64,
    unknown_ms: u64,
    input_ms: u64,
    #[serde(default)]
    state_ms: Option<[u64; 8]>,
}

#[tauri::command]
fn export_csv(app: tauri::AppHandle, rows: Vec<SummaryRow>) -> Result<String, String> {
    if rows.is_empty() || rows.len() > 100 {
        return Err("Invalid summary count".into());
    }
    let mut contents = String::from(
        "endUnixMs,elapsedMs,oneMs,multipleMs,absentMs,unknownMs,inputMs,unknownActivityMs,activeWorkingMs,workingMs,possiblePhoneUseMs,multipleFacesPresentMs,possibleConversationMs,idlingMs,awayMs\r\n",
    );
    for r in rows {
        let values = r
            .state_ms
            .map(|times| times.map(|v| v.to_string()).join(","))
            .unwrap_or_else(|| ",,,,,,,".to_owned());
        contents.push_str(&format!(
            "{},{},{},{},{},{},{},{values}\r\n",
            r.ended, r.elapsed_ms, r.one_ms, r.multiple_ms, r.absent_ms, r.unknown_ms, r.input_ms
        ));
    }
    write_csv(&app, contents)
}

#[derive(serde::Deserialize)]
struct TimelineSample {
    at: u64,
    state: String,
    presence: String,
}

#[tauri::command]
fn export_timeline(app: tauri::AppHandle, samples: Vec<TimelineSample>) -> Result<String, String> {
    if samples.is_empty() || samples.len() > 10000 {
        return Err("Invalid timeline size".into());
    }
    let mut contents = String::from("timeUnixMs,activity_state,presence\r\n");
    for sample in samples {
        if !matches!(
            sample.state.as_str(),
            "active_working"
                | "working"
                | "possible_phone_use"
                | "multiple_faces_present"
                | "possible_conversation"
                | "idling"
                | "away"
                | "unknown"
        ) || !matches!(
            sample.presence.as_str(),
            "face_present" | "multiple_faces" | "no_face" | "unknown"
        ) {
            return Err("Invalid timeline entry".into());
        }
        contents.push_str(&format!(
            "{},{},{}\r\n",
            sample.at, sample.state, sample.presence
        ));
    }
    write_csv(&app, contents)
}

fn write_csv(app: &tauri::AppHandle, contents: String) -> Result<String, String> {
    use std::{fs::OpenOptions, io::Write, time::SystemTime};
    let id = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_millis();
    let name = format!("attentracker-{id}.csv");
    let path = app
        .path()
        .download_dir()
        .map_err(|e| e.to_string())?
        .join(&name);
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    if let Err(e) = file
        .write_all(contents.as_bytes())
        .and_then(|_| file.sync_all())
    {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(e.to_string());
    }
    Ok(name)
}

fn main() {
    // By default log lifecycle and 5-second aggregates, without per-frame spam.
    // RUST_LOG=attent_core=debug,attent_model=trace,... enables deeper diagnostics.
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        EnvFilter::new(
            "warn,attentracker_desktop=info,attent_core=info,attent_camera=info,attent_model=info",
        )
    });
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_thread_names(true)
        .with_ansi(false)
        .init();
    info!(
        target: "attentracker_desktop::lifecycle",
        version = env!("CARGO_PKG_VERSION"),
        platform = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        debug_build = cfg!(debug_assertions),
        parallelism = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        "Attentracker desktop started; no camera images logged"
    );
    tauri::Builder::default()
        .manage(Monitor::new())
        .on_menu_event(|app, event| match event.id().as_ref() {
            "stop" => {
                let _ = app.state::<Monitor>().stop();
            }
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }
            _ => {}
        })
        .on_window_event(|window, event| {
            let monitor = window.state::<Monitor>();
            match event {
                tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed => {
                    let _ = monitor.stop();
                }
                tauri::WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false) => {
                    monitor.set_preview_enabled(false)
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            monitor_status,
            camera_devices,
            model_sizes,
            phone_available,
            open_kiyoro,
            set_tray,
            export_csv,
            export_timeline,
            start_monitor,
            stop_monitor,
            set_preview_enabled,
            monitor_preview,
            report_frontend_telemetry,
        ])
        .run(tauri::generate_context!())
        .expect("failed to launch Attentracker");
}

#[cfg(test)]
mod model_path_tests {
    use super::*;

    #[test]
    fn embedded_models_do_not_depend_on_cwd() {
        assert_eq!(
            select_model(640, None).unwrap().1.unwrap().len(),
            FIXED.len()
        );
        for side in [160, 320] {
            let result = select_model(side, None);
            assert_eq!(result.is_err(), DYNAMIC.is_empty());
            if let Ok((_, bytes)) = result {
                assert_eq!(bytes.unwrap().len(), DYNAMIC.len());
            }
        }
        assert!(select_model(0, None).is_err());
    }
    #[test]
    fn explicit_model_is_respected() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../models/yunet.onnx");
        assert_eq!(select_model(640, Some(path.clone())).unwrap(), (path, None));
    }
    #[test]
    fn missing_override_is_actionable() {
        assert!(
            select_model(320, Some(PathBuf::new()))
                .unwrap_err()
                .contains("ATTENT_MODEL_PATH")
        );
    }
}
