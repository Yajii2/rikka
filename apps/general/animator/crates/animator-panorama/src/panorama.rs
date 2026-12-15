use std::f32::consts::{PI, TAU};

use rikka_types::PixelSize;

pub const EYE_DISTANCE: f32 = 0.064;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panorama {
    Mono,
    Stereo,
    Vr180,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Packing {
    Mono,
    TopBottom,
    SideBySide,
}

impl Panorama {
    pub const ALL: [Panorama; 3] = [Panorama::Mono, Panorama::Stereo, Panorama::Vr180];

    #[must_use]
    pub fn packing(self) -> Packing {
        match self {
            Panorama::Mono => Packing::Mono,
            Panorama::Stereo => Packing::TopBottom,
            Panorama::Vr180 => Packing::SideBySide,
        }
    }

    #[must_use]
    pub fn is_stereo(self) -> bool {
        self.packing() != Packing::Mono
    }

    #[must_use]
    pub fn is_full_circle(self) -> bool {
        self != Panorama::Vr180
    }

    #[must_use]
    pub fn span(self) -> f32 {
        match self.is_full_circle() {
            true => TAU,
            false => PI,
        }
    }

    #[must_use]
    pub fn widths(self) -> &'static [u32] {
        match self {
            Panorama::Mono | Panorama::Vr180 => &[3840, 5760, 7680],
            Panorama::Stereo => &[3840, 5120, 5760],
        }
    }

    #[must_use]
    pub fn frame(self, width: u32) -> PixelSize {
        let width = width.max(4).next_multiple_of(4);
        match self.packing() {
            Packing::Mono | Packing::SideBySide => PixelSize::new(width, width / 2),
            Packing::TopBottom => PixelSize::new(width, width),
        }
    }

    #[must_use]
    pub fn eye(self, frame: PixelSize) -> PixelSize {
        match self.packing() {
            Packing::Mono => frame,
            Packing::TopBottom => PixelSize::new(frame.width, frame.height / 2),
            Packing::SideBySide => PixelSize::new(frame.width / 2, frame.height),
        }
    }
}
