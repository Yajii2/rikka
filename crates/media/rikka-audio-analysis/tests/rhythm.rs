use rikka_audio_analysis::Rhythm;

use crate::signal::clicks;

#[test]
fn a_click_track_gives_its_tempo_and_beats() {
    for (bpm, rate) in [(120.0, 44_100), (96.0, 48_000)] {
        let samples = clicks(20.0, bpm, rate);
        let mut rhythm = Rhythm::new(1, rate).expect("a tracker");
        rhythm.push(&samples);
        let tempo = rhythm.finish();

        let found = tempo.bpm.expect("a tempo");
        assert!((found - bpm).abs() < 1.5, "{bpm}: {found}");
        let spacing = 60.0 / bpm;
        let near_click = |seconds: f32| {
            let into = seconds % spacing;
            into.min(spacing - into) < 0.05
        };
        assert!(
            tempo.beats.len() as f32 >= 20.0 / spacing - 3.0,
            "{bpm}: {:?}",
            tempo.beats
        );
        assert!(
            tempo
                .beats
                .iter()
                .all(|beat| near_click(beat.as_secs_f32())),
            "{bpm}: {:?}",
            tempo.beats
        );
        assert!(
            tempo
                .onsets
                .iter()
                .all(|onset| near_click(onset.as_secs_f32())),
            "{bpm}: {:?}",
            tempo.onsets
        );
    }
}

#[test]
fn silence_has_no_tempo() {
    let mut rhythm = Rhythm::new(2, 48_000).expect("a tracker");
    rhythm.push(&vec![0.0; 48_000 * 2 * 10]);
    assert_eq!(rhythm.finish().bpm, None);
}
