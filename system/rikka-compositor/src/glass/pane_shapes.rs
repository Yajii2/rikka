use std::sync::atomic::{AtomicU64, Ordering};

use rikka_compositor_geometry::{Logical, Rect, Region, Size};
use rikka_compositor_panes::read_panes;
use rikka_types::RoundedRect;

static NEXT_KEY: AtomicU64 = AtomicU64::new(1);

pub(crate) fn next_key() -> u64 {
    NEXT_KEY.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Default)]
pub(crate) struct RegionShapes {
    region: Vec<Rect<i32, Logical>>,
    over: Size<i32, Logical>,
    shapes: Vec<RoundedRect>,
}

impl RegionShapes {
    pub(crate) fn read(
        &mut self,
        region: Option<&Region<Logical>>,
        size: Size<i32, Logical>,
    ) -> &[RoundedRect] {
        match region {
            Some(region) => {
                if self.over != size || !region.iter().eq(self.region.iter().copied()) {
                    self.region.clear();
                    self.region.extend(region.iter());
                    self.over = size;
                    self.shapes.clear();
                    read_panes(region, size, |shape| self.shapes.push(shape));
                }
            }
            None => {
                self.region.clear();
                self.shapes.clear();
            }
        }
        &self.shapes
    }

    fn held(&self) -> &[RoundedRect] {
        &self.shapes
    }
}

#[derive(Debug, Default)]
pub(super) struct PaneShapes {
    read: RegionShapes,
    keys: Vec<u64>,
}

impl PaneShapes {
    pub(super) fn panes(
        &mut self,
        region: &Region<Logical>,
        size: Size<i32, Logical>,
    ) -> impl Iterator<Item = (u64, RoundedRect)> + '_ {
        let count = self.read.read(Some(region), size).len();
        self.keys.resize_with(count, next_key);
        self.held()
    }

    pub(super) fn held(&self) -> impl Iterator<Item = (u64, RoundedRect)> + '_ {
        std::iter::zip(self.keys.iter().copied(), self.read.held().iter().copied())
    }
}
