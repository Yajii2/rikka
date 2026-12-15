use rikka_compositor_geometry::{Direction, Logical, Size};

use crate::share::normalized;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    pub fn of(direction: Direction) -> Self {
        match direction {
            Direction::Left | Direction::Right => Self::Horizontal,
            Direction::Up | Direction::Down => Self::Vertical,
        }
    }

    pub(crate) fn along(self, size: Size<i32, Logical>) -> i32 {
        match self {
            Self::Horizontal => size.w,
            Self::Vertical => size.h,
        }
    }
}

pub(crate) fn leads(direction: Direction) -> bool {
    matches!(direction, Direction::Left | Direction::Up)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stack<W> {
    pub(crate) members: Vec<W>,
    pub(crate) active: usize,
}

impl<W: Copy + PartialEq> Stack<W> {
    pub(crate) fn of(member: W) -> Self {
        Self {
            members: vec![member],
            active: 0,
        }
    }

    pub(crate) fn shown(&self) -> Option<W> {
        self.members.get(self.active).copied()
    }

    pub(crate) fn position(&self, member: W) -> Option<usize> {
        self.members
            .iter()
            .position(|candidate| *candidate == member)
    }

    pub(crate) fn insert(&mut self, member: W, index: usize) {
        let index = index.min(self.members.len());
        self.members.insert(index, member);
        self.active = index;
    }

    fn remove(&mut self, member: W) -> bool {
        let Some(index) = self.position(member) else {
            return false;
        };
        self.members.remove(index);
        if self.active > index || self.active >= self.members.len() {
            self.active = self.active.saturating_sub(1);
        }
        true
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Part<W> {
    pub(crate) share: f64,
    pub(crate) node: Node<W>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Node<W> {
    Stack(Stack<W>),
    Split { axis: Axis, parts: Vec<Part<W>> },
}

impl<W: Copy + PartialEq> Node<W> {
    pub(crate) fn contains(&self, member: W) -> bool {
        match self {
            Self::Stack(stack) => stack.position(member).is_some(),
            Self::Split { parts, .. } => parts.iter().any(|part| part.node.contains(member)),
        }
    }

    pub(crate) fn members_into(&self, into: &mut Vec<W>) {
        match self {
            Self::Stack(stack) => into.extend(stack.members.iter().copied()),
            Self::Split { parts, .. } => {
                for part in parts {
                    part.node.members_into(into);
                }
            }
        }
    }

    pub(crate) fn shown_into(&self, into: &mut Vec<W>) {
        match self {
            Self::Stack(stack) => into.extend(stack.shown()),
            Self::Split { parts, .. } => {
                for part in parts {
                    part.node.shown_into(into);
                }
            }
        }
    }

    pub(crate) fn stack(&self, member: W) -> Option<&Stack<W>> {
        match self {
            Self::Stack(stack) => stack.position(member).map(|_| stack),
            Self::Split { parts, .. } => parts.iter().find_map(|part| part.node.stack(member)),
        }
    }

    pub(crate) fn stack_mut(&mut self, member: W) -> Option<&mut Stack<W>> {
        match self {
            Self::Stack(stack) => match stack.position(member) {
                Some(_) => Some(stack),
                None => None,
            },
            Self::Split { parts, .. } => parts
                .iter_mut()
                .find_map(|part| part.node.stack_mut(member)),
        }
    }

    pub(crate) fn remove(&mut self, member: W) -> bool {
        let removed = match self {
            Self::Stack(stack) => stack.remove(member),
            Self::Split { parts, .. } => parts.iter_mut().any(|part| part.node.remove(member)),
        };
        if removed {
            self.normalize();
        }
        removed
    }

    pub(crate) fn beside(&mut self, pane_of: W, guest: W, direction: Direction) -> bool {
        let axis = Axis::of(direction);
        let guest_part = |share: f64| Part {
            share,
            node: Self::Stack(Stack::of(guest)),
        };
        match self {
            Self::Stack(stack) => {
                if stack.position(pane_of).is_none() {
                    return false;
                }
                let host = Part {
                    share: 0.5,
                    node: Self::Stack(stack.clone()),
                };
                let parts = match leads(direction) {
                    true => vec![guest_part(0.5), host],
                    false => vec![host, guest_part(0.5)],
                };
                *self = Self::Split { axis, parts };
                true
            }
            Self::Split {
                axis: split_axis,
                parts,
            } => {
                let Some(index) = parts.iter().position(|part| part.node.contains(pane_of)) else {
                    return false;
                };
                let holds_directly = matches!(&parts[index].node, Self::Stack(_));
                if holds_directly && *split_axis == axis {
                    let half = parts[index].share / 2.0;
                    parts[index].share = half;
                    let at = if leads(direction) { index } else { index + 1 };
                    parts.insert(at, guest_part(half));
                    true
                } else {
                    parts[index].node.beside(pane_of, guest, direction)
                }
            }
        }
    }

    pub(crate) fn normalize(&mut self) {
        let Self::Split { axis, parts } = self else {
            return;
        };
        let axis = *axis;
        for part in parts.iter_mut() {
            part.node.normalize();
        }
        parts.retain(|part| !part.node.is_empty());
        let mut flattened = Vec::with_capacity(parts.len());
        for part in parts.drain(..) {
            match part.node {
                Self::Split {
                    axis: inner,
                    parts: children,
                } if inner == axis => {
                    flattened.extend(children.into_iter().map(|child| Part {
                        share: child.share * part.share,
                        node: child.node,
                    }));
                }
                node => flattened.push(Part {
                    share: part.share,
                    node,
                }),
            }
        }
        if flattened.len() == 1 {
            if let Some(only) = flattened.pop() {
                *self = only.node;
            }
            return;
        }
        let mut shares: Vec<f64> = flattened.iter().map(|part| part.share).collect();
        normalized(&mut shares);
        for (part, share) in flattened.iter_mut().zip(shares) {
            part.share = share;
        }
        *parts = flattened;
    }

    fn is_empty(&self) -> bool {
        match self {
            Self::Stack(stack) => stack.members.is_empty(),
            Self::Split { parts, .. } => parts.iter().all(|part| part.node.is_empty()),
        }
    }

    pub(crate) fn minimum(&self, minimum: &impl Fn(W) -> Size<i32, Logical>) -> Size<i32, Logical> {
        match self {
            Self::Stack(stack) => stack.members.iter().fold(Size::new(0, 0), |most, member| {
                let size = minimum(*member);
                Size::new(most.w.max(size.w), most.h.max(size.h))
            }),
            Self::Split { axis, parts } => parts.iter().fold(Size::new(0, 0), |total, part| {
                let size = part.node.minimum(minimum);
                match axis {
                    Axis::Horizontal => Size::new(total.w + size.w, total.h.max(size.h)),
                    Axis::Vertical => Size::new(total.w.max(size.w), total.h + size.h),
                }
            }),
        }
    }
}
