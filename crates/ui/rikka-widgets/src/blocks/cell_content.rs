use std::cell::Cell;
use std::rc::Rc;

use rikka_ui::{Element, Layout, Reads, Track, Tracks};

use crate::lists::collection::Slot;

pub(crate) type Shared = Rc<dyn Fn(Slot) -> Element>;

pub(crate) fn seat_layout() -> Layout {
    Layout::grid(Tracks::new(Track::Even(1)))
}

pub(crate) struct PrebuiltCell {
    element: Element,
    reads: Reads,
}

impl PrebuiltCell {
    pub(crate) fn build(cell: &Shared, slot: Slot) -> PrebuiltCell {
        let (element, reads) = Reads::record(|| cell(slot));
        PrebuiltCell { element, reads }
    }

    pub(crate) fn key(&self) -> Option<u64> {
        self.element.key()
    }
}

pub(crate) struct CellContent {
    digest: u64,
    primed: Cell<Option<PrebuiltCell>>,
    cell: Shared,
    slot: Slot,
}

impl CellContent {
    pub(crate) fn cell(
        digest: u64,
        cell: Shared,
        slot: Slot,
        primed: Option<PrebuiltCell>,
    ) -> CellContent {
        CellContent {
            digest,
            primed: Cell::new(primed),
            cell,
            slot,
        }
    }

    pub(crate) fn digest(&self) -> u64 {
        self.digest
    }

    pub(crate) fn build(&self) -> Element {
        if let Some(primed) = self.primed.take() {
            primed.reads.replay();
            return primed.element;
        }
        (self.cell)(self.slot)
    }
}
