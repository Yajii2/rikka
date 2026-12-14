use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use rikka_audio_decode::{WavDepth, WavWriter};
use video_editor_analysis::{Analyses, Hearing, hear};

const RATE: u32 = 48_000;

fn write_tone_then_silence(path: &Path) {
    let mut writer = WavWriter::create(path, RATE, 2, WavDepth::Float32).expect("a wav");
    let tone: Vec<f32> = (0..RATE * 2)
        .flat_map(|frame| {
            let value =
                0.1 * (2.0 * std::f32::consts::PI * 1_000.0 * frame as f32 / RATE as f32).sin();
            [value, value]
        })
        .collect();
    writer.write(&tone).expect("the tone");
    writer
        .write(&vec![0.0; RATE as usize * 2])
        .expect("the silence");
    writer.finish().expect("finished");
}

fn assert_heard(hearing: &Hearing) {
    let tone = hearing
        .loudness
        .integrated_over(Duration::ZERO..Duration::from_secs(2))
        .expect("a loudness");
    assert!((tone - -20.0).abs() < 0.1, "{tone}");
    let whole = hearing.loudness.integrated.expect("a loudness");
    assert!(whole < tone && whole > tone - 0.5, "{whole}");
    let silences = hearing.levels.silences(-50.0, Duration::from_millis(300));
    assert_eq!(silences.len(), 1, "{silences:?}");
    assert!(
        (silences[0].start.as_secs_f32() - 2.0).abs() < 0.02,
        "{silences:?}"
    );
    assert!((hearing.duration.as_secs_f32() - 3.0).abs() < 0.01);
}

#[test]
fn sound_is_measured_and_cached() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join("tone.wav");
    write_tone_then_silence(&path);
    let heard = hear(&path, &|| false).expect("hearing");
    assert_heard(&heard);

    let cache = folder.path().join("cache");
    let ask = |analyses: &Analyses| {
        let (sender, answer) = mpsc::channel();
        analyses.hearing(&path, move |result| {
            let _ = sender.send(result);
        });
        answer
            .recv_timeout(Duration::from_secs(30))
            .expect("an answer")
            .expect("a hearing")
    };
    let first = Analyses::new(Some(cache.clone())).expect("analyses");
    let fresh = ask(&first);
    assert!(first.has_hearing(&path));
    assert_eq!(*fresh, heard);
    drop(first);

    let second = Analyses::new(Some(cache)).expect("analyses");
    let cached = ask(&second);
    assert_eq!(cached.loudness.energies(), heard.loudness.energies());
    assert_eq!(cached.levels, heard.levels);
    assert_eq!(cached.tempo, heard.tempo);
}
