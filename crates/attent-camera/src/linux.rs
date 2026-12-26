//! Nokhwa negotiates formats, but its Linux backend does not expose
//! MmapStream::set_timeout. Use that same backend directly for frame reads.
use nokhwa::{
    Buffer, Camera, NokhwaError,
    utils::{CameraFormat, CameraInfo, FrameFormat},
};
use std::time::Duration;
use v4l::{
    Device, Format, FourCC,
    buffer::Type,
    io::{mmap::Stream, traits::CaptureStream},
    video::{Capture, capture::Parameters},
};

pub(super) struct TimedCamera {
    info: CameraInfo,
    format: CameraFormat,
    stream: Stream<'static>,
}

fn fourcc(fmt: FrameFormat) -> FourCC {
    FourCC::new(match fmt {
        FrameFormat::MJPEG => b"MJPG",
        FrameFormat::YUYV => b"YUYV",
        FrameFormat::GRAY => b"GREY",
        FrameFormat::RAWRGB => b"RGB3",
        FrameFormat::RAWBGR => b"BGR3",
        FrameFormat::NV12 => b"NV12",
    })
}

impl TimedCamera {
    pub fn open(camera: Camera) -> Result<Self, NokhwaError> {
        let info = camera.info().clone();
        let format = camera.camera_format();
        let index = camera.index().as_index()?;
        let code = fourcc(format.format());
        // Never keep two open streams. Validate the device again after re-opening.
        drop(camera);
        let err = |e: std::io::Error| NokhwaError::OpenStreamError(e.to_string());
        let device = Device::new(index as usize).map_err(err)?;
        let caps = device.query_caps().map_err(err)?;
        if caps.card != info.human_name()
            || format!("{} {:?}", caps.bus, caps.version) != info.misc()
        {
            return Err(NokhwaError::OpenStreamError("Camera device changed".into()));
        }
        let negotiated = device
            .set_format(&Format::new(format.width(), format.height(), code))
            .map_err(err)?;
        if negotiated.fourcc != code
            || (negotiated.width, negotiated.height) != (format.width(), format.height())
        {
            return Err(NokhwaError::OpenStreamError("Camera format changed".into()));
        }
        if let Ok(params) = device.params() {
            let interval = params.interval;
            if interval.denominator != interval.numerator.saturating_mul(format.frame_rate()) {
                device
                    .set_params(&Parameters::with_fps(format.frame_rate()))
                    .map_err(err)?;
            }
        }
        let mut stream = Stream::new(&device, Type::VideoCapture).map_err(err)?;
        stream.set_timeout(Duration::from_secs(2));
        Ok(Self {
            info,
            format,
            stream,
        })
    }

    pub fn info(&self) -> &CameraInfo {
        &self.info
    }
    pub fn camera_format(&self) -> CameraFormat {
        self.format
    }
    pub fn index(&self) -> &nokhwa::utils::CameraIndex {
        self.info.index()
    }

    pub fn frame(&mut self) -> Result<Buffer, NokhwaError> {
        let (bytes, meta) = self
            .stream
            .next()
            .map_err(|e| NokhwaError::ReadFrameError(e.to_string()))?;
        let data = bytes
            .get(..meta.bytesused as usize)
            .filter(|data| !data.is_empty())
            .ok_or_else(|| NokhwaError::ReadFrameError("Invalid camera frame length".into()))?;
        let ts = meta.timestamp;
        let stamp = if ts.sec >= 0 && (0..1_000_000).contains(&ts.usec) {
            Some(Duration::new(ts.sec as u64, ts.usec as u32 * 1000))
        } else {
            None
        };
        Ok(Buffer::with_timestamp(
            self.format.resolution(),
            data,
            self.format.format(),
            stamp,
        ))
    }
}
