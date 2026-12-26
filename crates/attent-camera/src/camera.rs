use std::time::{Duration, Instant, SystemTime};

use anyhow::Context;
use image::RgbImage;
use nokhwa::{
    Camera, NokhwaError, native_api_backend,
    pixel_format::RgbFormat,
    query,
    utils::{
        CameraFormat, CameraIndex, CameraInfo, FrameFormat, RequestedFormat, RequestedFormatType,
    },
};

/// Owns the camera stream. Create it once; capture frames as needed.
pub struct AttentCamera {
    #[cfg(target_os = "linux")]
    camera: crate::linux::TimedCamera,
    #[cfg(not(target_os = "linux"))]
    camera: Camera,
    sequence: u64,
}

/// A decoded RGB888 frame, independent of any inference backend.
/// The image remains in memory only as long as its owner keeps it.
pub struct CapturedFrame {
    pub rgb: RgbImage,
    pub meta: CaptureMeta,
}

pub struct CaptureMeta {
    /// Camera index from this process; not stable across reboots or re-enumeration.
    pub camera_index: CameraIndex,
    /// Negotiated stream format (resolution, pixel encoding, nominal FPS).
    pub stream_format: CameraFormat,
    /// Local counter of successfully decoded frames (starts at 1).
    pub sequence: u64,
    /// Wall-clock timestamp recorded after the frame was received.
    pub received_at: SystemTime,
    /// Monotonic timestamp for merging in-process events and measuring intervals.
    pub received_tick: Instant,
    /// Backend-provided timestamp; its time base is backend-specific.
    pub driver_timestamp: Option<Duration>,
    /// Native wire format reported by the capture backend (e.g. MJPEG).
    pub source_format: FrameFormat,
    /// Time spent waiting for and obtaining a frame, not inference time.
    pub capture_duration: Duration,
    /// Time spent decoding to RGB888.
    pub decode_duration: Duration,
}

impl AttentCamera {
    pub fn devices() -> anyhow::Result<Vec<CameraInfo>> {
        let backend = native_api_backend().context("No native camera backend available")?;

        let devices = query(backend)?;
        tracing::info!(target: "attent_camera::device", devices = devices.len(), "camera enumeration complete");
        Ok(devices)
    }

    /// `format` must be advertised by the selected device.
    pub fn new(index: CameraIndex, format: CameraFormat) -> Result<Self, NokhwaError> {
        let request = RequestedFormat::new::<RgbFormat>(RequestedFormatType::Exact(format));
        let camera = Camera::new(index, request)?;
        Self::open(camera)
    }

    fn open(camera: Camera) -> Result<Self, NokhwaError> {
        #[cfg(target_os = "linux")]
        let camera = crate::linux::TimedCamera::open(camera)?;
        #[cfg(not(target_os = "linux"))]
        let camera = {
            let mut camera = camera;
            camera.open_stream()?;
            camera
        };
        Ok(Self {
            camera,
            sequence: 0,
        })
    }

    /// Negotiates the nearest decodable format instead of requiring an exact match.
    /// This still requires the device to support the requested pixel encoding.
    pub fn new_preferred(index: CameraIndex, format: CameraFormat) -> Result<Self, NokhwaError> {
        #[cfg(target_os = "macos")]
        if !nokhwa::nokhwa_check() {
            let (send, recv) = std::sync::mpsc::channel();
            nokhwa::nokhwa_initialize(move |granted| {
                let _ = send.send(granted);
            });
            if !matches!(recv.recv_timeout(Duration::from_secs(60)), Ok(true)) {
                return Err(NokhwaError::OpenStreamError(
                    "Camera permission denied".into(),
                ));
            }
        }
        let opened_at = Instant::now();
        tracing::info!(
            target: "attent_camera::device",
            camera_index = ?index,
            requested_format = ?format,
            "opening camera"
        );
        let requested = RequestedFormat::new::<RgbFormat>(RequestedFormatType::Closest(format));
        let camera = match Camera::new(index.clone(), requested) {
            Ok(camera) => camera,
            Err(error) => {
                tracing::warn!(
                    target: "attent_camera::device",
                    camera_index = ?index,
                    error = %error,
                    "preferred camera format unavailable; trying fallback"
                );
                // A camera may expose only another RGB-decodable pixel encoding.
                let fallback = RequestedFormat::new::<RgbFormat>(
                    RequestedFormatType::AbsoluteHighestFrameRate,
                );
                Camera::new(index, fallback)?
            }
        };
        let stream = Self::open(camera)?;
        tracing::info!(
            target: "attent_camera::device",
            negotiated_format = ?stream.format(),
            opened_ms = opened_at.elapsed().as_secs_f64() * 1000.0,
            "camera stream opened"
        );
        Ok(stream)
    }

    pub fn device(&self) -> &CameraInfo {
        self.camera.info()
    }

    pub fn format(&self) -> CameraFormat {
        self.camera.camera_format()
    }

    pub fn capture(&mut self) -> Result<CapturedFrame, NokhwaError> {
        self.read(true)?
            .ok_or_else(|| NokhwaError::ReadFrameError("Missing frame".into()))
    }

    /// Keep draining the device even if this frame need not be decoded.
    pub fn read(&mut self, decode: bool) -> Result<Option<CapturedFrame>, NokhwaError> {
        let capture_start = Instant::now();
        let buffer = self.camera.frame().map_err(|err| {
            tracing::error!(
                target: "attent_camera::capture",
                sequence_expected = self.sequence.saturating_add(1),
                error = %err,
                "camera backend failed to provide a frame"
            );
            err
        })?;
        self.sequence = self.sequence.saturating_add(1);
        if !decode {
            return Ok(None);
        }
        let received_tick = Instant::now();
        let received_at = SystemTime::now();
        let capture_duration = received_tick.duration_since(capture_start);

        let driver_timestamp = buffer.capture_timestamp();
        let source_format = buffer.source_frame_format();
        let decode_start = Instant::now();
        let rgb = buffer.decode_image::<RgbFormat>().map_err(|err| {
            tracing::error!(
                target: "attent_camera::capture",
                source_format = ?source_format,
                error = %err,
                "camera frame decode failed"
            );
            err
        })?;
        let decode_duration = decode_start.elapsed();
        if capture_duration > Duration::from_secs(2) {
            tracing::warn!(
                target: "attent_camera::capture",
                capture_ms = capture_duration.as_secs_f64() * 1000.0,
                "capture backend blocked for over 2 seconds"
            );
        }

        tracing::trace!(
            target: "attent_camera::capture",
            sequence = self.sequence,
            capture_ms = capture_duration.as_secs_f64() * 1000.0,
            decode_ms = decode_duration.as_secs_f64() * 1000.0,
            width = rgb.width(),
            height = rgb.height(),
            source_format = ?source_format,
            driver_timestamp_present = driver_timestamp.is_some(),
            driver_timestamp_ms = driver_timestamp.map(|t| t.as_secs_f64() * 1000.0).unwrap_or(-1.0),
            "frame captured and decoded"
        );
        Ok(Some(CapturedFrame {
            rgb,
            meta: CaptureMeta {
                camera_index: self.camera.index().clone(),
                stream_format: self.camera.camera_format(),
                sequence: self.sequence,
                received_at,
                received_tick,
                driver_timestamp,
                source_format,
                capture_duration,
                decode_duration,
            },
        }))
    }
}
