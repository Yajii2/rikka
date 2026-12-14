use std::time::Duration;

use rikka_audio_analysis::{Error, Loudness, Meter};

use crate::signal::{RATE, joined, silence, sine};

fn measured(channels: u16, samples: &[f32]) -> Loudness {
    let mut meter = Meter::new(channels, RATE).expect("a meter");
    for chunk in samples.chunks(4_801 * usize::from(channels)) {
        meter.push(chunk);
    }
    meter.finish()
}

fn near(value: Option<f32>, expected: f32, slack: f32) -> bool {
    value.is_some_and(|value| (value - expected).abs() <= slack)
}

#[test]
fn integrated_loudness_matches_the_reference_cases() {
    let cases: [(&str, Vec<f32>, f32); 3] = [
        ("1 kHz at -23 dBFS", sine(20.0, 1_000.0, -23.0, 2), -23.0),
        ("1 kHz at -33 dBFS", sine(20.0, 1_000.0, -33.0, 2), -33.0),
        (
            "-36, -23, -36 dBFS",
            joined(vec![
                sine(10.0, 1_000.0, -36.0, 2),
                sine(60.0, 1_000.0, -23.0, 2),
                sine(10.0, 1_000.0, -36.0, 2),
            ]),
            -23.0,
        ),
    ];
    for (name, samples, expected) in cases {
        let loudness = measured(2, &samples);
        assert!(
            near(loudness.integrated, expected, 0.1),
            "{name}: {:?}",
            loudness.integrated
        );
    }
}

#[test]
fn silence_is_gated_out() {
    let samples = joined(vec![sine(10.0, 1_000.0, -23.0, 2), silence(10.0, 2)]);
    let loudness = measured(2, &samples);
    assert!(near(loudness.integrated, -23.0, 0.1), "{loudness:?}");
    assert_eq!(measured(2, &silence(5.0, 2)).integrated, None);
}

#[test]
fn loudness_range_spans_two_levels() {
    let samples = joined(vec![
        sine(20.0, 1_000.0, -20.0, 2),
        sine(20.0, 1_000.0, -30.0, 2),
    ]);
    let loudness = measured(2, &samples);
    assert!(near(loudness.range, 10.0, 1.0), "{:?}", loudness.range);
    assert!(
        near(
            loudness.integrated_over(Duration::from_secs(25)..Duration::from_secs(40)),
            -30.0,
            0.2
        ),
        "{loudness:?}"
    );
}

#[test]
fn true_peak_finds_peaks_between_samples() {
    let quarter: Vec<f32> = (0..RATE as usize)
        .flat_map(|frame| {
            let phase =
                std::f32::consts::FRAC_PI_4 + std::f32::consts::FRAC_PI_2 * (frame % 4) as f32;
            [phase.sin(), phase.sin()]
        })
        .collect();
    let loudness = measured(2, &quarter);
    assert!(near(loudness.sample_peak, -3.01, 0.05), "{loudness:?}");
    assert!(near(loudness.true_peak, 0.0, 0.3), "{loudness:?}");
}

#[test]
fn meters_refuse_impossible_formats() {
    assert!(matches!(Meter::new(0, RATE), Err(Error::NoChannels)));
    assert!(matches!(Meter::new(2, 10), Err(Error::SampleRate(10))));
}
