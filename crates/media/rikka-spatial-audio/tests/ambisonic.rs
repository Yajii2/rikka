use glam::Vec3;
use rikka_spatial_audio::{AMBISONIC_CHANNELS, AmbisonicVoice, Input, QUANTUM, SpatialPlacement};

use crate::synthetic::noise;

const PIECES: [usize; 4] = [3, 128, 61, 90];

fn steady(position: Vec3) -> [f32; AMBISONIC_CHANNELS] {
    let mut voice = AmbisonicVoice::new();
    let input = vec![1.0; QUANTUM];
    let mut output = vec![0.0; QUANTUM * AMBISONIC_CHANNELS];
    let placement = SpatialPlacement {
        position,
        ..SpatialPlacement::default()
    };
    voice.mix(Input::Mono(&input), &mut output, &placement);
    std::array::from_fn(|channel| output[(QUANTUM - 1) * AMBISONIC_CHANNELS + channel])
}

#[test]
fn sources_encode_into_ambix_channels() {
    let cases = [
        (Vec3::NEG_Z, [1.0, 0.0, 0.0, 1.0]),
        (Vec3::Z, [1.0, 0.0, 0.0, -1.0]),
        (Vec3::NEG_X, [1.0, 1.0, 0.0, 0.0]),
        (Vec3::X, [1.0, -1.0, 0.0, 0.0]),
        (Vec3::Y, [1.0, 0.0, 1.0, 0.0]),
        (Vec3::NEG_Y, [1.0, 0.0, -1.0, 0.0]),
    ];
    for (position, expected) in cases {
        let found = steady(position);
        for (found, expected) in found.iter().zip(expected) {
            assert!(
                (found - expected).abs() < 1e-6,
                "{position}: {found} {expected}"
            );
        }
    }
}

#[test]
fn distant_sources_fade_in_every_channel() {
    let near = steady(Vec3::new(0.0, 0.0, -1.0));
    let far = steady(Vec3::new(0.0, 0.0, -4.0));
    assert!((far[0] - near[0] / 4.0).abs() < 1e-6);
    assert!((far[3] - near[3] / 4.0).abs() < 1e-6);
}

#[test]
fn ambisonic_output_is_independent_of_how_calls_split_the_input() {
    let frames = QUANTUM * 12 + 9;
    let input = noise(frames);
    let placement = |frame: usize| {
        let angle = (frame / QUANTUM) as f32 * 0.4;
        SpatialPlacement {
            position: Vec3::new(angle.sin(), 0.3, -angle.cos()) * 2.0,
            ..SpatialPlacement::default()
        }
    };
    let mut whole = AmbisonicVoice::new();
    let mut expected = vec![0.0; frames * AMBISONIC_CHANNELS];
    for (index, (input, output)) in input
        .chunks(QUANTUM)
        .zip(expected.chunks_mut(QUANTUM * AMBISONIC_CHANNELS))
        .enumerate()
    {
        whole.mix(Input::Mono(input), output, &placement(index * QUANTUM));
    }
    let mut split = AmbisonicVoice::new();
    let mut found = vec![0.0; frames * AMBISONIC_CHANNELS];
    let mut frame = 0;
    for piece in PIECES.iter().cycle() {
        if frame == frames {
            break;
        }
        let end = (frame + piece)
            .min(frames)
            .min((frame / QUANTUM + 1) * QUANTUM);
        split.mix(
            Input::Mono(&input[frame..end]),
            &mut found[frame * AMBISONIC_CHANNELS..end * AMBISONIC_CHANNELS],
            &placement(frame),
        );
        frame = end;
    }
    assert_eq!(found, expected);
}
