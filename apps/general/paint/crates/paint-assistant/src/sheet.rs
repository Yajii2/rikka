use paint_document::Edge;
use rikka_contact_sheet::{Canvas, ContactSheet, Corner, Tile};
use rikka_tool::Reply;
use rikka_tool::{Image as Shown, Media};

use crate::framing::Framing;

const CHECKER: u32 = 8;
const LIGHT: [u8; 3] = [255, 255, 255];
const SHADE: [u8; 3] = [214, 214, 214];
const LABEL_SIZE: f32 = 11.0;
const DASH: u32 = 4;
const LIT: [u8; 3] = [255, 255, 255];
const DARK: [u8; 3] = [0, 0, 0];
const LIT_ALPHA: f32 = 0.55;
const DARK_ALPHA: f32 = 0.35;

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub label: Option<String>,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Showing {
    pub framing: Framing,
    pub panels: Vec<Panel>,
    pub grid: Option<u32>,
    pub outline: Vec<Edge>,
    pub text: String,
}

impl Showing {
    pub fn reply(self) -> Result<Reply, String> {
        let Showing {
            framing,
            panels,
            grid,
            outline,
            text,
        } = self;
        let columns = panels.len() as u32;
        let mut tiles = Vec::with_capacity(panels.len());
        for panel in panels {
            let mut rgba = flattened(framing.width, framing.height, &panel.rgba)?;
            let mut canvas = Canvas::new(&mut rgba, framing.width, framing.height)
                .map_err(|error| error.to_string())?;
            if let Some(step) = grid {
                draw_grid(&mut canvas, &framing, step);
            }
            draw_outline(&mut canvas, &framing, &outline);
            tiles.push(Tile {
                width: framing.width,
                height: framing.height,
                rgba,
                label: panel.label,
            });
        }
        let png = ContactSheet::new(tiles, columns)
            .png()
            .map_err(|error| format!("the picture could not be encoded: {error}"))?;
        Ok(Reply::new(text).display(Shown::inline(Media::Png, png)))
    }
}

fn flattened(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let count = width as usize * height as usize;
    if rgba.len() != count * 4 {
        return Err(format!(
            "a {width}×{height} picture holds {} bytes, not {}",
            count * 4,
            rgba.len()
        ));
    }
    Ok(rgba
        .as_chunks::<4>()
        .0
        .iter()
        .enumerate()
        .flat_map(|(at, pixel)| {
            let (x, y) = (at as u32 % width, at as u32 / width);
            let under = match (x / CHECKER + y / CHECKER) % 2 {
                0 => LIGHT,
                _ => SHADE,
            };
            let alpha = u32::from(pixel[3]);
            let [red, green, blue] = std::array::from_fn(|channel| {
                ((u32::from(pixel[channel]) * alpha
                    + u32::from(under[channel]) * (255 - alpha)
                    + 127)
                    / 255) as u8
            });
            [red, green, blue, 255]
        })
        .collect())
}

fn draw_grid(canvas: &mut Canvas<'_>, framing: &Framing, step: u32) {
    let region = framing.region;
    let (width, height) = (i64::from(framing.width), i64::from(framing.height));
    let first = |start: u32| start.div_ceil(step) * step;
    let mut labels = Vec::new();
    let mut x = first(region.left);
    while x <= region.left + region.width {
        let at = framing.image_x(f64::from(x)).round() as i64;
        canvas.fill(at, 0, 1, height, LIT, LIT_ALPHA);
        canvas.fill(at + 1, 0, 1, height, DARK, DARK_ALPHA);
        labels.push((x.to_string(), at + 2, 1));
        x += step;
    }
    let mut y = first(region.top);
    while y <= region.top + region.height {
        let at = framing.image_y(f64::from(y)).round() as i64;
        canvas.fill(0, at, width, 1, LIT, LIT_ALPHA);
        canvas.fill(0, at + 1, width, 1, DARK, DARK_ALPHA);
        if y != region.top {
            labels.push((y.to_string(), 2, at + 2));
        }
        y += step;
    }
    for (text, x, y) in labels {
        canvas.label(&text, LABEL_SIZE, x, y, Corner::TopLeft);
    }
}

fn draw_outline(canvas: &mut Canvas<'_>, framing: &Framing, edges: &[Edge]) {
    for edge in edges {
        let from = (
            framing.image_x(f64::from(edge.from.0)).round() as i64,
            framing.image_y(f64::from(edge.from.1)).round() as i64,
        );
        let to = (
            framing.image_x(f64::from(edge.to.0)).round() as i64,
            framing.image_y(f64::from(edge.to.1)).round() as i64,
        );
        let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs());
        for step in 0..=steps {
            let (x, y) = match steps {
                0 => from,
                _ => (
                    from.0 + (to.0 - from.0) * step / steps,
                    from.1 + (to.1 - from.1) * step / steps,
                ),
            };
            let color = match ((x + y).unsigned_abs() / u64::from(DASH)) % 2 {
                0 => DARK,
                _ => LIT,
            };
            canvas.blend(x, y, color, 1.0);
        }
    }
}
