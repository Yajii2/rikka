use std::path::Path;

use rikka_video::{
    AudioConfig, EncodeSpeed, EncoderBackend, EncoderConfig, Error, Spherical, SphericalProjection,
    StereoPacking, VideoEncoder, first_frame,
};

const WIDTH: u32 = 64;
const HEIGHT: u32 = 48;

fn config() -> EncoderConfig {
    EncoderConfig::new(WIDTH, HEIGHT)
        .frame_rate(10)
        .backend(EncoderBackend::Software)
        .speed(EncodeSpeed::Fastest)
}

fn grey() -> Vec<u8> {
    [128, 128, 128, 255].repeat((WIDTH * HEIGHT) as usize)
}

fn encoder(path: &Path, config: EncoderConfig) -> Option<VideoEncoder> {
    VideoEncoder::new(None, path, config)
        .inspect_err(|error| eprintln!("skipping: nothing can encode here ({error})"))
        .ok()
}

#[test]
fn unwritable_destination_leaves_no_file() {
    let folder = tempfile::tempdir().unwrap();
    let probe = folder.path().join("probe.mp4");
    if encoder(&probe, config()).is_none() {
        return;
    }

    let missing = folder.path().join("missing").join("Screencast.mp4");
    let refused = VideoEncoder::new(None, &missing, config().audio(AudioConfig::new(48_000, 2)));
    assert!(
        matches!(refused, Err(Error::Av { .. })),
        "{:?}",
        refused.err()
    );
    assert!(!missing.exists());
}

#[test]
fn wrong_size_frame_rejected_recording_finishes() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("short.mp4");
    let Some(mut encoder) = encoder(&path, config()) else {
        return;
    };

    encoder.push_frame(&grey()).expect("a whole frame");
    assert!(encoder.push_frame(&grey()[4..]).is_err());
    encoder
        .push_frame(&grey())
        .expect("a whole frame after a refused one");
    let encoded = encoder.finish().expect("finish");
    assert_eq!(encoded.frames, 2);
    assert_eq!(
        first_frame(&path).expect("a playable file").dimensions(),
        (WIDTH, HEIGHT)
    );
}

#[test]
fn fast_start_puts_index_first() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("streamable.mp4");
    let Some(mut encoder) = encoder(&path, config().fast_start()) else {
        return;
    };
    for _ in 0..3 {
        encoder.push_frame(&grey()).expect("a frame");
    }
    encoder.finish().expect("finish");

    let bytes = std::fs::read(&path).expect("the movie was written");
    let at = |tag: &[u8]| bytes.windows(4).position(|window| window == tag);
    let (contents, pictures) = (at(b"moov"), at(b"mdat"));
    assert!(contents.is_some() && pictures.is_some());
    assert!(
        contents < pictures,
        "moov {contents:?} after mdat {pictures:?}"
    );
}

#[test]
fn vr_videos_carry_spherical_and_ambisonic_boxes() {
    const OPUS_FAMILY_AT: usize = 14;
    let cases = [
        (
            SphericalProjection::Equirectangular,
            StereoPacking::Mono,
            false,
        ),
        (
            SphericalProjection::Equirectangular,
            StereoPacking::TopBottom,
            true,
        ),
        (
            SphericalProjection::HalfEquirectangular,
            StereoPacking::SideBySide,
            true,
        ),
    ];
    let folder = tempfile::tempdir().unwrap();
    for (index, (projection, stereo, packed)) in cases.into_iter().enumerate() {
        let path = folder.path().join(format!("sphere-{index}.mp4"));
        let config = config()
            .spherical(Spherical { projection, stereo })
            .audio(AudioConfig::ambisonic(48_000, true));
        let Some(mut encoder) = encoder(&path, config) else {
            return;
        };
        for _ in 0..3 {
            encoder.push_frame(&grey()).expect("a frame");
            encoder.push_audio(&[0.1; 4_800 * 6]).expect("sound");
        }
        encoder.finish().expect("finish");

        let bytes = std::fs::read(&path).expect("the movie was written");
        let at = |tag: &[u8]| bytes.windows(4).position(|window| window == tag);
        assert!(at(b"sv3d").is_some(), "{projection:?} has no sv3d box");
        assert_eq!(at(b"st3d").is_some(), packed, "{stereo:?}");
        assert!(at(b"SA3D").is_some(), "no SA3D box");
        let opus = at(b"dOps").expect("an Opus sound track");
        assert_eq!(bytes[opus + OPUS_FAMILY_AT], 2, "ambisonic channel mapping");
        assert_eq!(
            first_frame(&path).expect("a playable file").dimensions(),
            (WIDTH, HEIGHT)
        );
    }
}

#[test]
fn quicktime_movies_refuse_spherical_video_and_ambisonic_sound() {
    let folder = tempfile::tempdir().unwrap();
    if encoder(&folder.path().join("probe.mp4"), config()).is_none() {
        return;
    }
    let spherical = Spherical {
        projection: SphericalProjection::Equirectangular,
        stereo: StereoPacking::Mono,
    };
    let configs = [
        config().spherical(spherical),
        config().audio(AudioConfig::ambisonic(48_000, false)),
    ];
    for config in configs {
        let refused = VideoEncoder::new(None, folder.path().join("sphere.mov"), config);
        assert!(
            matches!(refused, Err(Error::Unsupported(_))),
            "{:?}",
            refused.err()
        );
    }
}
