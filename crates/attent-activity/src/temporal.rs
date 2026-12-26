//! Recurrent, time-normalized evidence filter. Its weights are explicit,
//! not fitted probabilities of work. Raw detections remain available to UI.
use super::{ActivityClassifier, ActivityState, InputEvidence};
use kernix::{matrix, neural::linear};
use std::time::{Duration, Instant};

const MAX_GAP: Duration = Duration::from_secs(2);
const MEMORY_SECONDS: f32 = 0.30;
const MIN_SUPPORT: f32 = 0.55;

#[derive(Default)]
pub struct TemporalClassifier {
    rules: ActivityClassifier,
    previous: Option<(Instant, f32)>,
}

fn update(old: f32, observed: f32, elapsed: Duration) -> Option<f32> {
    let keep = (-elapsed.as_secs_f32() / MEMORY_SECONDS).exp();
    let features = matrix![old, observed].ok()?;
    let weights = matrix![keep, 1.0 - keep].ok()?;
    let state = linear(&features, &weights, None).ok()?;
    let value = *state.storage_slice().first()?;
    value.is_finite().then_some(value.clamp(0.0, 1.0))
}

impl TemporalClassifier {
    pub fn classify(
        &mut self,
        now: Instant,
        count: usize,
        best: Option<f32>,
        input: InputEvidence,
    ) -> ActivityState {
        let signal = match (count, best) {
            (0, _) => 0.0,
            (1, Some(score)) if score.is_finite() && (0.0..=1.0).contains(&score) => score,
            _ => {
                *self = Self::default();
                return ActivityState::Unknown;
            }
        };
        let support = match self.previous {
            Some((at, old)) if now >= at && now.duration_since(at) <= MAX_GAP => {
                update(old, signal, now.duration_since(at))
            }
            _ => {
                self.rules = ActivityClassifier::new();
                Some(signal)
            }
        };
        self.previous = support.map(|value| (now, value));
        let state = self.rules.observe(now, Some(count), input);
        // Keep the existing rules as fallback if the tensor operation fails.
        // An isolated missed detection still gets the rules' short grace period.
        if matches!(state, ActivityState::Working | ActivityState::Idling)
            && (input.idle_for.is_none()
                || (count == 1 && support.is_some_and(|s| s < MIN_SUPPORT)))
        {
            self.rules.state = ActivityState::Unknown;
            ActivityState::Unknown
        } else {
            state
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ACTIVE: InputEvidence = InputEvidence {
        idle_for: Some(Duration::ZERO),
    };
    #[test]
    fn kernix_recurrence_is_independent_of_sample_rate() {
        let step = Duration::from_millis(100);
        let x = update(0.0, 0.9, step).unwrap();
        assert!((update(x, 0.9, step).unwrap() - update(0.0, 0.9, step * 2).unwrap()).abs() < 1e-5);
    }
    #[test]
    fn sparse_or_ambiguous_evidence_cannot_carry_activity() {
        let now = Instant::now();
        let mut c = TemporalClassifier::default();
        for (ms, n, score, input, expected) in [
            (0, 1, Some(0.95), ACTIVE, ActivityState::Unknown),
            (500, 1, Some(0.95), ACTIVE, ActivityState::Working),
            (
                600,
                0,
                None,
                InputEvidence::default(),
                ActivityState::Unknown,
            ),
            (700, 2, Some(0.95), ACTIVE, ActivityState::Unknown),
            (800, 1, Some(0.95), ACTIVE, ActivityState::Unknown),
            (1300, 1, Some(0.95), ACTIVE, ActivityState::Working),
            (1400, 1, Some(f32::NAN), ACTIVE, ActivityState::Unknown),
            (1500, 0, None, ACTIVE, ActivityState::Unknown),
            (61000, 0, None, ACTIVE, ActivityState::Unknown),
        ] {
            assert_eq!(
                c.classify(now + Duration::from_millis(ms), n, score, input),
                expected
            );
        }
    }
    #[test]
    fn weak_return_needs_consistent_support() {
        let mut c = TemporalClassifier::default();
        let t = Instant::now();
        c.classify(t, 0, None, ACTIVE);
        c.classify(t + Duration::from_millis(10), 1, Some(0.61), ACTIVE);
        assert_eq!(
            c.classify(t + Duration::from_millis(420), 1, Some(0.61), ACTIVE),
            ActivityState::Unknown
        );
        assert_eq!(
            c.classify(t + Duration::from_secs(1), 1, Some(0.85), ACTIVE),
            ActivityState::Working
        );
    }
}
