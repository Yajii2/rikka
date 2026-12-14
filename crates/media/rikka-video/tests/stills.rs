use std::path::{Path, PathBuf};
use std::time::Duration;

use rikka_image::Image;
use rikka_types::Flow;
use rikka_video::{EncodeSpeed, EncoderBackend, EncoderConfig, Keyframes, Stills, VideoEncoder};

const WIDTH: u32 = 64;
const HEIGHT: u32 = 48;
const FPS: u32 = 10;
const FRAMES: u32 = 60;

fn level(index: u32) -> u8 {
    (16 + index * 3) as u8
}

fn index_of(image: &Image) -> u32 {
    let pixels = image.rgba8();
    let middle = ((image.height() / 2 * image.width() + image.width() / 2) * 4) as usize;
    ((f64::from(pixels[middle]) - 16.0) / 3.0).round() as u32
}

fn at(index: u32) -> Duration {
    Duration::from_millis(u64::from(index) * 1000 / u64::from(FPS))
}

fn greys(fps: u32) -> Option<(tempfile::TempDir, PathBuf)> {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("greys.mp4");
    let config = EncoderConfig::new(WIDTH, HEIGHT)
        .frame_rate(fps)
        .backend(EncoderBackend::Software)
        .speed(EncodeSpeed::Balanced)
        .quality(100);
    let Ok(mut encoder) = VideoEncoder::new(None, &path, config)
        .inspect_err(|error| eprintln!("skipping: nothing can encode here ({error})"))
    else {
        return None;
    };
    for index in 0..FRAMES {
        let value = level(index);
        encoder
            .push_frame(&[value, value, value, 255].repeat((WIDTH * HEIGHT) as usize))
            .expect("push frame");
    }
    encoder.finish().expect("finish");
    Some((directory, path))
}

fn opened(path: &Path) -> Stills {
    Stills::open(path).expect("stills open")
}

#[test]
fn keyframe_within_reach_is_preferred() {
    let Some((_directory, path)) = greys(FPS) else {
        return;
    };
    let keyframes = Keyframes::scan(&path).expect("keyframes");
    let Some(&keyframe) = keyframes.times().iter().find(|time| !time.is_zero()) else {
        return;
    };
    let mut stills = opened(&path);
    let requested_at = keyframe.saturating_sub(at(3));

    let still = stills.still(requested_at, at(5)).expect("a still");

    assert_eq!(still.pts, keyframe);
    assert_eq!(index_of(&still.image), (keyframe.as_millis() / 100) as u32);
    let exact = stills.still(requested_at, Duration::ZERO).expect("a still");
    assert_eq!(exact.pts, requested_at);
}

#[test]
fn sampling_mid_frame_sees_every_frame_once() {
    const RATE: u32 = 30;
    let Some((_directory, path)) = greys(RATE) else {
        return;
    };
    let frame = Duration::from_secs_f64(1.0 / f64::from(RATE));
    let mut seen = Vec::new();

    rikka_video::sample(&path)
        .starting_at(frame / 2)
        .every(frame)
        .each(|_, image| {
            seen.push(index_of(&image));
            Flow::Continue
        })
        .expect("sample");

    assert_eq!(seen, (0..FRAMES).collect::<Vec<_>>());
}
