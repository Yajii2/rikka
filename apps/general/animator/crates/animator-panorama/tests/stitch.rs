use std::f32::consts::{FRAC_PI_2, PI};

use animator_panorama::{EYE_DISTANCE, Packing, Panorama, Rig, Stitcher, Tile};
use glam::{Mat4, Vec3};

const WIDTH: u32 = 512;
const COLOUR_TOLERANCE: i32 = 2;

fn stitch(panorama: Panorama, paint: impl Fn(&Rig, &Tile) -> Vec<u8>) -> (Rig, Vec<u8>) {
    let rig = Rig::new(panorama, WIDTH, EYE_DISTANCE);
    let mut stitcher = Stitcher::new(rig.clone());
    for (index, tile) in rig.tiles().iter().enumerate() {
        stitcher.add(index, &paint(&rig, tile));
    }
    let mut frame = Vec::new();
    stitcher.finish(&mut frame);
    (rig, frame)
}

fn environment(direction: Vec3) -> [u8; 3] {
    let channel = |value: f32| ((value + 1.0) * 127.5).round() as u8;
    [
        channel(direction.x),
        channel(direction.y),
        channel(direction.z),
    ]
}

fn rendered(rig: &Rig, tile: &Tile) -> Vec<u8> {
    let side = rig.tile_size().width;
    let reach = (rig.field() / 2.0).tan();
    let placed = tile.view(Mat4::IDENTITY).inverse();
    let mut rgba = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let across = ((x as f32 + 0.5) / side as f32 * 2.0 - 1.0) * reach;
            let up = (1.0 - (y as f32 + 0.5) / side as f32 * 2.0) * reach;
            let direction = placed
                .transform_vector3(Vec3::new(across, up, -1.0))
                .normalize();
            rgba.extend(environment(direction));
            rgba.push(u8::MAX);
        }
    }
    rgba
}

fn eye_origins(panorama: Panorama, rig: &Rig) -> Vec<(u32, u32)> {
    let eye = panorama.eye(rig.frame());
    match panorama.packing() {
        Packing::Mono => vec![(0, 0)],
        Packing::TopBottom => vec![(0, 0), (0, eye.height)],
        Packing::SideBySide => vec![(0, 0), (eye.width, 0)],
    }
}

#[test]
fn every_pixel_is_wholly_covered() {
    const GREY: [u8; 4] = [37, 120, 250, u8::MAX];
    for panorama in Panorama::ALL {
        let (rig, frame) = stitch(panorama, |rig, _| {
            GREY.repeat((rig.tile_size().width * rig.tile_size().height) as usize)
        });
        let size = rig.frame();
        assert_eq!(frame.len(), (size.width * size.height * 4) as usize);
        for (index, pixel) in frame.as_chunks::<4>().0.iter().enumerate() {
            assert_eq!(*pixel, GREY, "{panorama:?} pixel {index}");
        }
    }
}

#[test]
fn stitched_frames_follow_the_equirectangular_directions() {
    for panorama in Panorama::ALL {
        let (rig, frame) = stitch(panorama, rendered);
        let eye = panorama.eye(rig.frame());
        let span = panorama.span();
        let width = rig.frame().width;
        for (left, top) in eye_origins(panorama, &rig) {
            for y in 0..eye.height {
                let pitch = FRAC_PI_2 - (y as f32 + 0.5) / eye.height as f32 * PI;
                for x in 0..eye.width {
                    let yaw = -span / 2.0 + (x as f32 + 0.5) / eye.width as f32 * span;
                    let direction = Vec3::new(
                        yaw.sin() * pitch.cos(),
                        pitch.sin(),
                        -yaw.cos() * pitch.cos(),
                    );
                    let at = (((top + y) * width + left + x) * 4) as usize;
                    let expected = environment(direction);
                    for channel in 0..3 {
                        let difference =
                            i32::from(frame[at + channel]) - i32::from(expected[channel]);
                        assert!(
                            difference.abs() <= COLOUR_TOLERANCE,
                            "{panorama:?} ({x}, {y}) from ({left}, {top}): {:?} against {expected:?}",
                            &frame[at..at + 3]
                        );
                    }
                }
            }
        }
    }
}
