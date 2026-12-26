//! Numeric, device-independent API. Supply one monotonic clock per session.
use crate::{ActivityState as State, InputEvidence, TemporalClassifier};
use serde::Serialize;
use std::time::{Duration, Instant};

/// A sensor that is unavailable or disabled must supply None, never a fake zero.
#[derive(Clone, Copy, Debug, Default)]
pub struct Observation {
    /// None means no camera evidence, Some(0) means a valid empty frame.
    pub faces: Option<u32>,
    pub face_score: Option<f32>,
    /// Elapsed time since input, not a key code or a device identifier.
    pub idle_ms: Option<u64>,
    /// Score of a phone close to the visible person, after spatial filtering.
    pub nearby_phone: Option<f32>,
    /// Local voice activity decision. No audio is stored by this API.
    pub speech: Option<bool>,
    /// Positive only if an optional reading session is enabled and face geometry is consistent.
    pub reading: bool,
}

impl State {
    /// Stable index order shared by Rust, CSV, Android and the C/Swift API.
    pub const ALL: [State; 8] = [
        State::Unknown,
        State::ActiveWorking,
        State::Working,
        State::PossiblePhoneUse,
        State::MultipleFacesPresent,
        State::PossibleConversation,
        State::Idling,
        State::Away,
    ];
}

/// One counter for each state. Counters always sum to elapsed milliseconds.
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(transparent)]
pub struct Durations(pub [u64; 8]);
impl Durations {
    pub fn get(&self, state: State) -> u64 {
        self.0[state as usize]
    }
    pub fn work_ms(&self) -> u64 {
        self.get(State::ActiveWorking) + self.get(State::Working)
    }
    pub fn elapsed_ms(&self) -> u64 {
        self.0.iter().sum()
    }
    pub fn accrue(&mut self, previous: State, elapsed: u64) {
        // Do not attribute a suspended application or missing observations to work.
        let covered = elapsed.min(2_000);
        self.0[previous as usize] += covered;
        self.0[State::Unknown as usize] += elapsed - covered;
    }
}

#[derive(Default)]
struct Sustained(Option<u64>);
impl Sustained {
    fn holds(&mut self, at: u64, positive: bool, for_ms: u64) -> bool {
        if !positive {
            self.0 = None;
            return false;
        }
        at - *self.0.get_or_insert(at) >= for_ms
    }
}

/// A session starts at offset 0. Timestamps are milliseconds relative to that origin.
/// Each observation closes the preceding interval exactly once. Out-of-order
/// samples are rejected without modifying state.
///
/// ```
/// use attent_activity::{Tracker, Observation, ActivityState};
/// let mut session = Tracker::new();
/// let seen = Observation { faces: Some(1), face_score: Some(0.94),
///     idle_ms: Some(50), ..Default::default() };
/// session.observe(0, seen).unwrap();
/// assert_eq!(session.observe(500, seen).unwrap(), ActivityState::ActiveWorking);
/// assert_eq!(session.totals_at(1500).unwrap().work_ms(), 1000);
/// ```
pub struct Tracker {
    origin: Instant,
    last: Option<u64>,
    current: State,
    totals: Durations,
    filter: TemporalClassifier,
    phone: Sustained,
    strong_phone: Sustained,
    voice: Sustained,
    reading: Sustained,
}
impl Default for Tracker {
    fn default() -> Self {
        Self {
            origin: Instant::now(),
            last: None,
            current: State::Unknown,
            totals: Durations::default(),
            filter: Default::default(),
            phone: Default::default(),
            strong_phone: Default::default(),
            voice: Default::default(),
            reading: Default::default(),
        }
    }
}
impl Tracker {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn state(&self) -> State {
        self.current
    }
    pub fn reset(&mut self) {
        *self = Self::new();
    }
    /// A snapshot is non-mutating and can be requested repeatedly.
    pub fn totals_at(&self, at_ms: u64) -> Result<Durations, &'static str> {
        let delta = at_ms
            .checked_sub(self.last.unwrap_or(0))
            .ok_or("time went backwards")?;
        let mut totals = self.totals;
        totals.accrue(self.current, delta);
        Ok(totals)
    }
    pub fn observe(&mut self, at_ms: u64, sample: Observation) -> Result<State, &'static str> {
        let now = self
            .origin
            .checked_add(Duration::from_millis(at_ms))
            .ok_or("time overflow")?;
        self.totals = self.totals_at(at_ms)?;
        if self.last.is_some_and(|t| at_ms - t > 2_000) {
            self.filter = Default::default();
            self.phone = Default::default();
            self.strong_phone = Default::default();
            self.voice = Default::default();
            self.reading = Default::default();
        }
        self.last = Some(at_ms);
        let valid_face =
            sample.faces == Some(1) && sample.face_score.is_some_and(|s| (0.6..=1.0).contains(&s));
        let base = match sample.faces {
            None | Some(1) if !valid_face => {
                self.filter = Default::default();
                State::Unknown
            }
            Some(n) => self.filter.classify(
                now,
                n as usize,
                sample.face_score,
                InputEvidence {
                    idle_for: sample.idle_ms.map(Duration::from_millis),
                },
            ),
            None => State::Unknown,
        };
        let strong = self.strong_phone.holds(
            at_ms,
            valid_face
                && sample
                    .nearby_phone
                    .is_some_and(|p| (0.42..=1.0).contains(&p)),
            1200,
        );
        let persistent = self.phone.holds(
            at_ms,
            valid_face
                && sample
                    .nearby_phone
                    .is_some_and(|p| (0.30..=1.0).contains(&p)),
            2000,
        );
        let phone = strong || persistent;
        let talking = self
            .voice
            .holds(at_ms, valid_face && sample.speech == Some(true), 1500);
        let reading = self
            .reading
            .holds(at_ms, valid_face && sample.reading, 3000);
        self.current = if sample.faces.is_some_and(|n| n > 1) {
            State::MultipleFacesPresent
        } else if phone {
            State::PossiblePhoneUse
        } else if talking {
            State::PossibleConversation
        } else if valid_face && base == State::Working && sample.idle_ms.is_some_and(|v| v <= 900) {
            State::ActiveWorking
        } else if reading {
            State::Working
        } else {
            base
        };
        Ok(self.current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn seen() -> Observation {
        Observation {
            faces: Some(1),
            face_score: Some(0.96),
            idle_ms: Some(0),
            ..Default::default()
        }
    }
    #[test]
    fn all_eight_states_partition_one_session() {
        let mut t = Tracker::new();
        let mut observed = [false; 8];
        let mut sample = seen();
        for i in 0..50 {
            match i {
                2 => sample.idle_ms = Some(1500),
                4 => sample.idle_ms = Some(62000),
                6 => sample.speech = Some(true),
                12 => sample.nearby_phone = Some(0.9),
                19 => sample.faces = Some(2),
                21 => {
                    sample = Observation {
                        faces: Some(0),
                        ..Default::default()
                    }
                }
                _ => {}
            }
            observed[t.observe(i * 500, sample).unwrap() as usize] = true;
        }
        assert!(observed.iter().all(|v| *v));
        let totals = t.totals_at(25000).unwrap();
        assert_eq!(totals.elapsed_ms(), 25000);
        for state in State::ALL {
            assert!(totals.get(state) > 0, "{state:?}");
        }
    }
    #[test]
    fn gaps_and_invalid_signal_are_not_work() {
        let mut t = Tracker::new();
        t.observe(0, seen()).unwrap();
        t.observe(500, seen()).unwrap();
        assert!(t.observe(200, seen()).is_err());
        assert_eq!(t.observe(60500, seen()).unwrap(), State::Unknown);
        assert_eq!(t.totals_at(60500).unwrap().work_ms(), 2000);
        let m = Observation {
            face_score: Some(f32::NAN),
            nearby_phone: Some(0.95),
            speech: Some(true),
            ..seen()
        };
        for i in 61..65 {
            assert_eq!(t.observe(i * 1000, m).unwrap(), State::Unknown);
        }
        t.reset();
        assert_eq!(t.totals_at(0).unwrap().elapsed_ms(), 0);
    }
    #[test]
    fn borderline_phone_signals_need_two_seconds_and_one_face() {
        let mut t = Tracker::new();
        let signal = Observation {
            nearby_phone: Some(0.337),
            ..seen()
        };
        for ms in [0, 500, 1000, 1500, 1999] {
            assert_ne!(t.observe(ms, signal).unwrap(), State::PossiblePhoneUse);
        }
        assert_eq!(t.observe(2000, signal).unwrap(), State::PossiblePhoneUse);
        assert_ne!(
            t.observe(
                2200,
                Observation {
                    nearby_phone: Some(0.276),
                    ..signal
                }
            )
            .unwrap(),
            State::PossiblePhoneUse
        );
        assert_eq!(
            t.observe(
                2400,
                Observation {
                    faces: Some(2),
                    ..signal
                }
            )
            .unwrap(),
            State::MultipleFacesPresent
        );
    }
    #[test]
    fn optional_signals_must_be_continuous() {
        let mut t = Tracker::new();
        for ms in [0, 500, 1000, 1500, 2000, 2500, 3000] {
            let on = ms % 1000 == 0;
            let sample = Observation {
                idle_ms: None,
                nearby_phone: on.then_some(0.9),
                speech: Some(on),
                reading: true,
                ..seen()
            };
            assert_eq!(
                t.observe(ms, sample).unwrap(),
                if ms == 3000 {
                    State::Working
                } else {
                    State::Unknown
                }
            );
        }
    }
}
