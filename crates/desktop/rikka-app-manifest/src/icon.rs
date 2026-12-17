use std::fmt::Write as _;

use rikka_png::{Encoder, Layout, Level, Metadata, Pixels};
use rikka_svg::Svg;
use rikka_symbols::MaterialSymbol;
use rikka_text::{GlyphPath, IconFont};

use crate::error::{Error, Result};

const DEFAULT_SYMBOL: &str = "apps";
const DEFAULT_COLOR: [u8; 3] = [0x67, 0x50, 0xa4];
const TILE: f32 = 256.0;
const TILE_CORNER: f32 = 56.0;
const GLYPH: f32 = 152.0;
const GLYPH_COLOR: &str = "#ffffff";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    symbol: String,
    color: [u8; 3],
}

impl Icon {
    pub(crate) fn new(symbol: Option<&str>, color: Option<&str>) -> Result<Icon> {
        let symbol = symbol.unwrap_or(DEFAULT_SYMBOL);
        Icon::check_symbol("icon", symbol)?;
        let color = match color {
            Some(color) => parse_color(color).ok_or_else(|| {
                Error::invalid(
                    "color",
                    format!("`{color}` is not a colour such as `#3366ff`"),
                )
            })?,
            None => DEFAULT_COLOR,
        };
        Ok(Icon {
            symbol: symbol.to_owned(),
            color,
        })
    }

    pub(crate) fn check_symbol(field: &str, symbol: &str) -> Result<()> {
        match MaterialSymbol::from_name(symbol) {
            Some(_) => Ok(()),
            None => Err(Error::invalid(
                field,
                format!("`{symbol}` is not a Material Symbols name such as `edit_note`"),
            )),
        }
    }

    #[must_use]
    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    #[must_use]
    pub fn color(&self) -> [u8; 3] {
        self.color
    }

    pub fn svg(&self) -> Result<String> {
        let glyph = MaterialSymbol::from_name(&self.symbol)
            .ok_or_else(|| Error::Icon(format!("unknown symbol `{}`", self.symbol)))?;
        let mut outline = Outline::default();
        IconFont::MaterialSymbols
            .outline(glyph.codepoint(), true, &mut outline)
            .ok_or_else(|| Error::Icon("the Material Symbols font is not installed".to_owned()))?;
        let [red, green, blue] = self.color;
        let mut svg = String::new();
        let _ = write!(
            svg,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {TILE} {TILE}\" width=\"{TILE}\" height=\"{TILE}\">\
             <rect width=\"{TILE}\" height=\"{TILE}\" rx=\"{TILE_CORNER}\" fill=\"#{red:02x}{green:02x}{blue:02x}\"/>\
             <path fill=\"{GLYPH_COLOR}\" d=\""
        );
        outline.write_fitted(&mut svg);
        svg.push_str("\"/></svg>\n");
        Ok(svg)
    }

    pub fn png(&self, size: u32) -> Result<Vec<u8>> {
        let svg = self.svg()?;
        let raster = Svg::from_bytes(svg.as_bytes())
            .and_then(|document| document.render(size, size))
            .map_err(|error| Error::Icon(error.to_string()))?;
        let mut encoded = Vec::new();
        Encoder::new(Level::default())
            .encode(
                Pixels {
                    width: raster.width(),
                    height: raster.height(),
                    layout: Layout::Rgba8,
                    bytes: raster.pixels(),
                },
                &Metadata::default(),
                &mut encoded,
            )
            .map_err(|error| Error::Icon(error.to_string()))?;
        Ok(encoded)
    }
}

fn parse_color(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(hex.get(at..at + 2)?, 16).ok();
    Some([channel(0)?, channel(2)?, channel(4)?])
}

enum Segment {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

#[derive(Default)]
struct Outline {
    segments: Vec<Segment>,
    low: Option<(f32, f32)>,
    high: Option<(f32, f32)>,
}

impl Outline {
    fn include(&mut self, x: f32, y: f32) {
        let (low_x, low_y) = self.low.unwrap_or((x, y));
        let (high_x, high_y) = self.high.unwrap_or((x, y));
        self.low = Some((low_x.min(x), low_y.min(y)));
        self.high = Some((high_x.max(x), high_y.max(y)));
    }

    fn write_fitted(&self, out: &mut String) {
        let (Some((low_x, low_y)), Some((high_x, high_y))) = (self.low, self.high) else {
            return;
        };
        let scale = GLYPH / (high_x - low_x).max(high_y - low_y).max(1.0);
        let offset_x = (TILE - (high_x - low_x) * scale) / 2.0;
        let offset_y = (TILE - (high_y - low_y) * scale) / 2.0;
        let point = |x: f32, y: f32| {
            (
                offset_x + (x - low_x) * scale,
                offset_y + (high_y - y) * scale,
            )
        };
        for segment in &self.segments {
            match *segment {
                Segment::Move(x, y) => {
                    let (x, y) = point(x, y);
                    let _ = write!(out, "M{x:.2} {y:.2}");
                }
                Segment::Line(x, y) => {
                    let (x, y) = point(x, y);
                    let _ = write!(out, "L{x:.2} {y:.2}");
                }
                Segment::Quad(x1, y1, x, y) => {
                    let (x1, y1) = point(x1, y1);
                    let (x, y) = point(x, y);
                    let _ = write!(out, "Q{x1:.2} {y1:.2} {x:.2} {y:.2}");
                }
                Segment::Cubic(x1, y1, x2, y2, x, y) => {
                    let (x1, y1) = point(x1, y1);
                    let (x2, y2) = point(x2, y2);
                    let (x, y) = point(x, y);
                    let _ = write!(out, "C{x1:.2} {y1:.2} {x2:.2} {y2:.2} {x:.2} {y:.2}");
                }
                Segment::Close => out.push('Z'),
            }
        }
    }
}

impl GlyphPath for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.include(x, y);
        self.segments.push(Segment::Move(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.include(x, y);
        self.segments.push(Segment::Line(x, y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.include(x1, y1);
        self.include(x, y);
        self.segments.push(Segment::Quad(x1, y1, x, y));
    }

    fn cubic_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.include(x1, y1);
        self.include(x2, y2);
        self.include(x, y);
        self.segments.push(Segment::Cubic(x1, y1, x2, y2, x, y));
    }

    fn close(&mut self) {
        self.segments.push(Segment::Close);
    }
}
