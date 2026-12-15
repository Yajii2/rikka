use std::time::Instant;

use rikka_compositor_desktop::Placement;
use rikka_compositor_shell::{ForeignToplevelId, ToplevelConfigure, ToplevelStates};

use super::decoration::Decorated;
use super::mode::Mode;
use super::stretch::Stretch;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pane {
    pub(crate) placement: Placement,
    pub(crate) states: ToplevelStates,
}

#[derive(Debug, Default)]
pub(crate) struct Record {
    pub(crate) configure: ToplevelConfigure,
    pub(crate) configured_at: Option<Instant>,
    pub(crate) mode: Mode,
    pub(crate) floated: bool,
    pub(crate) foreign: Option<ForeignToplevelId>,
    pub(crate) stretch: Option<Stretch>,
    pub(crate) decorated: Option<Decorated>,
    pub(crate) pane: Option<Pane>,
}

impl Record {
    pub(crate) fn placement(&self, tiled: bool) -> Placement {
        self.pane
            .map_or_else(|| self.mode.placement(tiled), |pane| pane.placement)
    }

    pub(crate) fn states(&self, tiled: bool) -> ToplevelStates {
        self.pane
            .map_or_else(|| self.mode.states(tiled), |pane| pane.states)
    }
}
