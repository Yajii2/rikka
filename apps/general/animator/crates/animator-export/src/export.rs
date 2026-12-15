use std::ops::RangeInclusive;

use animator_cast::Resolution;
use animator_panorama::{EYE_DISTANCE, Packing, Panorama, Rig};
use animator_transport::{MIX_CHANNELS, MixLayout};
use rikka_video::{Spherical, SphericalProjection, StereoPacking};

use crate::encoding::Encoding;

const MILLIMETRES: f32 = 1000.0;

pub const EYE_DISTANCES: RangeInclusive<u8> = 50..=80;

pub const PROJECTIONS: [(Option<Panorama>, &str); 4] = [
    (None, "standard"),
    (Some(Panorama::Mono), "360"),
    (Some(Panorama::Stereo), "360-3d"),
    (Some(Panorama::Vr180), "vr180"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Projection {
    pub panorama: Option<Panorama>,
    pub width: u32,
    pub eye_distance_mm: u8,
}

impl Projection {
    #[must_use]
    pub fn sphere(self) -> Option<Sphere> {
        Some(Sphere {
            panorama: self.panorama?,
            eye_distance_mm: self.eye_distance_mm,
        })
    }

    #[must_use]
    pub fn resolution(self) -> Option<Resolution> {
        let frame = self.panorama?.frame(self.width);
        Resolution::new(frame.width, frame.height)
    }

    #[must_use]
    pub fn choose(self, panorama: Option<Panorama>) -> Projection {
        let width = match panorama {
            Some(panorama) if !panorama.widths().contains(&self.width) => panorama.widths()[0],
            _ => self.width,
        };
        Projection {
            panorama,
            width,
            ..self
        }
    }
}

impl Default for Projection {
    fn default() -> Self {
        Self {
            panorama: None,
            width: Panorama::Mono.widths()[0],
            eye_distance_mm: Sphere::default().eye_distance_mm,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sphere {
    pub panorama: Panorama,
    pub eye_distance_mm: u8,
}

impl Sphere {
    #[must_use]
    pub fn eye_distance(self) -> f32 {
        f32::from(self.eye_distance_mm) / MILLIMETRES
    }

    #[must_use]
    pub fn rig(self, width: u32) -> Rig {
        Rig::new(self.panorama, width, self.eye_distance())
    }

    #[must_use]
    pub fn spherical(self) -> Spherical {
        let projection = match self.panorama.is_full_circle() {
            true => SphericalProjection::Equirectangular,
            false => SphericalProjection::HalfEquirectangular,
        };
        let stereo = match self.panorama.packing() {
            Packing::Mono => StereoPacking::Mono,
            Packing::TopBottom => StereoPacking::TopBottom,
            Packing::SideBySide => StereoPacking::SideBySide,
        };
        Spherical { projection, stereo }
    }
}

impl Default for Sphere {
    fn default() -> Self {
        Self {
            panorama: Panorama::Mono,
            eye_distance_mm: (EYE_DISTANCE * MILLIMETRES).round() as u8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub resolution: Resolution,
    pub encoding: Encoding,
    pub first: u32,
    pub last: u32,
    pub sphere: Option<Sphere>,
}

impl Export {
    #[must_use]
    pub fn mix_layout(&self) -> MixLayout {
        mix_layout(self.sphere.is_some())
    }
}

pub(crate) fn sound_bitrate(layout: MixLayout, stereo_kbps: u32) -> u32 {
    stereo_kbps * u32::from(layout.channels()) / u32::from(MIX_CHANNELS)
}

#[must_use]
pub fn mix_layout(spherical: bool) -> MixLayout {
    match spherical {
        true => MixLayout::Ambisonic,
        false => MixLayout::Stereo,
    }
}
