use std::time::Duration;

use rikka_audio_analysis::Metering;

use crate::signal::{RATE, joined, silence, sine};

#[test]
fn quiet_stretches_longer_than_the_shortest_are_found() {
    let samples = joined(vec![
        sine(1.0, 440.0, -12.0, 2),
        silence(0.5, 2),
        sine(1.0, 440.0, -12.0, 2),
        silence(0.1, 2),
        sine(0.5, 440.0, -12.0, 2),
        sine(1.0, 440.0, -60.0, 2),
    ]);
    let mut metering = Metering::new(2, RATE).expect("a meter");
    metering.push(&samples);
    let levels = metering.finish();
    let found: Vec<(f32, f32)> = levels
        .silences(-45.0, Duration::from_millis(300))
        .into_iter()
        .map(|silence| (silence.start.as_secs_f32(), silence.end.as_secs_f32()))
        .collect();

    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        (found[0].0 - 1.0).abs() < 0.02 && (found[0].1 - 1.5).abs() < 0.02,
        "{found:?}"
    );
    assert!(
        (found[1].0 - 3.1).abs() < 0.02 && (found[1].1 - 4.1).abs() < 0.02,
        "{found:?}"
    );
    assert_eq!(levels.silences(-80.0, Duration::from_millis(300)).len(), 1);
    let loudest = levels
        .loudest_in(Duration::ZERO..Duration::from_secs(1))
        .expect("a level");
    assert!((loudest - -15.0).abs() < 0.5, "{loudest}");
}
