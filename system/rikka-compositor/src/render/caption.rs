use std::sync::Arc;

use rikka_compositor_caption::{Button, Caption};
use rikka_compositor_geometry::{Logical, Physical, Point, Rect, Scale, Size};
use rikka_renderer::{Audience, Node, NodeId, Scene};
use rikka_symbols::MaterialSymbol;
use rikka_text::{IconSpec, TextLayout, TextPaint, TextSpec, Weight, Wrap};
use rikka_theme::caption;
use rikka_theme::tab::{CAPTION_GAP, CAPTION_ICON, CAPTION_RADIUS, SEPARATOR_HEIGHT};
use rikka_types::{Color, Rect as SceneRect, RoundedRect};

use super::depth::Depth;
use super::tree::{Placement, physical};
use crate::glass::pane_key;

const FIXED_SLOTS: usize = 12;

const SLOTS_PER_TAB: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ButtonPaint {
    pub(crate) button: Button,
    pub(crate) fill: Color,
    pub(crate) glyph: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TabPaint {
    pub(crate) at: f64,
    pub(crate) title: Arc<str>,
    pub(crate) icon: Option<u32>,
    pub(crate) ink: Color,
    pub(crate) strong: bool,
    pub(crate) close: Option<Color>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TabsPaint {
    pub(crate) tabs: Vec<TabPaint>,
    pub(crate) selection: Option<(f64, Color)>,
    pub(crate) hover: Option<(f64, Color)>,
    pub(crate) close_hover: Option<(usize, Color)>,
    pub(crate) divider: Color,
    pub(crate) new: Option<Color>,
}

impl TabsPaint {
    fn emphasis(&self, index: usize) -> f32 {
        let slot = self.tabs.get(index).map_or(index as f64, |tab| tab.at);
        let near = |at: f64| (1.0 - (at - slot).abs()).max(0.0) as f32;
        let selected = self.selection.map_or(0.0, |(at, _)| near(at));
        let hovered = self.hover.map_or(0.0, |(at, _)| near(at));
        selected.max(hovered)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CaptionContent {
    Title(Arc<str>),
    Tabs(TabsPaint),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CaptionPaint {
    pub(crate) caption: Caption,
    pub(crate) geometry: Rect<i32, Logical>,
    pub(crate) content: CaptionContent,
    pub(crate) title_colour: Color,
    pub(crate) title_size: f32,
    pub(crate) fill: Option<Color>,
    pub(crate) separator: Color,
    pub(crate) buttons: Vec<ButtonPaint>,
    pub(crate) steady: bool,
}

impl CaptionPaint {
    pub(crate) fn translucent(&self) -> bool {
        self.fill.is_some_and(|fill| fill.a < 1.0)
    }

    pub(crate) fn over_content(&self) -> bool {
        !self.caption.is_framed()
    }

    pub(crate) fn band(&self, offset: Point<f64, Logical>) -> RoundedRect {
        let band = self.caption.band();
        RoundedRect::rect(SceneRect::new(
            (offset.x + band.loc.x) as f32,
            (offset.y + band.loc.y) as f32,
            band.size.w as f32,
            band.size.h as f32,
        ))
    }

    pub(crate) fn place(
        self,
        drawn_at: Point<i32, Logical>,
        placement: &Placement,
    ) -> PlacedCaption {
        PlacedCaption {
            offset: (self.geometry.loc - drawn_at).to_f64(),
            origin: placement.origin,
            scale: placement.scale,
            clip: placement.clip,
            alpha: if self.steady { 1.0 } else { placement.alpha },
            paint: self,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlacedCaption {
    paint: CaptionPaint,
    offset: Point<f64, Logical>,
    origin: Point<f64, Logical>,
    scale: Scale<f64>,
    clip: Option<RoundedRect>,
    alpha: f32,
}

impl PlacedCaption {
    pub(crate) fn paint(&self) -> &CaptionPaint {
        &self.paint
    }

    pub(crate) fn alpha(&self) -> f32 {
        self.alpha
    }

    pub(crate) fn with_alpha(mut self, alpha: f32) -> Self {
        self.alpha *= alpha;
        self
    }

    pub(crate) fn band(&self) -> RoundedRect {
        self.paint.band(self.offset)
    }

    fn rect(&self, local: Rect<f64, Logical>) -> Rect<i32, Physical> {
        physical(
            self.origin + self.offset + local.loc,
            local.size,
            self.scale,
        )
    }

    fn zoom(&self) -> f32 {
        self.scale.x.min(self.scale.y) as f32
    }

    pub(crate) fn area(&self) -> Rect<i32, Physical> {
        self.rect(self.paint.caption.band())
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Look {
    Fill,
    Rounded(f32),
    Text(TextPaint),
    Icon(IconSpec),
}

impl Look {
    fn alike(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Piece {
    rect: Rect<i32, Physical>,
    colour: Color,
    look: Look,
}

impl Piece {
    fn node(&self) -> Node {
        let rect = SceneRect::from(self.rect);
        let node = match &self.look {
            Look::Fill => Node::rect(rect),
            Look::Rounded(radius) => {
                let shape = RoundedRect::new(rect, *radius);
                Node::rounded_rect(shape.rect, shape.radii)
            }
            Look::Text(paint) => Node::text(rect, paint.clone()),
            Look::Icon(spec) => Node::icon(rect, *spec),
        };
        node.fill(self.colour)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layer {
    z: i32,
    audience: Audience,
    clip: Option<RoundedRect>,
    alpha: f32,
}

#[derive(Debug)]
struct Drawn {
    placed: PlacedCaption,
    layer: Layer,
    pieces: Vec<(NodeId, Piece)>,
}

#[derive(Debug)]
struct LaidText {
    text: Arc<str>,
    size: f32,
    width: f32,
    strong: bool,
    layout: Arc<TextLayout>,
}

#[derive(Debug, Default)]
pub(crate) struct CaptionNodes {
    drawn: Option<Drawn>,
    texts: Vec<LaidText>,
    changed: Vec<Rect<i32, Physical>>,
    key: Option<u64>,
}

impl CaptionNodes {
    pub(crate) fn placed(&self) -> Option<&PlacedCaption> {
        self.drawn.as_ref().map(|drawn| &drawn.placed)
    }

    pub(crate) fn changed(&self) -> &[Rect<i32, Physical>] {
        &self.changed
    }

    pub(crate) fn key(&mut self) -> u64 {
        *self.key.get_or_insert_with(pane_key)
    }

    pub(crate) fn draw(
        &mut self,
        scene: &mut Scene,
        placed: Option<PlacedCaption>,
        audience: Audience,
        depth: &mut Depth,
    ) {
        self.changed.clear();
        let Some(placed) = placed else {
            return self.clear(scene);
        };
        let tabs = match &placed.paint.content {
            CaptionContent::Tabs(tabs) => tabs.tabs.len(),
            CaptionContent::Title(_) => 0,
        };
        let layer = Layer {
            z: depth.reserve(FIXED_SLOTS + tabs * SLOTS_PER_TAB),
            audience,
            clip: placed.clip,
            alpha: placed.alpha,
        };
        if let Some(drawn) = &self.drawn
            && (&drawn.placed, drawn.layer) == (&placed, layer)
        {
            return;
        }
        let pieces = self.pieces(&placed);
        let pieces = match self.drawn.take() {
            Some(drawn) if alike(&drawn.pieces, &pieces) => {
                self.restyle(scene, drawn, pieces, layer)
            }
            Some(drawn) => {
                self.remove(scene, drawn);
                self.insert(scene, pieces, layer)
            }
            None => self.insert(scene, pieces, layer),
        };
        self.drawn = Some(Drawn {
            placed,
            layer,
            pieces,
        });
    }

    pub(crate) fn clear(&mut self, scene: &mut Scene) {
        if let Some(drawn) = self.drawn.take() {
            self.remove(scene, drawn);
        }
    }

    fn insert(
        &mut self,
        scene: &mut Scene,
        pieces: Vec<Piece>,
        layer: Layer,
    ) -> Vec<(NodeId, Piece)> {
        pieces
            .into_iter()
            .zip(layer.z + 1..)
            .map(|(piece, z)| {
                let node = piece
                    .node()
                    .z(z)
                    .audience(layer.audience)
                    .opacity(layer.alpha);
                let node = match layer.clip {
                    Some(clip) => node.clip(clip),
                    None => node,
                };
                self.changed.push(piece.rect);
                (scene.insert(node), piece)
            })
            .collect()
    }

    fn restyle(
        &mut self,
        scene: &mut Scene,
        drawn: Drawn,
        pieces: Vec<Piece>,
        layer: Layer,
    ) -> Vec<(NodeId, Piece)> {
        let was = drawn.layer;
        drawn
            .pieces
            .into_iter()
            .zip(pieces)
            .zip(layer.z + 1..)
            .map(|(((node, old), new), z)| {
                let reshaped = matches!(
                    (&old.look, &new.look),
                    (Look::Rounded(was), Look::Rounded(now)) if was != now
                );
                if reshaped {
                    scene.remove(node);
                    self.changed.extend([old.rect, new.rect]);
                    let mut fresh = new
                        .node()
                        .z(z)
                        .audience(layer.audience)
                        .opacity(layer.alpha);
                    if let Some(clip) = layer.clip {
                        fresh = fresh.clip(clip);
                    }
                    return (scene.insert(fresh), new);
                }
                let mut edit = scene.edit(node);
                if old.rect != new.rect {
                    edit.rect(SceneRect::from(new.rect));
                }
                if old.colour != new.colour {
                    edit.fill(new.colour);
                }
                match &new.look {
                    Look::Text(paint) if old.look != new.look => {
                        edit.text(paint.clone());
                    }
                    Look::Icon(spec) if old.look != new.look => {
                        edit.icon(*spec);
                    }
                    Look::Fill | Look::Rounded(_) | Look::Text(_) | Look::Icon(_) => {}
                }
                if was.z != layer.z {
                    edit.z(z);
                }
                if was.audience != layer.audience {
                    edit.audience(layer.audience);
                }
                if was.clip != layer.clip {
                    edit.clip(layer.clip);
                }
                if was.alpha != layer.alpha {
                    edit.opacity(layer.alpha);
                }
                drop(edit);
                if old != new || was != layer {
                    self.changed.extend([old.rect, new.rect]);
                }
                (node, new)
            })
            .collect()
    }

    fn remove(&mut self, scene: &mut Scene, drawn: Drawn) {
        for (node, piece) in drawn.pieces {
            self.changed.push(piece.rect);
            scene.remove(node);
        }
    }

    fn pieces(&mut self, placed: &PlacedCaption) -> Vec<Piece> {
        let paint = &placed.paint;
        let caption = &paint.caption;
        let zoom = placed.zoom();
        let mut pieces = Vec::new();
        if let Some(fill) = paint.fill {
            pieces.push(Piece {
                rect: placed.rect(caption.bar()),
                colour: fill,
                look: Look::Fill,
            });
        }
        if let Some(separator) = caption.separator() {
            pieces.push(Piece {
                rect: placed.rect(separator),
                colour: paint.separator,
                look: Look::Fill,
            });
        }
        let mut used = Vec::new();
        match &paint.content {
            CaptionContent::Title(title) => {
                let area = caption.title();
                if !title.is_empty() && area.size.w > 0.0 {
                    let layout =
                        self.text(title, paint.title_size, area.size.w as f32, true, &mut used);
                    pieces.push(Piece {
                        rect: placed.rect(text_row(area, &layout)),
                        colour: paint.title_colour,
                        look: Look::Text(TextPaint::new(layout).scaled(zoom)),
                    });
                }
            }
            CaptionContent::Tabs(tabs) => {
                self.tab_pieces(placed, tabs, &mut pieces, &mut used);
            }
        }
        let mut index = 0;
        self.texts.retain(|_| {
            let kept = used.contains(&index);
            index += 1;
            kept
        });
        for ((button, rect), look) in caption.buttons().zip(&paint.buttons) {
            let shown = placed.rect(rect);
            let glyph = IconSpec::new(symbol(button).codepoint(), caption::GLYPH)
                .weight(Weight::LIGHT)
                .scaled(zoom);
            pieces.push(Piece {
                rect: shown,
                colour: look.fill,
                look: Look::Fill,
            });
            pieces.push(Piece {
                rect: shown,
                colour: look.glyph,
                look: Look::Icon(glyph),
            });
        }
        pieces
    }

    fn tab_pieces(
        &mut self,
        placed: &PlacedCaption,
        tabs: &TabsPaint,
        pieces: &mut Vec<Piece>,
        used: &mut Vec<usize>,
    ) {
        let paint = &placed.paint;
        let caption = &paint.caption;
        let zoom = placed.zoom();
        let radius = CAPTION_RADIUS * zoom;
        for (at, colour) in [tabs.hover, tabs.selection].into_iter().flatten() {
            if let Some(rect) = caption.tab(at) {
                pieces.push(Piece {
                    rect: placed.rect(rect),
                    colour,
                    look: Look::Rounded(radius),
                });
            }
        }
        let row = caption.tabs();
        for index in 1..tabs.tabs.len() {
            let starts_run = row
                .and_then(|row| row.slots.get(index))
                .is_some_and(|slot| slot.starts_run);
            let clear = 1.0 - tabs.emphasis(index - 1).max(tabs.emphasis(index));
            let Some(tab) = caption.tab(tabs.tabs[index].at) else {
                continue;
            };
            if starts_run || clear <= 0.0 {
                continue;
            }
            let height = tab.size.h * f64::from(SEPARATOR_HEIGHT);
            let line = Rect::new(
                Point::new(tab.loc.x, tab.loc.y + (tab.size.h - height) / 2.0),
                Size::new(1.0, height),
            );
            pieces.push(Piece {
                rect: placed.rect(line),
                colour: tabs.divider.scale_alpha(clear),
                look: Look::Fill,
            });
        }
        let (gap, icon) = (f64::from(CAPTION_GAP), f64::from(CAPTION_ICON));
        for (index, tab) in tabs.tabs.iter().enumerate() {
            let (Some(rect), Some(resting)) = (caption.tab(tab.at), caption.tab(index as f64))
            else {
                continue;
            };
            let shift = rect.loc.x - resting.loc.x;
            let mut x = rect.loc.x + gap;
            let middle = rect.loc.y + rect.size.h / 2.0;
            if let Some(codepoint) = tab.icon.and_then(char::from_u32) {
                let glyph = Rect::new(Point::new(x, middle - icon / 2.0), Size::new(icon, icon));
                pieces.push(Piece {
                    rect: placed.rect(glyph),
                    colour: tab.ink,
                    look: Look::Icon(IconSpec::new(codepoint, CAPTION_ICON).scaled(zoom)),
                });
                x += icon + gap;
            }
            let close = caption
                .close(index)
                .map(|close| Rect::new(Point::new(close.loc.x + shift, close.loc.y), close.size));
            if let (Some(target), Some(colour)) = (close, tab.close) {
                if let Some((_, fill)) = tabs.close_hover.filter(|(lit, _)| *lit == index) {
                    pieces.push(Piece {
                        rect: placed.rect(target),
                        colour: fill,
                        look: Look::Rounded(target.size.w as f32 / 2.0 * zoom),
                    });
                }
                let glyph = Rect::new(
                    Point::new(
                        target.loc.x + (target.size.w - icon) / 2.0,
                        target.loc.y + (target.size.h - icon) / 2.0,
                    ),
                    Size::new(icon, icon),
                );
                pieces.push(Piece {
                    rect: placed.rect(glyph),
                    colour,
                    look: Look::Icon(
                        IconSpec::new(MaterialSymbol::CLOSE.codepoint(), CAPTION_ICON).scaled(zoom),
                    ),
                });
            }
            let end = close.map_or(rect.loc.x + rect.size.w - gap, |close| close.loc.x);
            let width = (end - x).max(0.0);
            if tab.title.is_empty() || width <= 0.0 {
                continue;
            }
            let layout = self.text(&tab.title, paint.title_size, width as f32, tab.strong, used);
            let area = Rect::new(Point::new(x, rect.loc.y), Size::new(width, rect.size.h));
            pieces.push(Piece {
                rect: placed.rect(text_row(area, &layout)),
                colour: tab.ink,
                look: Look::Text(TextPaint::new(layout).scaled(zoom)),
            });
        }
        if let (Some(rect), Some(colour)) = (caption.new_tab(), tabs.new) {
            let glyph = Rect::new(
                Point::new(
                    rect.loc.x + (rect.size.w - icon) / 2.0,
                    rect.loc.y + (rect.size.h - icon) / 2.0,
                ),
                Size::new(icon, icon),
            );
            pieces.push(Piece {
                rect: placed.rect(glyph),
                colour,
                look: Look::Icon(
                    IconSpec::new(MaterialSymbol::ADD.codepoint(), CAPTION_ICON).scaled(zoom),
                ),
            });
        }
    }

    fn text(
        &mut self,
        text: &Arc<str>,
        size: f32,
        width: f32,
        strong: bool,
        used: &mut Vec<usize>,
    ) -> Arc<TextLayout> {
        if let Some(at) = self.texts.iter().position(|laid| {
            laid.text == *text && laid.size == size && laid.width == width && laid.strong == strong
        }) {
            used.push(at);
            return self.texts[at].layout.clone();
        }
        let weight = match strong {
            true => Weight::MEDIUM,
            false => Weight::NORMAL,
        };
        let layout = TextSpec::new(text.clone(), size)
            .weight(weight)
            .wrap(Wrap::None)
            .ellipsize(true)
            .layout(Some(width));
        used.push(self.texts.len());
        self.texts.push(LaidText {
            text: text.clone(),
            size,
            width,
            strong,
            layout: layout.clone(),
        });
        layout
    }
}

fn text_row(area: Rect<f64, Logical>, layout: &TextLayout) -> Rect<f64, Logical> {
    let line = f64::from(layout.line_height());
    let middle = area.loc.y + area.size.h / 2.0;
    Rect::new(
        Point::new(area.loc.x, middle - line / 2.0),
        Size::new(area.size.w, line),
    )
}

fn symbol(button: Button) -> MaterialSymbol {
    match button {
        Button::Minimize => MaterialSymbol::REMOVE,
        Button::Maximize => MaterialSymbol::CROP_SQUARE,
        Button::Restore => MaterialSymbol::FILTER_NONE,
        Button::Close => MaterialSymbol::CLOSE,
    }
}

fn alike(drawn: &[(NodeId, Piece)], pieces: &[Piece]) -> bool {
    drawn.len() == pieces.len()
        && drawn
            .iter()
            .zip(pieces)
            .all(|((_, old), new)| old.look.alike(&new.look))
}
