use std::time::Duration;

use video_editor_analysis::Detector;

const SIDE: u32 = 32;

fn frame(red: u8, green: u8, blue: u8, shift: u32) -> Vec<u8> {
    (0..SIDE * SIDE)
        .flat_map(|at| {
            let shade = (((at % SIDE) + shift) % SIDE) as u8;
            [
                red.saturating_add(shade),
                green.saturating_add(shade),
                blue.saturating_add(shade),
                255,
            ]
        })
        .collect()
}

#[test]
fn hard_cuts_split_shots_and_motion_does_not() {
    let mut detector = Detector::new();
    let colours = [(200, 20, 20), (20, 20, 200), (20, 180, 40)];
    for (red, green, blue) in colours {
        for shift in 0..30 {
            detector.push(&frame(red, green, blue, shift), SIDE, SIDE);
        }
    }
    let shots = detector.finish(30.0);

    assert_eq!(shots.cuts, vec![30, 60]);
    let spans = shots.spans();
    assert_eq!(spans.len(), 3);
    assert_eq!(spans[1], Duration::from_secs(1)..Duration::from_secs(2));
    assert_eq!(spans[2].end, Duration::from_secs(3));
}

#[test]
fn cuts_closer_than_half_a_second_are_one_shot() {
    let mut detector = Detector::new();
    for (index, colour) in [(200, 20, 20), (20, 20, 200)]
        .iter()
        .cycle()
        .take(40)
        .enumerate()
    {
        let (red, green, blue) = *colour;
        let repeats = if index == 0 { 30 } else { 2 };
        for _ in 0..repeats {
            detector.push(&frame(red, green, blue, 0), SIDE, SIDE);
        }
    }
    let shots = detector.finish(30.0);
    assert!(
        shots.cuts.windows(2).all(|pair| pair[1] - pair[0] >= 15),
        "{:?}",
        shots.cuts
    );
}
