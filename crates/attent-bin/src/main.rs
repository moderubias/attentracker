use std::path::PathBuf;

use anyhow::Result;
use attent_camera::{AttentCamera, prepare_yunet};
use attent_model::{DetectorConfig, YuNetDetector, YuNetModel};
use nokhwa::utils::{CameraFormat, CameraIndex, FrameFormat, Resolution};

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mut index = None;
    let mut side = 640;
    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--list" => {
                for camera in AttentCamera::devices()? {
                    println!("{}: {}", camera.index().as_index()?, camera.human_name());
                }
                return Ok(());
            }
            "--camera" => {
                index = Some(
                    args.next()
                        .ok_or_else(|| anyhow::anyhow!("Missing camera index"))?
                        .parse::<u32>()?,
                )
            }
            "--side" => {
                side = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("Missing model side"))?
                    .parse::<u32>()?
            }
            _ => anyhow::bail!("Usage: attent-bin [--list] [--camera INDEX] [--side 160|320|640]"),
        }
    }
    let index = match index {
        Some(index) => index,
        None => {
            let cameras = AttentCamera::devices()?;
            anyhow::ensure!(
                cameras.len() == 1,
                "Use --list and select a device with --camera INDEX"
            );
            cameras[0].index().as_index()?
        }
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let model_path = std::env::var_os("ATTENT_MODEL_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            root.join(if side == 640 {
                "models/yunet.onnx"
            } else {
                "models/yunet-dynamic.onnx"
            })
        });

    let model = YuNetModel::load_for_side(model_path, side)?;
    let detector = YuNetDetector::new(DetectorConfig::default())?;
    println!("YuNet loaded");

    let mut camera = AttentCamera::new_preferred(
        CameraIndex::Index(index),
        CameraFormat::new(Resolution::new(640, 480), FrameFormat::MJPEG, 30),
    )?;

    let frame = camera.capture()?;
    let input = prepare_yunet(&frame, side)?;
    let output = model.infer(&input)?;
    let faces = detector.detect(&output)?;

    println!("Frame {}: {} face(s)", output.frame_sequence, faces.len());
    for (index, face) in faces.iter().enumerate() {
        println!(
            "Face {}: score={:.4}, bbox={:?}, landmarks={:?}",
            index + 1,
            face.confidence,
            face.bbox,
            face.landmarks,
        );
    }
    Ok(())
}
