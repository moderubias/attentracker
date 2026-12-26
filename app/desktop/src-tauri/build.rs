use std::{env, fs, path::PathBuf};

use image::{ImageFormat, imageops::FilterType};
use sha2::{Digest, Sha256};

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // Resolve resources at build time, never from the user's working directory.
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for (name, digest) in [
        (
            "yunet.onnx",
            "8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4",
        ),
        (
            "yunet-dynamic.onnx",
            "ebafce4e3c118d6554634be5c27ab333b4c047a9a8c3faf1d7cf93101c22f0f0",
        ),
    ] {
        let path = root.join("../../../models").join(name);
        println!("cargo:rerun-if-changed={}", path.display());
        let bytes = if name == "yunet-dynamic.onnx" && !path.exists() {
            println!(
                "cargo:warning=Only 640px available. Run bash scripts/fetch-yunet-dynamic.sh for 160/320."
            );
            vec![]
        } else {
            let bytes = fs::read(&path).expect("Cannot read YuNet model");
            assert_eq!(
                format!("{:x}", Sha256::digest(&bytes)),
                digest,
                "Unexpected checksum for {name}"
            );
            bytes
        };
        fs::write(out.join(name), bytes).unwrap();
    }
    let phone = root.join("../../../models/experimental/nanodet-plus-m_320.onnx");
    println!("cargo:rerun-if-changed={}", phone.display());
    let bytes = if phone.is_file() {
        let bytes = fs::read(&phone).expect("Cannot read NanoDet");
        assert_eq!(
            format!("{:x}", Sha256::digest(&bytes)),
            "4f12723cce3d48e47ca92cb925ba74d97a965c069208edca660bbb9f7ce2c610",
            "Incorrect NanoDet checksum"
        );
        bytes
    } else {
        vec![]
    };
    fs::write(out.join("nanodet.onnx"), bytes).unwrap();
    let source = root.join("../../../assets/icons/icon.jpg");
    let destination = root.join("icons/icon.png");

    println!("cargo:rerun-if-changed={}", source.display());

    let image = image::open(&source)
        .unwrap_or_else(|err| panic!("cannot open source icon {}: {err}", source.display()));
    // Preserve the intended square icon shape at a fixed, Tauri-compatible size.
    // Tauri's generated context requires an RGBA PNG, not the RGB PNG
    // produced by saving a JPEG-derived DynamicImage directly.
    let icon = image
        .resize_to_fill(512, 512, FilterType::Lanczos3)
        .to_rgba8();

    fs::create_dir_all(destination.parent().expect("icon destination has parent"))
        .expect("cannot create the Tauri icon directory");
    icon.save_with_format(&destination, ImageFormat::Png)
        .expect("cannot convert JPEG icon to PNG");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // ICO can contain an RGBA PNG. Keep the mark consistent with the Tauri icon.
        let small = image
            .resize_to_fill(256, 256, FilterType::Lanczos3)
            .to_rgba8();
        let mut png = std::io::Cursor::new(Vec::new());
        small.write_to(&mut png, ImageFormat::Png).unwrap();
        let data = png.into_inner();
        let mut ico = vec![0, 0, 1, 0, 1, 0, 0, 0, 0, 0, 1, 0, 32, 0];
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&22u32.to_le_bytes());
        ico.extend_from_slice(&data);
        fs::write(root.join("icons/icon.ico"), ico).unwrap();
    }
    tauri_build::build();
}
