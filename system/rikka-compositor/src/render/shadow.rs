use rikka_compositor_geometry::{Physical, Rect};
use rikka_renderer::{Audience, Node, NodeId, Scene};
use rikka_theme::Shadows;
use rikka_types::{Color, RoundedRect};

use super::depth::Depth;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shading {
    pub(crate) style: Shadows,
    pub(crate) shown: f32,
}

impl Shading {
    pub(crate) fn cast(
        &self,
        body: RoundedRect,
        zoom: f32,
        focus: f32,
        alpha: f32,
    ) -> Option<Cast> {
        let color = self.style.ink(focus).scale_alpha(self.shown * alpha);
        (color.a > 0.0 && !body.rect.is_empty()).then(|| Cast {
            body,
            shadow: self.style.cast(body, zoom),
            sigma: self.style.sigma(zoom),
            color,
        })
    }

    pub(crate) fn reach(&self) -> i32 {
        self.style.reach().ceil() as i32
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cast {
    body: RoundedRect,
    shadow: RoundedRect,
    sigma: f32,
    color: Color,
}

impl Cast {
    fn bounds(&self) -> Rect<i32, Physical> {
        Rect::covering(Node::shadow(self.shadow, self.sigma).bounds())
    }

    fn node(&self) -> Node {
        Node::shadow(self.shadow, self.sigma)
            .fill(self.color)
            .cut_out(self.body)
    }
}

#[derive(Debug)]
struct Drawn {
    node: NodeId,
    cast: Cast,
    z: i32,
    audience: Audience,
    bounds: Rect<i32, Physical>,
    changed: Vec<Rect<i32, Physical>>,
}

#[derive(Debug, Default)]
pub(crate) struct ShadowNodes {
    drawn: Vec<Drawn>,
    casts: Vec<Cast>,
}

impl ShadowNodes {
    pub(crate) fn draw(
        &mut self,
        scene: &mut Scene,
        audience: Audience,
        depth: &mut Depth,
        cast: impl FnOnce(&mut Vec<Cast>),
    ) {
        self.casts.clear();
        cast(&mut self.casts);
        for (index, cast) in self.casts.iter().enumerate() {
            let z = depth.next();
            match self.drawn.get_mut(index) {
                Some(drawn) => {
                    drawn.changed.clear();
                    if drawn.cast != *cast {
                        let bounds = cast.bounds();
                        drawn.changed.push(drawn.bounds.merge(bounds));
                        drawn.bounds = bounds;
                        drawn.cast = *cast;
                        scene
                            .edit(drawn.node)
                            .shadow(cast.shadow, cast.sigma)
                            .fill(cast.color)
                            .cut_out(cast.body);
                    }
                    if drawn.z != z {
                        drawn.z = z;
                        scene.edit(drawn.node).z(z);
                    }
                    if drawn.audience != audience {
                        drawn.audience = audience;
                        scene.edit(drawn.node).audience(audience);
                    }
                }
                None => self.drawn.push(Drawn {
                    node: scene.insert(cast.node().z(z).audience(audience)),
                    cast: *cast,
                    z,
                    audience,
                    bounds: cast.bounds(),
                    changed: Vec::new(),
                }),
            }
        }
        for gone in self.drawn.drain(self.casts.len()..) {
            scene.remove(gone.node);
        }
    }

    pub(crate) fn clear(&mut self, scene: &mut Scene) {
        for gone in self.drawn.drain(..) {
            scene.remove(gone.node);
        }
    }

    pub(crate) fn drawn(&self) -> impl Iterator<Item = Shown<'_>> + '_ {
        self.drawn.iter().enumerate().map(|(index, drawn)| Shown {
            index,
            bounds: drawn.bounds,
            alpha: drawn.cast.color.a,
            changed: &drawn.changed,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Shown<'a> {
    pub(crate) index: usize,
    pub(crate) bounds: Rect<i32, Physical>,
    pub(crate) alpha: f32,
    pub(crate) changed: &'a [Rect<i32, Physical>],
}
