//! NanoDet-Plus-m 320, COCO class 67. The exported class head already uses
//! sigmoid. Each of four distances uses eight logits (reg_max = 7).
use crate::FaceDetection;
use anyhow::{Result, ensure};
use image::{
    RgbImage,
    imageops::{FilterType, resize},
};
use tract::prelude::*;

pub struct PhoneDetector(Runnable);
const SIDE: usize = 320;
const CELLS: usize = 2125;
const CHANNELS: usize = 112;

impl PhoneDetector {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let mut model = tract::onnx()?.load_buffer(bytes)?;
        model.set_input_fact(0, "1,3,320,320,f32")?;
        Ok(Self(model.into_model()?.into_runnable()?))
    }
    /// Return the highest phone score near a single face, if any.
    pub fn nearby(&self, rgb: &RgbImage, face: &FaceDetection) -> Result<f32> {
        let pixels = resize(rgb, 320, 320, FilterType::Triangle);
        let mut data = vec![0f32; 3 * SIDE * SIDE];
        for (i, p) in pixels.pixels().enumerate() {
            for c in 0..3 {
                data[c * SIDE * SIDE + i] =
                    (p[2 - c] as f32 - [103.53, 116.28, 123.675][c]) / [57.375, 57.12, 58.395][c];
            }
        }
        let tensor = Tensor::from_bytes(
            DatumType::F32,
            &[1, 3, SIDE, SIDE],
            bytemuck::cast_slice(&data),
        )?;
        let outputs = self.0.run([tensor])?;
        ensure!(outputs.len() == 1, "unexpected NanoDet tensor count");
        let (dtype, shape, bytes) = outputs[0].as_bytes()?;
        ensure!(
            dtype == DatumType::F32
                && shape == [1, CELLS, CHANNELS]
                && bytes.len() == CELLS * CHANNELS * 4,
            "unexpected NanoDet head"
        );
        let [x, y, w, h] = face.bbox;
        let sx = 320. / rgb.width() as f32;
        let sy = 320. / rgb.height() as f32;
        Ok(nearby_score(bytes, [x * sx, y * sy, w * sx, h * sy]))
    }
}

fn distance(values: &[f32]) -> f32 {
    let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut total = 0.;
    let mut sum = 0.;
    for (i, &v) in values.iter().enumerate() {
        let weight = (v - max).exp();
        total += weight;
        sum += weight * i as f32;
    }
    sum / total
}
fn nearby_score(bytes: &[u8], face: [f32; 4]) -> f32 {
    let [x, y, w, h] = face;
    let mut best = 0f32;
    let mut cells = bytes.chunks_exact(CHANNELS * 4);
    for stride in [8, 16, 32, 64] {
        let grid = SIDE / stride;
        for i in 0..grid * grid {
            let Some(cell) = cells.next() else { return 0. };
            let read = |j: usize| f32::from_ne_bytes(cell[j * 4..j * 4 + 4].try_into().unwrap());
            let score = read(67);
            if !(0.25..=1.0).contains(&score) || score <= best {
                continue;
            }
            let regression: [f32; 32] = std::array::from_fn(|j| read(80 + j));
            if !regression.iter().all(|v| v.is_finite()) {
                continue;
            }
            let [l, t, r, b]: [f32; 4] =
                std::array::from_fn(|j| distance(&regression[j * 8..j * 8 + 8]) * stride as f32);
            let cx = ((i % grid) * stride) as f32 + (r - l) / 2.;
            let cy = ((i / grid) * stride) as f32 + (b - t) / 2.;
            // We need one maximum, not a phone count. Overlapping proposals
            // cannot accumulate additional votes. Ignore distant background objects.
            if (cx - x - w / 2.).abs() <= 1.65 * w
                && cy >= y - 0.25 * h
                && cy <= y + 3.4 * h
                && (l + r).max(t + b) >= 0.17 * h
                && (l + r).min(t + b) > 2.0
            {
                best = score;
            }
        }
    }
    best
}
#[test]
fn filters_background_and_rejects_bad_scores() {
    let mut values = vec![0f32; CELLS * CHANNELS];
    let index = 20 * 40 + 20;
    values[index * CHANNELS + 67] = 0.91;
    let face = [130., 80., 60., 60.];
    assert_eq!(nearby_score(bytemuck::cast_slice(&values), face), 0.91);
    assert_eq!(
        nearby_score(bytemuck::cast_slice(&values), [0., 0., 10., 10.]),
        0.
    );
    values[index * CHANNELS + 67] = f32::NAN;
    assert_eq!(nearby_score(bytemuck::cast_slice(&values), face), 0.);
}
