use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

use rikka_animation::{Curve, Motion, Property, page_turn};
use rikka_compositor_desktop::WindowId;
use rikka_compositor_geometry::{Logical, Rect};
use rikka_compositor_types::OutputId;

use super::stepper::Stepper;
use super::track::Track;
use crate::snap::{Fade, Shape};
use rikka_compositor_group::Aim;

const PILL: Curve = Motion::Standard.curve(Property::Spatial);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct JoinShown {
    pub(crate) rect: Rect<f64, Logical>,
    pub(crate) alpha: f32,
    pub(crate) output: OutputId,
    pub(crate) anchor: WindowId,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GuideShown {
    pub(crate) pane: Rect<i32, Logical>,
    pub(crate) aim: Option<Aim>,
    pub(crate) output: OutputId,
    pub(crate) alpha: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PreviewAim {
    pub(crate) rect: Rect<i32, Logical>,
    pub(crate) output: OutputId,
    pub(crate) anchor: WindowId,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GuideAim {
    pub(crate) pane: Rect<i32, Logical>,
    pub(crate) aim: Option<Aim>,
    pub(crate) output: OutputId,
}

#[derive(Debug)]
pub(crate) struct JoinMotion {
    shape: Shape,
    output: Option<OutputId>,
    anchor: Option<WindowId>,
    guide: Fade,
    guided: Option<GuideAim>,
}

impl Default for JoinMotion {
    fn default() -> Self {
        Self {
            shape: Shape::nowhere(),
            output: None,
            anchor: None,
            guide: Fade::hidden(),
            guided: None,
        }
    }
}

impl JoinMotion {
    pub(crate) fn aim(&mut self, aim: Option<PreviewAim>) {
        match aim {
            Some(PreviewAim {
                rect,
                output,
                anchor,
            }) => {
                if self.output != Some(output) {
                    self.shape = Shape::nowhere();
                }
                self.output = Some(output);
                self.anchor = Some(anchor);
                self.shape.aim(Some(rect));
            }
            None => self.shape.aim(None),
        }
    }

    pub(crate) fn guide(&mut self, guide: Option<GuideAim>) {
        match guide {
            Some(guide) => {
                self.guided = Some(guide);
                self.guide.show();
            }
            None => self.guide.leave(),
        }
    }

    pub(crate) fn guide_shown(&self) -> Option<GuideShown> {
        let GuideAim { pane, aim, output } = self.guided?;
        let alpha = self.guide.value();
        (alpha > 0.0).then_some(GuideShown {
            pane,
            aim,
            output,
            alpha,
        })
    }

    pub(crate) fn step(&mut self, elapsed: std::time::Duration) -> bool {
        let shape = self.shape.step(elapsed);
        shape | self.guide.step(elapsed)
    }

    pub(crate) fn shown(&self) -> Option<JoinShown> {
        let (rect, alpha) = self.shape.sample()?;
        Some(JoinShown {
            rect,
            alpha,
            output: self.output?,
            anchor: self.anchor?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TurnPose {
    pub(crate) shift: f64,
    pub(crate) alpha: f32,
}

impl TurnPose {
    pub(crate) const GONE: Self = Self {
        shift: 0.0,
        alpha: 0.0,
    };
}

#[derive(Clone, Copy, Debug)]
enum Entry {
    Turned { toward: f64 },
    Covering,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Turn {
    pub(crate) incoming: WindowId,
    pub(crate) outgoing: WindowId,
    entry: Entry,
    leaving: Track,
    entering: Track,
    waited: Duration,
}

impl Turn {
    pub(crate) fn page(incoming: WindowId, outgoing: WindowId, forward: bool) -> Self {
        let toward = if forward { 1.0 } else { -1.0 };
        Self::new(incoming, outgoing, Entry::Turned { toward })
    }

    pub(crate) fn cover(incoming: WindowId, outgoing: WindowId) -> Self {
        Self::new(incoming, outgoing, Entry::Covering)
    }

    fn new(incoming: WindowId, outgoing: WindowId, entry: Entry) -> Self {
        let mut leaving = Track::new(0.0, page_turn::OUT);
        leaving.aim(1.0, page_turn::OUT);
        let mut entering = Track::new(0.0, page_turn::IN);
        entering.aim(1.0, page_turn::IN);
        Self {
            incoming,
            outgoing,
            entry,
            leaving,
            entering,
            waited: Duration::ZERO,
        }
    }

    pub(crate) fn pose(&self, window: WindowId) -> Option<TurnPose> {
        let travel = f64::from(page_turn::TRAVEL);
        let toward = match self.entry {
            Entry::Turned { toward } => toward,
            Entry::Covering => 0.0,
        };
        if window == self.outgoing {
            let gone = self.leaving.value().clamp(0.0, 1.0);
            return Some(TurnPose {
                shift: -toward * travel * f64::from(gone),
                alpha: 1.0 - gone,
            });
        }
        if window != self.incoming || matches!(self.entry, Entry::Covering) {
            return None;
        }
        let here = self.entering.value().clamp(0.0, 1.0);
        Some(TurnPose {
            shift: toward * travel * f64::from(1.0 - here),
            alpha: here,
        })
    }

    pub(crate) fn step(&mut self, elapsed: Duration) {
        self.leaving.step(elapsed);
        let delay = page_turn::IN_DELAY.duration();
        let waits = elapsed.min(delay.saturating_sub(self.waited));
        self.waited += waits;
        self.entering.step(elapsed - waits);
    }

    pub(crate) fn is_finished(&self) -> bool {
        let entered = match self.entry {
            Entry::Turned { .. } => self.entering.is_resting(),
            Entry::Covering => true,
        };
        self.leaving.is_resting() && entered
    }

    pub(crate) fn involves(&self, window: WindowId) -> bool {
        self.incoming == window || self.outgoing == window
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pill {
    pub(crate) at: f64,
    pub(crate) settled: bool,
}

#[derive(Debug)]
pub(crate) struct Slides<K> {
    tracks: HashMap<K, Track>,
    stepper: Stepper,
}

impl<K> Default for Slides<K> {
    fn default() -> Self {
        Self {
            tracks: HashMap::new(),
            stepper: Stepper::default(),
        }
    }
}

impl<K: Copy + Eq + Hash> Slides<K> {
    pub(crate) fn advance(&mut self, now: Instant) {
        let elapsed = self.stepper.step(now);
        for track in self.tracks.values_mut() {
            track.step(elapsed);
        }
    }

    pub(crate) fn follow(&mut self, key: K, target: f64, animate: bool) -> Pill {
        let target = target as f32;
        let track = self
            .tracks
            .entry(key)
            .or_insert_with(|| Track::new(target, PILL));
        if track.target() != target {
            match animate {
                true => track.aim(target, PILL),
                false => track.snap(target),
            }
        }
        Pill {
            at: f64::from(track.value()),
            settled: track.is_resting(),
        }
    }

    pub(crate) fn retain(&mut self, mut kept: impl FnMut(K) -> bool) {
        self.tracks.retain(|key, _| kept(*key));
    }
}
