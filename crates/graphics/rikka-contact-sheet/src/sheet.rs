use rikka_image::{Image, Png};

use crate::canvas::{Canvas, Corner};
use crate::error::{Error, Result};

pub const MAX_SIDE: u32 = 1568;
pub const MAX_PATCHES: u32 = 1568;
pub const PATCH: u32 = 28;
pub const GAP: u32 = 4;

const BACKGROUND: [u8; 4] = [32, 32, 32, 255];
const LABEL_SIZE: f32 = 13.0;
const LIKED_ASPECT: f64 = 1.5;
const SMALLEST: u32 = 16;

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub label: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub columns: u32,
    pub rows: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContactSheet {
    tiles: Vec<Tile>,
    columns: u32,
}

#[must_use]
pub fn tile_size(count: usize, aspect: f64, widest: u32) -> Layout {
    let count = count.max(1) as u32;
    let aspect = match aspect.is_finite() && aspect > 0.0 {
        true => aspect,
        false => 1.0,
    };
    let columns = (1..=count)
        .min_by(|one, other| {
            let off = |columns: u32| {
                let rows = count.div_ceil(columns);
                ((f64::from(columns) * aspect / f64::from(rows)) / LIKED_ASPECT)
                    .ln()
                    .abs()
            };
            off(*one).total_cmp(&off(*other))
        })
        .unwrap_or(1);
    let rows = count.div_ceil(columns);
    let fits = |width: u32| {
        let height = (f64::from(width) / aspect).round().max(1.0) as u32;
        let across = columns * width + (columns - 1) * GAP;
        let down = rows * height + (rows - 1) * GAP;
        across <= MAX_SIDE
            && down <= MAX_SIDE
            && across.div_ceil(PATCH) * down.div_ceil(PATCH) <= MAX_PATCHES
    };
    let mut width = widest.max(SMALLEST);
    while width > SMALLEST && !fits(width) {
        width -= 1;
    }
    Layout {
        columns,
        rows,
        width,
        height: (f64::from(width) / aspect).round().max(1.0) as u32,
    }
}

impl ContactSheet {
    #[must_use]
    pub fn new(tiles: Vec<Tile>, columns: u32) -> ContactSheet {
        ContactSheet {
            columns: columns.clamp(1, tiles.len().max(1) as u32),
            tiles,
        }
    }

    pub fn png(&self) -> Result<Vec<u8>> {
        if self.tiles.is_empty() {
            return Err(Error::Empty);
        }
        for tile in &self.tiles {
            let expected = tile.width as usize * tile.height as usize * 4;
            if tile.rgba.len() != expected {
                return Err(Error::Size {
                    width: tile.width,
                    height: tile.height,
                    expected,
                    found: tile.rgba.len(),
                });
            }
        }
        let cell_width = self.tiles.iter().map(|tile| tile.width).max().unwrap_or(1);
        let cell_height = self.tiles.iter().map(|tile| tile.height).max().unwrap_or(1);
        let rows = (self.tiles.len() as u32).div_ceil(self.columns);
        let across = self.columns * cell_width + (self.columns - 1) * GAP;
        let down = rows * cell_height + (rows - 1) * GAP;
        let mut rgba: Vec<u8> = BACKGROUND
            .iter()
            .copied()
            .cycle()
            .take(across as usize * down as usize * 4)
            .collect();
        let mut labels = Vec::new();
        for (index, tile) in self.tiles.iter().enumerate() {
            let index = index as u32;
            let cell_left = (index % self.columns) * (cell_width + GAP);
            let cell_top = (index / self.columns) * (cell_height + GAP);
            let left = cell_left + (cell_width - tile.width) / 2;
            let top = cell_top + (cell_height - tile.height) / 2;
            let row_bytes = tile.width as usize * 4;
            for line in 0..tile.height {
                let from = line as usize * row_bytes;
                let into = (((top + line) * across + left) * 4) as usize;
                rgba[into..into + row_bytes].copy_from_slice(&tile.rgba[from..from + row_bytes]);
            }
            if let Some(label) = &tile.label {
                labels.push((label, i64::from(left), i64::from(top + tile.height)));
            }
        }
        let mut canvas = Canvas::new(&mut rgba, across, down)?;
        for (label, left, bottom) in labels {
            canvas.label(label, LABEL_SIZE, left, bottom, Corner::BottomLeft);
        }
        Ok(Image::from_rgba8(across, down, rgba)?.encode(Png)?)
    }
}
