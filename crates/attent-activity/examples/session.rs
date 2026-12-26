use attent_activity::{ActivityState, Observation, Tracker};

fn main() -> Result<(), &'static str> {
    let mut tracker = Tracker::new();
    for i in 0..=180 {
        let ms = i * 500;
        let signal = Observation {
            faces: Some(match i {
                154..=157 => 2,
                158.. => 0,
                _ => 1,
            }),
            face_score: (i < 154).then_some(0.94),
            idle_ms: Some(if i < 10 { 20 } else { (i - 10) * 500 }),
            speech: Some((12..21).contains(&i)),
            nearby_phone: (22..32).contains(&i).then_some(0.72),
            reading: (32..128).contains(&i),
        };
        let previous = tracker.state();
        let state = tracker.observe(ms, signal)?;
        if previous != state {
            println!("{ms:>6} ms  {state:?}");
        }
    }
    let totals = tracker.totals_at(90000)?;
    for state in ActivityState::ALL {
        assert!(totals.get(state) > 0);
        println!("{state:?}: {} ms", totals.get(state));
    }
    assert_eq!(totals.elapsed_ms(), 90000);
    Ok(())
}
