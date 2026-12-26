use attent_activity::{ActivityState, Observation, Tracker};

fn main() -> Result<(), &'static str> {
    let mut tracker = Tracker::new();
    for i in 0..=60 {
        let ms = i * 500;
        let signal = Observation {
            faces: Some(if i < 38 { 1 } else { 0 }),
            face_score: (i < 38).then_some(0.94),
            idle_ms: Some(if i < 10 { 20 } else { (i - 10) * 500 }),
            speech: Some((12..21).contains(&i)),
            nearby_phone: (22..32).contains(&i).then_some(0.72),
            reading: (32..38).contains(&i),
        };
        let previous = tracker.state();
        let state = tracker.observe(ms, signal)?;
        if previous != state {
            println!("{ms:>6} ms  {state:?}");
        }
    }
    let totals = tracker.totals_at(30000)?;
    for state in ActivityState::ALL {
        println!("{state:?}: {} ms", totals.get(state));
    }
    assert_eq!(totals.elapsed_ms(), 30000);
    Ok(())
}
