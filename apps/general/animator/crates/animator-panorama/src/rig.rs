use std::f32::consts::{FRAC_PI_2, PI};

use glam::camera::rh::view::look_to_mat4;
use glam::{Mat3, Mat4, Vec3};
use rikka_types::PixelSize;

use crate::panorama::Panorama;

const FIELD_DEGREES: f32 = 50.0;
const BAND_DEGREES: f32 = 30.0;
const FEATHER_DEGREES: f32 = 2.5;
const STEREO_SLIT_DEGREES: f32 = 10.0;
const MONO_SLIT_DEGREES: f32 = 30.0;
const FULL_STEREO_LATITUDE_DEGREES: f32 = 30.0;
const LEVEL_EPSILON: f32 = 1e-4;

pub(crate) const BANDS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Eye {
    Centre,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Band { row: usize, column: usize },
    South,
    North,
}

impl Place {
    pub(crate) fn region(self) -> usize {
        match self {
            Place::South => 0,
            Place::Band { row, .. } => row + 1,
            Place::North => BANDS + 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    eye: Eye,
    place: Place,
    turn: Mat3,
    position: Vec3,
}

impl Tile {
    fn new(eye: Eye, place: Place, yaw: f32, pitch: f32, position: Vec3) -> Tile {
        Tile {
            eye,
            place,
            turn: Mat3::from_rotation_y(-yaw) * Mat3::from_rotation_x(pitch),
            position,
        }
    }

    #[must_use]
    pub fn eye(&self) -> Eye {
        self.eye
    }

    #[must_use]
    pub fn view(&self, levelled: Mat4) -> Mat4 {
        Mat4::from_mat3(self.turn.transpose()) * Mat4::from_translation(-self.position) * levelled
    }

    pub(crate) fn place(&self) -> Place {
        self.place
    }

    pub(crate) fn turn(&self) -> Mat3 {
        self.turn
    }
}

#[derive(Clone, Debug)]
pub struct Rig {
    panorama: Panorama,
    frame: PixelSize,
    slit: f32,
    columns: usize,
    side: u32,
    tiles: Vec<Tile>,
}

impl Rig {
    #[must_use]
    pub fn new(panorama: Panorama, width: u32, eye_distance: f32) -> Rig {
        let frame = panorama.frame(width);
        let slit = match panorama.is_stereo() {
            true => STEREO_SLIT_DEGREES,
            false => MONO_SLIT_DEGREES,
        }
        .to_radians();
        let columns = (panorama.span() / slit).round() as usize;
        let per_radian = panorama.eye(frame).height as f32 / PI;
        let side = ((2.0 * per_radian * (field() / 2.0).tan()).ceil() as u32).next_multiple_of(2);
        let eyes: &[Eye] = match panorama.is_stereo() {
            true => &[Eye::Left, Eye::Right],
            false => &[Eye::Centre],
        };
        let half = eye_distance.max(0.0) / 2.0;
        let mut tiles = Vec::with_capacity(eyes.len() * BANDS * columns + 2);
        for &eye in eyes {
            let side = match eye {
                Eye::Centre => 0.0,
                Eye::Left => -half,
                Eye::Right => half,
            };
            for row in 0..BANDS {
                let pitch = band_centre(row);
                let spread = side * stereo_scale(pitch);
                for column in 0..columns {
                    let yaw = column_centre(panorama, slit, column);
                    let position = spread * Vec3::new(yaw.cos(), 0.0, yaw.sin());
                    tiles.push(Tile::new(
                        eye,
                        Place::Band { row, column },
                        yaw,
                        pitch,
                        position,
                    ));
                }
            }
        }
        tiles.push(Tile::new(
            Eye::Centre,
            Place::South,
            0.0,
            -FRAC_PI_2,
            Vec3::ZERO,
        ));
        tiles.push(Tile::new(
            Eye::Centre,
            Place::North,
            0.0,
            FRAC_PI_2,
            Vec3::ZERO,
        ));
        Rig {
            panorama,
            frame,
            slit,
            columns,
            side,
            tiles,
        }
    }

    #[must_use]
    pub fn panorama(&self) -> Panorama {
        self.panorama
    }

    #[must_use]
    pub fn frame(&self) -> PixelSize {
        self.frame
    }

    #[must_use]
    pub fn tile_size(&self) -> PixelSize {
        PixelSize::new(self.side, self.side)
    }

    #[must_use]
    pub fn field(&self) -> f32 {
        field()
    }

    #[must_use]
    pub fn tiles(&self) -> &[Tile] {
        &self.tiles
    }

    pub(crate) fn slit(&self) -> f32 {
        self.slit
    }

    pub(crate) fn columns(&self) -> usize {
        self.columns
    }
}

#[must_use]
pub fn levelled(view: Mat4) -> Mat4 {
    let placed = view.inverse();
    let forward = -placed.z_axis.truncate();
    let up = placed.y_axis.truncate();
    let flat = |direction: Vec3| Vec3::new(direction.x, 0.0, direction.z);
    let heading = match flat(forward).length_squared() > LEVEL_EPSILON {
        true => flat(forward).normalize(),
        false => (-forward.y.signum() * flat(up))
            .try_normalize()
            .unwrap_or(Vec3::NEG_Z),
    };
    look_to_mat4(placed.w_axis.truncate(), heading, Vec3::Y)
}

pub(crate) fn field() -> f32 {
    FIELD_DEGREES.to_radians()
}

pub(crate) fn band() -> f32 {
    BAND_DEGREES.to_radians()
}

pub(crate) fn feather() -> f32 {
    FEATHER_DEGREES.to_radians()
}

pub(crate) fn cap() -> f32 {
    band() * BANDS as f32 / 2.0
}

fn band_centre(row: usize) -> f32 {
    (row as f32 - (BANDS / 2) as f32) * band()
}

fn column_centre(panorama: Panorama, slit: f32, column: usize) -> f32 {
    match panorama.is_full_circle() {
        true => column as f32 * slit,
        false => -FRAC_PI_2 + (column as f32 + 0.5) * slit,
    }
}

fn stereo_scale(pitch: f32) -> f32 {
    let full = FULL_STEREO_LATITUDE_DEGREES.to_radians();
    ((FRAC_PI_2 - pitch.abs()) / (FRAC_PI_2 - full)).clamp(0.0, 1.0)
}
