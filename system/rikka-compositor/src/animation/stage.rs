use std::time::Instant;

use rikka_compositor_desktop::{Desktop, Drawn, Target, WindowId};
use rikka_compositor_geometry::{Logical, Rect};
use rikka_compositor_types::OutputId;
use rikka_theme::{Palette, Shadows};

use super::animations::Animations;
use super::fades::Fade;
use super::lock_transition::{LockTransitionView, recedes};
use super::scrim::{Fader, Scrim};
use super::slide::SlidePosition;
use crate::policy::CaptionLook;
use crate::render::{
    CaptionPaint, Moved, Outline, Preselected, Staging, View, Visual, WindowShape,
};
use crate::snap::Snapping;
use crate::windows::{
    ButtonLight, CaptionFocus, Lit, StripMotion, StripTabs, Windows, stage_joining,
};

const TRANSLUCENT_ALPHA: f32 = 0.4;

#[derive(Debug)]
pub(crate) struct StageContext<'a> {
    pub(crate) animations: &'a mut Animations,
    pub(crate) snap: &'a mut Snapping,
    pub(crate) windows: &'a Windows,
    pub(crate) palette: Palette,
    pub(crate) caption: CaptionLook,
    pub(crate) shadows: Option<Shadows>,
    pub(crate) see_through: Option<WindowId>,
    pub(crate) scrims: &'a [Scrim],
}

impl StageContext<'_> {
    pub(crate) fn stage(
        &mut self,
        output: OutputId,
        drawn: &[Drawn],
        mut staging: Staging,
        now: Instant,
    ) -> (Staging, bool) {
        let desktop = &self.windows.desktop;
        let Some(display) = desktop.output(output) else {
            return (staging, false);
        };
        let area = display.geometry();
        self.animations.advance(now);
        let mut running = self.snap.stage(
            output,
            View {
                area,
                scale: display.scale(),
            },
            self.palette,
            now,
            &mut staging,
            |window| desktop.window(window).map(|record| record.geometry()),
        );
        for item in drawn {
            let Drawn::Surface {
                target: Target::Window(window),
                ..
            } = *item
            else {
                continue;
            };
            let target = Target::Window(window);
            let Some(record) = desktop.window(window) else {
                continue;
            };
            if staging.moved.contains_key(&target) {
                continue;
            }
            let geometry = record.geometry();
            let stretched = desktop
                .policy(window)
                .and_then(|policy| policy.stretch)
                .and_then(|stretch| stretch.shown(geometry));
            let sampled = stretched.or_else(|| self.animations.sample(window, geometry, now));
            let slid = match self.animations.slid(window, output) {
                SlidePosition::Along(offset) => offset,
                SlidePosition::Still => 0.0,
                SlidePosition::Elsewhere => {
                    staging.hidden.push(target);
                    continue;
                }
            };
            let turned = self.animations.turn_pose(window);
            let shift = slid + turned.map_or(0.0, |pose| pose.shift);
            running |= sampled.is_some() || shift != 0.0 || turned.is_some();
            let see_through = self.see_through == Some(window);
            let shown = faded(shifted(sampled, geometry, shift), geometry, see_through);
            let shown = match turned {
                Some(pose) => Some(
                    shown
                        .unwrap_or_else(|| Visual::opaque(geometry))
                        .faded(pose.alpha),
                ),
                None => shown,
            };
            if let Some(shown) = shown {
                staging.moved.insert(target, Moved { geometry, shown });
            }
        }
        for (leaving, window) in self.animations.exiting(now) {
            running |= leaving.geometry.overlaps(area);
            match window {
                Some(_) => {
                    staging.exiting.insert(leaving.snapshot, leaving.shown);
                }
                None => staging.leaving.push(leaving),
            }
        }
        staging.leaving.extend(self.animations.leaving(output));
        running |= self.animations.sliding(output);
        running |= self.animations.lock_transition.stage(
            &LockTransitionView {
                output,
                area,
                drawn,
                now,
            },
            &mut staging,
            |target| receding(desktop, target),
        );
        running |= self.stage_shapes(drawn, &mut staging);
        running |= self.stage_outlines(drawn, &mut staging);
        running |= self.stage_preselections(drawn, &mut staging);
        let focus: Vec<Fade<WindowId>> = self
            .animations
            .focus(self.windows.recency.current())
            .collect();
        running |= self.stage_captions(drawn, &focus, &mut staging);
        running |= self.stage_shadows(drawn, &focus, &mut staging);
        running |= self.stage_scrims(drawn, &mut staging);
        let screen = View {
            area,
            scale: display.scale(),
        };
        if let Some(preview) =
            stage_joining(self.windows, self.animations, output, screen, self.palette)
        {
            match &mut staging.beneath {
                Some((window, panel)) if *window == preview.window => {
                    panel.pieces.extend(preview.panel.pieces);
                }
                beneath => *beneath = Some((preview.window, preview.panel)),
            }
        }
        running |= self.animations.join_moving();
        for item in drawn {
            let Drawn::Surface {
                target: target @ Target::Popup(_),
                ..
            } = *item
            else {
                continue;
            };
            let root = desktop.root_of(target);
            if let Some(moved) = staging.moved.get(&root).copied() {
                staging.moved.insert(target, moved);
            }
            if staging.lifted.contains(&root) {
                staging.lifted.push(target);
            }
            if staging.hidden.contains(&root) {
                staging.hidden.push(target);
            }
        }
        (staging, running)
    }

    fn stage_shapes(&mut self, drawn: &[Drawn], staging: &mut Staging) -> bool {
        let mut running = false;
        for item in drawn {
            let Drawn::Surface {
                target: Target::Window(window),
                ..
            } = *item
            else {
                continue;
            };
            let Some(mut shape) = self.windows.shape(window) else {
                continue;
            };
            if let Some(pose) = self.animations.turn_pose(window) {
                shape.geometry.loc.x -= pose.shift.round() as i32;
            }
            let rounding = self.animations.round(window, shape.rounding);
            running |= !rounding.settled;
            staging.shapes.insert(
                window,
                WindowShape {
                    rounding: rounding.value,
                    ..shape
                },
            );
        }
        running
    }

    fn stage_captions(
        &mut self,
        drawn: &[Drawn],
        focus: &[Fade<WindowId>],
        staging: &mut Staging,
    ) -> bool {
        let windows = self.windows;
        let pointer = &windows.captions;
        let lights: Vec<Fade<(WindowId, Lit)>> =
            self.animations.caption_lights(pointer.lit()).collect();
        let mut running = false;
        for item in drawn {
            let Drawn::Surface {
                target: Target::Window(window),
                ..
            } = *item
            else {
                continue;
            };
            let frame = focus
                .iter()
                .find(|fade| fade.key == window || windows.grouped_together(fade.key, window));
            let own = focus.iter().find(|fade| fade.key == window);
            let lit = lights.iter().filter(|fade| fade.key.0 == window);
            running |= frame.is_some_and(|fade| !fade.settled);
            running |= own.is_some_and(|fade| !fade.settled);
            running |= lit.clone().any(|fade| !fade.settled);
            let light = |wanted: Lit| ButtonLight {
                amount: lit
                    .clone()
                    .find(|fade| fade.key.1 == wanted)
                    .map_or(0.0, |fade| fade.opacity),
                pressed: pointer.is_held(window, wanted),
            };
            let motion = windows
                .strip_tabs(window)
                .zip(windows.strip_anchor(window))
                .map(|(StripTabs { tabs, selected }, anchor)| {
                    let pill = self.animations.pill(anchor, selected as f64);
                    running |= !pill.settled;
                    let slots = tabs
                        .iter()
                        .enumerate()
                        .map(|(index, tab)| {
                            let slot = self.animations.tab_slot(tab.key(), index as f64);
                            running |= !slot.settled;
                            slot.at
                        })
                        .collect();
                    StripMotion {
                        pill: pill.at,
                        slots,
                    }
                });
            let frame = frame.map_or(0.0, |fade| fade.opacity);
            let caption_focus = CaptionFocus {
                frame,
                title: match windows.group_of(window) {
                    Some(_) => own.map_or(0.0, |fade| fade.opacity),
                    None => frame,
                },
            };
            let paint =
                windows.caption_paint(window, self.caption, caption_focus, light, motion.as_ref());
            if let Some(paint) = paint.and_then(|paint| self.turning(window, paint)) {
                staging.captions.insert(window, paint);
            }
        }
        running
    }

    fn stage_shadows(
        &mut self,
        drawn: &[Drawn],
        focus: &[Fade<WindowId>],
        staging: &mut Staging,
    ) -> bool {
        let (shading, mut running) = self.animations.shading(self.shadows);
        staging.shading = shading;
        if shading.is_none() {
            return running;
        }
        for fade in focus {
            if !is_drawn(drawn, Target::Window(fade.key)) {
                continue;
            }
            running |= !fade.settled;
            staging.focus.insert(fade.key, fade.opacity);
        }
        running
    }

    fn turning(&self, window: WindowId, mut paint: CaptionPaint) -> Option<CaptionPaint> {
        if self.animations.turned_away(window) {
            return None;
        }
        if let Some(pose) = self.animations.turn_pose(window) {
            paint.geometry.loc.x -= pose.shift.round() as i32;
            paint.steady = true;
        }
        Some(paint)
    }

    fn stage_outlines(&mut self, drawn: &[Drawn], staging: &mut Staging) -> bool {
        let selection = self.palette.selection;
        let mut running = false;
        for fade in self.animations.outline(self.windows.outlined()) {
            if !is_drawn(drawn, Target::Window(fade.key)) {
                continue;
            }
            running |= !fade.settled;
            staging.outlines.push(Outline {
                window: fade.key,
                colour: selection.scale_alpha(fade.opacity),
            });
        }
        running
    }

    fn stage_preselections(&mut self, drawn: &[Drawn], staging: &mut Staging) -> bool {
        let selection = self.palette.selection;
        let shown = self
            .windows
            .preselected()
            .map(|preselection| (preselection.window, preselection.direction));
        let mut running = false;
        for fade in self.animations.preselections(shown) {
            let (window, direction) = fade.key;
            if !is_drawn(drawn, Target::Window(window)) {
                continue;
            }
            running |= !fade.settled;
            staging.preselections.push(Preselected {
                window,
                direction,
                colour: selection.scale_alpha(fade.opacity),
            });
        }
        running
    }

    fn stage_scrims(&mut self, drawn: &[Drawn], staging: &mut Staging) -> bool {
        let scrims = self.scrims;
        let mut running = false;
        for fade in self.animations.scrims(scrims) {
            let layer = Target::Layer(fade.key);
            if !is_drawn(drawn, layer) {
                continue;
            }
            running |= !fade.settled;
            staging.scrims.insert(layer, fade.opacity);
        }
        for scrim in scrims {
            let layer = Target::Layer(scrim.layer);
            if scrim.fader == Fader::Client && scrim.frosted && is_drawn(drawn, layer) {
                staging.scrims.insert(layer, 1.0);
            }
        }
        running
    }
}

fn is_drawn(drawn: &[Drawn], wanted: Target) -> bool {
    drawn
        .iter()
        .any(|item| matches!(*item, Drawn::Surface { target, .. } if target == wanted))
}

fn shifted(shown: Option<Visual>, geometry: Rect<i32, Logical>, shift: f64) -> Option<Visual> {
    if shift == 0.0 {
        return shown;
    }
    Some(
        shown
            .unwrap_or_else(|| Visual::opaque(geometry))
            .shifted(shift),
    )
}

fn faded(shown: Option<Visual>, geometry: Rect<i32, Logical>, see_through: bool) -> Option<Visual> {
    if !see_through {
        return shown;
    }
    Some(
        shown
            .unwrap_or_else(|| Visual::opaque(geometry))
            .faded(TRANSLUCENT_ALPHA),
    )
}

fn receding<P>(desktop: &Desktop<P>, target: Target) -> Option<(Rect<i32, Logical>, bool)> {
    let geometry = match target {
        Target::Window(window) => desktop.window(window)?.geometry(),
        Target::Layer(layer) => desktop.layer(layer)?.geometry(),
        Target::Popup(_) | Target::Lock(_) => return None,
    };
    Some((geometry, recedes(desktop, target)))
}
