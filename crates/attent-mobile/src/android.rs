use super::*;
use jni::{
    JNIEnv,
    objects::{JClass, JShortArray},
};
use std::cell::RefCell;
use webrtc_vad::{SampleRate, Vad, VadMode};

#[unsafe(no_mangle)]
pub extern "system" fn Java_ro_kiyo_attentracker_MainActivity_create(_: JNIEnv, _: JClass) -> i64 {
    at_create() as i64
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_ro_kiyo_attentracker_MainActivity_destroy(
    _: JNIEnv,
    _: JClass,
    id: i64,
) {
    at_destroy(id as u64);
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_ro_kiyo_attentracker_MainActivity_observe(
    _: JNIEnv,
    _: JClass,
    id: i64,
    t: i64,
    faces: i32,
    score: f32,
    idle: i64,
    phone: f32,
    speech: i32,
    reading: i32,
) -> i32 {
    at_observe(id as u64, t, faces, score, idle, phone, speech, reading)
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_ro_kiyo_attentracker_MainActivity_duration(
    _: JNIEnv,
    _: JClass,
    id: i64,
    t: i64,
    state: i32,
) -> i64 {
    at_duration_ms(id as u64, t, state)
}
thread_local! { static VAD:RefCell<Vad>=RefCell::new(Vad::new_with_rate_and_mode(SampleRate::Rate16kHz,VadMode::Aggressive)); }
#[unsafe(no_mangle)]
pub extern "system" fn Java_ro_kiyo_attentracker_MainActivity_speaking(
    env: JNIEnv,
    _: JClass,
    samples: JShortArray,
) -> i32 {
    let mut pcm = [0i16; 320];
    if env.get_short_array_region(&samples, 0, &mut pcm).is_err() {
        return -1;
    }
    VAD.with(|v| v.borrow_mut().is_voice_segment(&pcm).map_or(-1, i32::from))
}
