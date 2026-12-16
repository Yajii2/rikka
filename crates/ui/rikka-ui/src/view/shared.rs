use std::any::TypeId;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::view::{State, StateRef};

const ENTERED_TWICE: &str = "a shared state is held by one window at a time";
const NOT_HELD: &str = "a shared state is read only while its window is acting";

pub trait Share {
    fn enter(&mut self);

    fn leave(&mut self);

    fn generation(&self) -> u64;

    fn note_plain(&mut self);
}

struct Parked<S> {
    state: RefCell<Option<S>>,
    generation: Cell<u64>,
}

pub struct Shared<S> {
    parked: Rc<Parked<S>>,
    held: Option<S>,
}

impl<S> Shared<S> {
    pub fn new(state: S) -> Shared<S> {
        Shared {
            parked: Rc::new(Parked {
                state: RefCell::new(Some(state)),
                generation: Cell::new(0),
            }),
            held: None,
        }
    }

    #[must_use]
    pub fn handle(&self) -> Shared<S> {
        Shared {
            parked: Rc::clone(&self.parked),
            held: None,
        }
    }

    pub fn get(&self) -> &S {
        self.held.as_ref().expect(NOT_HELD)
    }

    pub fn get_mut(&mut self) -> &mut S {
        self.held.as_mut().expect(NOT_HELD)
    }
}

impl<S: State> State for Shared<S> {
    fn holds(&self, target: TypeId) -> usize {
        usize::from(TypeId::of::<Self>() == target)
            + self.held.as_ref().map_or(0, |state| state.holds(target))
    }

    fn reach(&mut self, target: TypeId) -> Option<StateRef<'_>> {
        if TypeId::of::<Self>() == target {
            return Some(StateRef::new(self, false));
        }
        self.held.as_mut()?.reach(target)
    }

    fn has_plain(&self) -> bool {
        self.held.as_ref().is_some_and(State::has_plain)
    }

    fn as_shared(&self) -> Option<&dyn Share> {
        Some(self)
    }

    fn as_shared_mut(&mut self) -> Option<&mut dyn Share> {
        Some(self)
    }
}

impl<S: 'static> Share for Shared<S> {
    fn enter(&mut self) {
        if self.held.is_some() {
            return;
        }
        let state = self.parked.state.borrow_mut().take();
        self.held = Some(state.expect(ENTERED_TWICE));
    }

    fn leave(&mut self) {
        if let Some(state) = self.held.take() {
            *self.parked.state.borrow_mut() = Some(state);
        }
    }

    fn generation(&self) -> u64 {
        self.parked.generation.get()
    }

    fn note_plain(&mut self) {
        self.parked.generation.set(self.parked.generation.get() + 1);
    }
}

impl<S> std::fmt::Debug for Shared<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Shared")
            .field("held", &self.held.is_some())
            .field("generation", &self.parked.generation.get())
            .finish()
    }
}
