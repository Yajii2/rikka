use std::fmt;

use rikka_text::{GlyphKind, GlyphRaster, TextSpec, Wrap};

use crate::error::{Error, Result};

const PAD: i64 = 3;
const BACKDROP: [u8; 3] = [0, 0, 0];
const BACKDROP_ALPHA: f32 = 0.65;
const INK: [u8; 3] = [255, 255, 255];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    BottomLeft,
}

pub struct Canvas<'a> {
    pixels: Pixels<'a>,
    raster: GlyphRaster,
}

struct Pixels<'a> {
    rgba: &'a mut [u8],
    width: u32,
    height: u32,
}

impl Pixels<'_> {
    fn blend(&mut self, x: i64, y: i64, color: [u8; 3], alpha: f32) {
        if x < 0 || y < 0 || x >= i64::from(self.width) || y >= i64::from(self.height) {
            return;
        }
        let at = (y as usize * self.width as usize + x as usize) * 4;
        for (channel, laid) in self.rgba[at..at + 3].iter_mut().zip(color) {
            *channel =
                (f32::from(*channel) * (1.0 - alpha) + f32::from(laid) * alpha).round() as u8;
        }
    }

    fn fill(&mut self, left: i64, top: i64, width: i64, height: i64, color: [u8; 3], alpha: f32) {
        for y in top..top + height {
            for x in left..left + width {
                self.blend(x, y, color, alpha);
            }
        }
    }
}

impl<'a> Canvas<'a> {
    pub fn new(rgba: &'a mut [u8], width: u32, height: u32) -> Result<Canvas<'a>> {
        let expected = width as usize * height as usize * 4;
        if rgba.len() != expected {
            return Err(Error::Size {
                width,
                height,
                expected,
                found: rgba.len(),
            });
        }
        Ok(Canvas {
            pixels: Pixels {
                rgba,
                width,
                height,
            },
            raster: GlyphRaster::new(),
        })
    }

    pub fn blend(&mut self, x: i64, y: i64, color: [u8; 3], alpha: f32) {
        self.pixels.blend(x, y, color, alpha);
    }

    pub fn fill(
        &mut self,
        left: i64,
        top: i64,
        width: i64,
        height: i64,
        color: [u8; 3],
        alpha: f32,
    ) {
        self.pixels.fill(left, top, width, height, color, alpha);
    }

    pub fn label(&mut self, text: &str, size: f32, x: i64, y: i64, corner: Corner) {
        let laid = TextSpec::new(text.to_owned(), size)
            .wrap(Wrap::None)
            .layout(None);
        let measured = laid.size();
        let (width, height) = (
            measured.width.ceil() as i64 + PAD * 2,
            measured.height.ceil() as i64 + PAD,
        );
        let top = match corner {
            Corner::TopLeft => y,
            Corner::BottomLeft => y - height,
        };
        self.pixels
            .fill(x, top, width, height, BACKDROP, BACKDROP_ALPHA);
        let origin = ((x + PAD) as f32, (top + PAD / 2) as f32);
        for row in laid.rows() {
            for placed in row.placed((origin.0, origin.1 + row.baseline()), 1.0) {
                let Some(glyph) = self.raster.raster(placed.key) else {
                    continue;
                };
                let (left, top) = (
                    i64::from(placed.x) + i64::from(glyph.left),
                    i64::from(placed.y) - i64::from(glyph.top),
                );
                let bytes = glyph.kind.bytes_per_pixel();
                for gy in 0..glyph.height as usize {
                    for gx in 0..glyph.width as usize {
                        let at = (gy * glyph.width as usize + gx) * bytes;
                        let coverage = match glyph.kind {
                            GlyphKind::Mask => glyph.pixels[at],
                            GlyphKind::Color => glyph.pixels[at + 3],
                        };
                        if coverage > 0 {
                            self.pixels.blend(
                                left + gx as i64,
                                top + gy as i64,
                                INK,
                                f32::from(coverage) / 255.0,
                            );
                        }
                    }
                }
            }
        }
    }
}

impl fmt::Debug for Canvas<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Canvas")
            .field("width", &self.pixels.width)
            .field("height", &self.pixels.height)
            .finish_non_exhaustive()
    }
}
