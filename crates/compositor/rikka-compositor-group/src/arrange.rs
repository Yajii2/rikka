use rikka_compositor_geometry::{Logical, Point, Rect, Size};

use crate::share::distribute;
use crate::tree::{Axis, Node};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pane<W> {
    pub rect: Rect<i32, Logical>,
    pub members: Vec<W>,
    pub shown: W,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DividerId {
    path: Vec<usize>,
    index: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Divider {
    pub id: DividerId,
    pub axis: Axis,
    pub line: Rect<i32, Logical>,
}

impl Divider {
    fn distance(&self, point: Point<f64, Logical>) -> Option<f64> {
        let line = self.line.to_f64();
        match self.axis {
            Axis::Horizontal => (point.y >= line.loc.y && point.y <= line.loc.y + line.size.h)
                .then(|| (point.x - line.loc.x).abs()),
            Axis::Vertical => (point.x >= line.loc.x && point.x <= line.loc.x + line.size.w)
                .then(|| (point.y - line.loc.y).abs()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrangement<W> {
    pub panes: Vec<Pane<W>>,
    pub dividers: Vec<Divider>,
}

impl<W: Copy + PartialEq> Arrangement<W> {
    pub fn pane_of(&self, member: W) -> Option<&Pane<W>> {
        self.panes
            .iter()
            .find(|pane| pane.members.contains(&member))
    }

    pub fn divider_at(&self, point: Point<f64, Logical>, reach: f64) -> Option<&Divider> {
        self.dividers
            .iter()
            .filter_map(|divider| Some((divider, divider.distance(point)?)))
            .filter(|(_, distance)| *distance <= reach)
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(divider, _)| divider)
    }
}

pub(crate) struct Placer<'a, W, F> {
    pub(crate) minimum: &'a F,
    pub(crate) panes: Vec<Pane<W>>,
    pub(crate) dividers: Vec<Divider>,
}

impl<W, F> Placer<'_, W, F>
where
    W: Copy + PartialEq,
    F: Fn(W) -> Size<i32, Logical>,
{
    pub(crate) fn place(
        &mut self,
        node: &Node<W>,
        rect: Rect<i32, Logical>,
        path: &mut Vec<usize>,
    ) {
        match node {
            Node::Stack(stack) => {
                if let Some(shown) = stack.shown() {
                    self.panes.push(Pane {
                        rect,
                        members: stack.members.clone(),
                        shown,
                    });
                }
            }
            Node::Split { axis, parts } => {
                let rects = split_rects(
                    *axis,
                    rect,
                    parts.iter().map(|part| (part.share, &part.node)),
                    self.minimum,
                );
                for (index, (part, child)) in parts.iter().zip(&rects).enumerate() {
                    if index > 0 {
                        self.dividers.push(Divider {
                            id: DividerId {
                                path: path.clone(),
                                index: index - 1,
                            },
                            axis: *axis,
                            line: seam(*axis, *child),
                        });
                    }
                    path.push(index);
                    self.place(&part.node, *child, path);
                    path.pop();
                }
            }
        }
    }
}

fn seam(axis: Axis, next: Rect<i32, Logical>) -> Rect<i32, Logical> {
    match axis {
        Axis::Horizontal => Rect::new(next.loc, Size::new(0, next.size.h)),
        Axis::Vertical => Rect::new(next.loc, Size::new(next.size.w, 0)),
    }
}

pub(crate) fn split_rects<'n, W: Copy + PartialEq + 'n>(
    axis: Axis,
    rect: Rect<i32, Logical>,
    parts: impl Iterator<Item = (f64, &'n Node<W>)>,
    minimum: &impl Fn(W) -> Size<i32, Logical>,
) -> Vec<Rect<i32, Logical>> {
    let (shares, minima): (Vec<f64>, Vec<i32>) = parts
        .map(|(share, node)| (share, axis.along(node.minimum(minimum))))
        .unzip();
    let lengths = distribute(axis.along(rect.size), &shares, &minima);
    let mut offset = 0;
    lengths
        .into_iter()
        .map(|length| {
            let placed = match axis {
                Axis::Horizontal => Rect::new(
                    Point::new(rect.loc.x + offset, rect.loc.y),
                    Size::new(length, rect.size.h),
                ),
                Axis::Vertical => Rect::new(
                    Point::new(rect.loc.x, rect.loc.y + offset),
                    Size::new(rect.size.w, length),
                ),
            };
            offset += length;
            placed
        })
        .collect()
}

pub(crate) fn drag<W: Copy + PartialEq>(
    node: &mut Node<W>,
    rect: Rect<i32, Logical>,
    id: &DividerId,
    depth: usize,
    to: f64,
    minimum: &impl Fn(W) -> Size<i32, Logical>,
) -> bool {
    let Node::Split { axis, parts } = node else {
        return false;
    };
    let rects = split_rects(
        *axis,
        rect,
        parts.iter().map(|part| (part.share, &part.node)),
        minimum,
    );
    if let Some(&step) = id.path.get(depth) {
        let Some(child) = rects.get(step).copied() else {
            return false;
        };
        return parts
            .get_mut(step)
            .is_some_and(|part| drag(&mut part.node, child, id, depth + 1, to, minimum));
    }
    let (first, second) = (id.index, id.index + 1);
    let (Some(a), Some(b)) = (rects.get(first), rects.get(second)) else {
        return false;
    };
    let axis = *axis;
    let start = match axis {
        Axis::Horizontal => a.loc.x,
        Axis::Vertical => a.loc.y,
    };
    let combined = axis.along(a.size) + axis.along(b.size);
    let least_a = axis.along(parts[first].node.minimum(minimum));
    let least_b = axis.along(parts[second].node.minimum(minimum));
    let wanted = (to - f64::from(start)).round() as i32;
    let length = wanted.clamp(
        least_a.min(combined),
        (combined - least_b).max(least_a.min(combined)),
    );
    if combined <= 0 {
        return false;
    }
    let pair = parts[first].share + parts[second].share;
    let share = pair * f64::from(length) / f64::from(combined);
    let changed = (parts[first].share - share).abs() > f64::EPSILON;
    parts[first].share = share;
    parts[second].share = pair - share;
    changed
}
