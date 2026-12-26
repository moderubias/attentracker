//! Stable C ABI. Integer handles make stale access a recoverable error.
use attent_activity::{ActivityState, Observation, Tracker};
use std::{
    collections::HashMap,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

static SESSIONS: LazyLock<Mutex<HashMap<u64, Tracker>>> = LazyLock::new(Default::default);
static NEXT: AtomicU64 = AtomicU64::new(1);

#[unsafe(no_mangle)]
pub extern "C" fn at_create() -> u64 {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut sessions) = SESSIONS.lock() {
        sessions.insert(id, Tracker::new());
        id
    } else {
        0
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn at_destroy(id: u64) {
    if let Ok(mut sessions) = SESSIONS.lock() {
        sessions.remove(&id);
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn at_observe(
    id: u64,
    time_ms: i64,
    faces: i32,
    score: f32,
    idle_ms: i64,
    phone: f32,
    speech: i32,
    reading: i32,
) -> i32 {
    if time_ms < 0
        || faces < -1
        || idle_ms < -1
        || !(-1..=1).contains(&speech)
        || !(0..=1).contains(&reading)
    {
        return -1;
    }
    let signal = Observation {
        faces: u32::try_from(faces).ok(),
        face_score: (faces == 1).then_some(score),
        idle_ms: u64::try_from(idle_ms).ok(),
        nearby_phone: (phone >= 0.).then_some(phone),
        speech: (speech >= 0).then_some(speech == 1),
        reading: reading == 1,
    };
    SESSIONS
        .lock()
        .ok()
        .and_then(|mut map| map.get_mut(&id)?.observe(time_ms as u64, signal).ok())
        .map_or(-1, |state| state as i32)
}
#[unsafe(no_mangle)]
pub extern "C" fn at_duration_ms(id: u64, time_ms: i64, state: i32) -> i64 {
    if time_ms < 0 {
        return -1;
    }
    let Some(state) = ActivityState::ALL.get(state as usize) else {
        return -1;
    };
    SESSIONS
        .lock()
        .ok()
        .and_then(|map| map.get(&id)?.totals_at(time_ms as u64).ok())
        .map_or(-1, |d| d.get(*state) as i64)
}

#[cfg(target_os = "android")]
mod android;

#[test]
fn independent_sessions_and_invalid_handles() {
    let a = at_create();
    let b = at_create();
    assert_eq!(at_observe(a, 0, 1, 0.99, 0, -1., -1, 0), 0);
    assert_eq!(at_observe(a, 500, 1, 0.99, 0, -1., -1, 0), 1);
    assert_eq!(at_duration_ms(a, 1000, 1), 500);
    assert_eq!(at_duration_ms(b, 1000, 1), 0);
    assert_eq!(at_duration_ms(a, 1000, 9), -1);
    at_destroy(a);
    at_destroy(b);
    assert_eq!(at_duration_ms(a, 1000, 0), -1);
}
