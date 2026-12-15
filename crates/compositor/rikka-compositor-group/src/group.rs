use rikka_compositor_geometry::{Direction, Logical, Rect, Size};

use crate::arrange::{Arrangement, DividerId, Placer, drag};
use crate::tree::{Node, Stack};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place<W> {
    Tab { into: W, index: usize },
    Beside { pane: W, side: Direction },
}

impl<W: Copy> Place<W> {
    pub fn target(self) -> W {
        match self {
            Self::Tab { into, .. } => into,
            Self::Beside { pane, .. } => pane,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("window already belongs to the group")]
    Member,
    #[error("place names a window outside the group")]
    Stranger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Next,
    Previous,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Remains<W> {
    Group(Group<W>),
    Alone(W),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Group<W> {
    root: Node<W>,
    focus: W,
}

impl<W: Copy + PartialEq> Group<W> {
    pub fn new(host: W, guest: W, place: Place<W>) -> Result<Self, Refusal> {
        if place.target() != host {
            return Err(Refusal::Stranger);
        }
        let mut group = Self {
            root: Node::Stack(Stack::of(host)),
            focus: host,
        };
        group.join(guest, place)?;
        Ok(group)
    }

    pub fn join(&mut self, guest: W, place: Place<W>) -> Result<(), Refusal> {
        if self.contains(guest) {
            return Err(Refusal::Member);
        }
        if !self.contains(place.target()) {
            return Err(Refusal::Stranger);
        }
        match place {
            Place::Tab { into, index } => {
                if let Some(stack) = self.root.stack_mut(into) {
                    stack.insert(guest, index);
                }
            }
            Place::Beside { pane, side } => {
                self.root.beside(pane, guest, side);
                self.root.normalize();
            }
        }
        self.focus = guest;
        Ok(())
    }

    pub fn relocate(&mut self, member: W, place: Place<W>) -> Result<(), Refusal> {
        if !self.contains(member) || !self.contains(place.target()) {
            return Err(Refusal::Stranger);
        }
        if place.target() == member {
            return match place {
                Place::Tab { index, .. } => {
                    self.reorder(member, index);
                    Ok(())
                }
                Place::Beside { .. } => Err(Refusal::Member),
            };
        }
        let mut moved = self.clone();
        moved.root.remove(member);
        moved.join(member, place)?;
        *self = moved;
        Ok(())
    }

    pub fn without(mut self, member: W) -> Remains<W> {
        let sibling = self
            .tabs_of(member)
            .and_then(|tabs| tabs.iter().copied().find(|tab| *tab != member));
        if !self.root.remove(member) {
            return Remains::Group(self);
        }
        let members = self.members();
        match members.as_slice() {
            [only] => Remains::Alone(*only),
            _ => {
                if self.focus == member {
                    let beside = sibling
                        .and_then(|sibling| self.root.stack(sibling))
                        .and_then(Stack::shown);
                    self.focus = beside
                        .or_else(|| self.shown().first().copied())
                        .unwrap_or(members[0]);
                }
                Remains::Group(self)
            }
        }
    }

    pub fn contains(&self, member: W) -> bool {
        self.root.contains(member)
    }

    pub fn members(&self) -> Vec<W> {
        let mut members = Vec::new();
        self.root.members_into(&mut members);
        members
    }

    pub fn shown(&self) -> Vec<W> {
        let mut shown = Vec::new();
        self.root.shown_into(&mut shown);
        shown
    }

    pub fn is_shown(&self, member: W) -> bool {
        self.root
            .stack(member)
            .is_some_and(|stack| stack.shown() == Some(member))
    }

    pub fn focus(&self) -> W {
        self.focus
    }

    pub fn shown_tab_of(&self, member: W) -> Option<W> {
        self.root.stack(member)?.shown()
    }

    pub fn tabs_of(&self, member: W) -> Option<&[W]> {
        self.root
            .stack(member)
            .map(|stack| stack.members.as_slice())
    }

    pub fn activate(&mut self, member: W) -> bool {
        let Some(stack) = self.root.stack_mut(member) else {
            return false;
        };
        let index = stack.position(member).unwrap_or(stack.active);
        let changed = stack.active != index || self.focus != member;
        stack.active = index;
        self.focus = member;
        changed
    }

    pub fn step(&self, step: Step) -> Option<W> {
        let stack = self.root.stack(self.focus)?;
        let count = stack.members.len();
        if count < 2 {
            return None;
        }
        let index = match step {
            Step::Next => (stack.active + 1) % count,
            Step::Previous => (stack.active + count - 1) % count,
        };
        stack.members.get(index).copied()
    }

    pub fn reorder(&mut self, member: W, index: usize) -> bool {
        let Some(stack) = self.root.stack_mut(member) else {
            return false;
        };
        let Some(from) = stack.position(member) else {
            return false;
        };
        let shown = stack.shown();
        let to = index.min(stack.members.len() - 1);
        if from == to {
            return false;
        }
        stack.members.remove(from);
        stack.members.insert(to, member);
        if let Some(shown) = shown {
            stack.active = stack.position(shown).unwrap_or(0);
        }
        true
    }

    pub fn minimum(&self, minimum: impl Fn(W) -> Size<i32, Logical>) -> Size<i32, Logical> {
        self.root.minimum(&minimum)
    }

    pub fn arrange(
        &self,
        outer: Rect<i32, Logical>,
        minimum: impl Fn(W) -> Size<i32, Logical>,
    ) -> Arrangement<W> {
        let mut placer = Placer {
            minimum: &minimum,
            panes: Vec::new(),
            dividers: Vec::new(),
        };
        placer.place(&self.root, outer, &mut Vec::new());
        Arrangement {
            panes: placer.panes,
            dividers: placer.dividers,
        }
    }

    pub fn drag(
        &mut self,
        outer: Rect<i32, Logical>,
        divider: &DividerId,
        to: f64,
        minimum: impl Fn(W) -> Size<i32, Logical>,
    ) -> bool {
        drag(&mut self.root, outer, divider, 0, to, &minimum)
    }
}
