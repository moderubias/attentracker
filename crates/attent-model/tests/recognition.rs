// Public NASA astronaut photograph from scikit-image. CI supplies the pinned
// file. The application never downloads fixtures or records test subjects.
use attent_camera::{CaptureMeta, CapturedFrame, prepare_yunet};
use attent_model::{DetectorConfig, YuNetDetector, YuNetModel};
use image::RgbImage;
use nokhwa::utils::{CameraFormat, CameraIndex, FrameFormat, Resolution};
use std::time::{Duration, Instant, SystemTime};

fn frame(rgb: RgbImage) -> CapturedFrame {
    let (w, h) = rgb.dimensions();
    CapturedFrame {
        rgb,
        meta: CaptureMeta {
            camera_index: CameraIndex::Index(0),
            stream_format: CameraFormat::new(Resolution::new(w, h), FrameFormat::MJPEG, 30),
            sequence: 1,
            received_at: SystemTime::UNIX_EPOCH,
            received_tick: Instant::now(),
            driver_timestamp: None,
            source_format: FrameFormat::MJPEG,
            capture_duration: Duration::ZERO,
            decode_duration: Duration::ZERO,
        },
    }
}

#[test]
#[ignore = "requires ATTENT_TEST_PORTRAIT and ATTENT_TEST_DYNAMIC_YUNET"]
fn finds_faces_in_source_coordinates() -> anyhow::Result<()> {
    let portrait = image::open(std::env::var("ATTENT_TEST_PORTRAIT")?)?.into_rgb8();
    let mut group = RgbImage::new(1024, 512);
    image::imageops::replace(&mut group, &portrait, 0, 0);
    image::imageops::replace(
        &mut group,
        &image::imageops::flip_horizontal(&portrait),
        512,
        0,
    );
    let detector = YuNetDetector::new(DetectorConfig::default())?;
    let dynamic = std::env::var("ATTENT_TEST_DYNAMIC_YUNET")?;
    for (side, path) in [
        (160, dynamic.as_str()),
        (320, &dynamic),
        (640, &dynamic),
        (
            640,
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../models/yunet.onnx"),
        ),
    ] {
        let model = YuNetModel::from_bytes(&std::fs::read(path)?, side)?;
        let detect = |rgb| detector.detect(&model.infer(&prepare_yunet(&frame(rgb), side)?)?);
        let faces = detect(portrait.clone())?;
        eprintln!(
            "{side}px: {:?}",
            faces
                .iter()
                .map(|f| (f.bbox, f.confidence))
                .collect::<Vec<_>>()
        );
        assert_eq!(faces.len(), 1);
        let [x, y, w, h] = faces[0].bbox;
        assert!((x + w / 2.0 - 225.0).abs() < 22.0 && (y + h / 2.0 - 115.0).abs() < 22.0);
        assert!(detect(RgbImage::new(640, 480))?.is_empty());
        if side >= 320 {
            let mut wide = RgbImage::new(768, 512);
            image::imageops::replace(
                &mut wide,
                &image::imageops::brighten(&portrait, -40),
                128,
                0,
            );
            let dim = detect(wide)?;
            assert_eq!(dim.len(), 1, "{side} dim and padded");
            let [x, y, w, h] = dim[0].bbox;
            assert!((x + w / 2.0 - 353.0).abs() < 22.0 && (y + h / 2.0 - 115.0).abs() < 22.0);
            let faces = detect(group.clone())?;
            assert_eq!(faces.len(), 2, "{side} group");
            assert!(faces.iter().any(|f| f.bbox[0] < 512.0));
            assert!(faces.iter().any(|f| f.bbox[0] > 512.0));
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires NanoDet"]
fn phone_model_runs() -> anyhow::Result<()> {
    let data = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../models/experimental/nanodet-plus-m_320.onnx"
    ))?;
    let detector = attent_model::PhoneDetector::from_bytes(&data)?;
    let face = attent_model::FaceDetection {
        bbox: [100., 100., 100., 100.],
        confidence: 0.99,
        landmarks: [[0.; 2]; 5],
    };
    assert_eq!(detector.nearby(&RgbImage::new(320, 320), &face)?, 0.);
    Ok(())
}
