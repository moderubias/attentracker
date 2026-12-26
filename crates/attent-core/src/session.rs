use serde::Serialize;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub elapsed_ms: u64,
    pub one_ms: u64,
    pub multiple_ms: u64,
    pub absent_ms: u64,
    pub unknown_ms: u64,
    pub input_ms: u64,
    pub skipped_frames: u64,
    pub dropped_previews: u64,
    pub samples: usize,
    pub median_ms: Option<f64>,
    pub p95_ms: Option<f64>,
    #[serde(skip)]
    clock: Option<Instant>,
    #[serde(skip)]
    evidence: Option<(usize, bool)>,
    #[serde(skip)]
    window: VecDeque<(Instant, f64)>,
}

impl Session {
    pub fn start(now: Instant) -> Self {
        Self {
            clock: Some(now),
            ..Self::default()
        }
    }

    fn advance(&mut self, now: Instant) {
        let Some(start) = self.clock else { return };
        let elapsed = now.saturating_duration_since(start).as_millis() as u64;
        let delta = elapsed.saturating_sub(self.elapsed_ms);
        // Long gaps and startup must not be interpreted as continued presence.
        let observed = if self.evidence.is_some() {
            delta.min(2000)
        } else {
            0
        };
        if let Some((count, input)) = self.evidence {
            match count {
                0 => self.absent_ms += observed,
                1 => self.one_ms += observed,
                _ => self.multiple_ms += observed,
            }
            if input {
                self.input_ms += observed;
            }
        }
        self.unknown_ms += delta - observed;
        self.elapsed_ms = elapsed;
    }

    pub fn observe(&mut self, now: Instant, count: usize, input: bool, latency: f64, skipped: u64) {
        self.advance(now);
        self.evidence = Some((count, input));
        self.skipped_frames += skipped;
        self.window.push_back((now, latency));
        while self.window.len() > 4096
            || self
                .window
                .front()
                .is_some_and(|(at, _)| now.saturating_duration_since(*at) > Duration::from_secs(30))
        {
            self.window.pop_front();
        }
    }

    pub fn finish(&mut self) {
        self.advance(Instant::now());
        self.window
            .retain(|(at, _)| at.elapsed() <= Duration::from_secs(30));
        self.clock = None;
    }

    pub fn summary(&mut self) {
        self.advance(Instant::now());
        let mut values: Vec<_> = self
            .window
            .drain(..)
            .filter(|(at, _)| self.clock.is_none() || at.elapsed() <= Duration::from_secs(30))
            .map(|(_, x)| x)
            .collect();
        values.sort_unstable_by(f64::total_cmp);
        self.samples = values.len();
        let quantile = |p: usize| {
            values
                .get((values.len() * p).div_ceil(100).saturating_sub(1))
                .copied()
        };
        self.median_ms = quantile(50);
        self.p95_ms = quantile(95);
    }
}

#[test]
fn gaps_do_not_count_as_presence() {
    let t = Instant::now();
    let mut s = Session::start(t);
    s.observe(t + Duration::from_secs(1), 1, true, 3., 0);
    s.observe(t + Duration::from_secs(11), 2, false, 5., 9);
    s.advance(t + Duration::from_secs(12));
    assert_eq!(
        (
            s.one_ms,
            s.multiple_ms,
            s.input_ms,
            s.unknown_ms,
            s.elapsed_ms
        ),
        (2000, 1000, 2000, 9000, 12000)
    );
}
