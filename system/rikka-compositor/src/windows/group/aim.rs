use rikka_compositor_caption::Caption;
use rikka_compositor_desktop::{Tags, Visibility, WindowId, WindowKind};
use rikka_compositor_geometry::{Direction, Logical, Point, Rect, Size};
use rikka_compositor_group::{Aim, Guide, Place, landing};
use rikka_compositor_types::OutputId;
use rikka_theme::{Corner, Palette};
use rikka_types::{CornerRadii, RoundedRect};

use super::super::Windows;
use super::Role;
use super::strip::{StripTabs, members_before};
use crate::animation::{Animations, GuideAim, PreviewAim};
use crate::context::WindowsCtx;
use crate::render::{Panel, Piece, View};

const PREVIEW_RADIUS: f32 = Corner::Panel.radius();
const TARGET_RADIUS: f32 = Corner::Item.radius();
const PREVIEW_ALPHA: f32 = 0.22;
const OUTLINE_WIDTH: f32 = 2.0;
const MARK_INSET: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Guided {
    pane: Rect<i32, Logical>,
    aim: Option<Aim>,
}

#[derive(Debug)]
pub(crate) struct Joining {
    dragged: WindowId,
    output: Option<OutputId>,
    place: Option<Place<WindowId>>,
    guide: Option<Guided>,
}

#[derive(Debug)]
pub(crate) struct JoinPreview {
    pub(crate) window: WindowId,
    pub(crate) panel: Panel,
}

impl Joining {
    fn new(dragged: WindowId) -> Self {
        Self {
            dragged,
            output: None,
            place: None,
            guide: None,
        }
    }

    pub(crate) fn dragged(&self) -> WindowId {
        self.dragged
    }
}

impl Windows {
    pub(crate) fn joinable(&self, window: WindowId) -> bool {
        let Some(record) = self.desktop.window(window) else {
            return false;
        };
        let shown = matches!(record.visibility(), Visibility::Shown | Visibility::Tucked);
        shown
            && !record.unmanaged()
            && !record.is_group()
            && !record.tags().contains(Tags::DIALOG)
            && !self.enlargements(self.unit_of(window)).fullscreen
            && self
                .group_record(window)
                .is_none_or(|group| group.solo.is_none())
    }

    fn movable_unit(&self, unit: WindowId) -> bool {
        match self.is_group(unit) {
            true => self
                .groups
                .get(unit)
                .is_some_and(|record| record.solo.is_none()),
            false => self.joinable(unit),
        }
    }

    fn target_under(&self, at: Point<f64, Logical>, dragged: WindowId) -> Option<WindowId> {
        let window = self.desktop.stacked_windows().rev().find(|window| {
            self.unit_of(*window) != dragged
                && self.desktop.window(*window).is_some_and(|record| {
                    record.visibility().shown()
                        && !record.unmanaged()
                        && record.geometry().to_f64().contains(at)
                })
        })?;
        self.joinable(window).then_some(window)
    }

    fn title_zone(&self, window: WindowId) -> Option<Rect<i32, Logical>> {
        let record = self.desktop.window(window)?;
        let geometry = record.geometry();
        let band = Rect::new(geometry.loc, Size::new(geometry.size.w, Caption::BAR));
        if record.frame().title > 0 || matches!(self.role_of(window), Some(Role::Pane { .. })) {
            return Some(band);
        }
        let well = record.well().or_else(|| {
            let WindowKind::Xdg(toplevel) = record.kind() else {
                return None;
            };
            self.members.get(toplevel)?.well
        });
        Some(well.map_or(band, |well| Rect::new(geometry.loc + well.loc, well.size)))
    }

    fn tab_index(&self, target: WindowId, at: Point<f64, Logical>) -> usize {
        let Some(caption) = self.strip_caption(target) else {
            return 1;
        };
        let Some(StripTabs { tabs, .. }) = self.strip_tabs(target) else {
            return 1;
        };
        let origin = self
            .desktop
            .window(target)
            .map_or_else(Point::zero, |record| record.geometry().loc.to_f64());
        let slot = caption.slot_at(at.x - origin.x).unwrap_or(tabs.len());
        members_before(&tabs, slot, None)
    }

    fn aim_place(
        &self,
        dragged: WindowId,
        at: Point<f64, Logical>,
        guided: bool,
    ) -> (Option<Place<WindowId>>, Option<Guided>) {
        let Some(target) = self.target_under(at, dragged) else {
            return (None, None);
        };
        if self
            .title_zone(target)
            .is_some_and(|zone| zone.to_f64().contains(at))
        {
            let index = self.tab_index(target, at);
            return (
                Some(Place::Tab {
                    into: target,
                    index,
                }),
                None,
            );
        }
        if !guided {
            return (None, None);
        }
        let Some(pane) = self.desktop.window(target).map(|record| record.geometry()) else {
            return (None, None);
        };
        let aim = Guide::over(pane).aim_at(at);
        let place = aim.map(|aim| match aim {
            Aim::Tab => Place::Tab {
                into: target,
                index: usize::MAX,
            },
            Aim::Side(side) => Place::Beside { pane: target, side },
        });
        (place, Some(Guided { pane, aim }))
    }

    fn preview_of(&self, place: Place<WindowId>) -> Option<Rect<i32, Logical>> {
        let pane = self.desktop.window(place.target())?.geometry();
        Some(match place {
            Place::Tab { .. } => pane,
            Place::Beside { side, .. } => landing(pane, Aim::Side(side)),
        })
    }
}

impl WindowsCtx<'_> {
    pub(crate) fn begin_joining(&mut self, unit: WindowId) {
        self.windows.joining = self.windows.movable_unit(unit).then(|| Joining::new(unit));
    }

    pub(crate) fn aim_joining(&mut self, at: Point<f64, Logical>, guided: bool) -> bool {
        let Some(dragged) = self.windows.joining.as_ref().map(Joining::dragged) else {
            return false;
        };
        let (place, guide) = self.windows.aim_place(dragged, at, guided);
        let output = self.windows.desktop.output_at(at);
        let anchor = self.windows.real_windows(dragged).first().copied();
        let preview = place
            .and_then(|place| self.windows.preview_of(place))
            .zip(output)
            .zip(anchor)
            .map(|((rect, output), anchor)| PreviewAim {
                rect,
                output,
                anchor,
            });
        let Some(joining) = &mut self.windows.joining else {
            return false;
        };
        let changed = joining.place != place || joining.guide != guide || joining.output != output;
        joining.place = place;
        joining.guide = guide;
        joining.output = output;
        self.animations.aim_join_preview(preview);
        self.animations
            .aim_join_guide(guide.zip(output).map(|(guided, output)| GuideAim {
                pane: guided.pane,
                aim: guided.aim,
                output,
            }));
        if changed {
            self.frames.request_all();
        }
        place.is_some()
    }

    pub(crate) fn aim_joining_nowhere(&mut self) {
        let Some(joining) = &mut self.windows.joining else {
            return;
        };
        if joining.place.is_some() || joining.guide.is_some() {
            self.frames.request_all();
        }
        joining.place = None;
        joining.guide = None;
        self.animations.aim_join_preview(None);
        self.animations.aim_join_guide(None);
    }

    pub(crate) fn joining_dropped(&mut self) -> bool {
        let Some(joining) = self.windows.joining.take() else {
            return false;
        };
        self.animations.aim_join_preview(None);
        self.animations.aim_join_guide(None);
        self.frames.request_all();
        let Some(place) = joining.place else {
            return false;
        };
        self.join(joining.dragged, place)
    }
}

pub(crate) fn stage_joining(
    windows: &Windows,
    animations: &Animations,
    output: OutputId,
    screen: View,
    palette: Palette,
) -> Option<JoinPreview> {
    let joining = windows
        .joining
        .as_ref()
        .filter(|joining| joining.output == Some(output));
    let mut anchor =
        joining.and_then(|joining| windows.real_windows(joining.dragged).first().copied());
    let mut pieces = Vec::new();
    if let Some(shown) = animations
        .join_preview()
        .filter(|shown| shown.output == output)
    {
        anchor = anchor.or(Some(shown.anchor));
        let (rect, alpha) = (shown.rect, shown.alpha);
        pieces.push(Piece::outlined(
            RoundedRect::new(
                screen.exact(rect),
                screen.radii(CornerRadii::uniform(PREVIEW_RADIUS)),
            ),
            palette.selection.with_alpha(PREVIEW_ALPHA * alpha),
            OUTLINE_WIDTH * screen.scale as f32,
            palette.selection.scale_alpha(alpha),
        ));
    }
    if let Some(guide) = animations
        .join_guide()
        .filter(|guide| guide.output == output)
    {
        let alpha = guide.alpha;
        for (aim, target) in Guide::over(guide.pane).targets() {
            let chosen = guide.aim == Some(aim);
            let fill = match chosen {
                true => palette.selection,
                false => palette.surface,
            };
            pieces.push(Piece::outlined(
                RoundedRect::new(
                    screen.exact(target),
                    screen.radii(CornerRadii::uniform(TARGET_RADIUS)),
                ),
                fill.scale_alpha(alpha),
                screen.scale as f32,
                palette.outline.scale_alpha(alpha),
            ));
            let mark = match chosen {
                true => palette.on_selection,
                false => palette.selection,
            };
            pieces.push(Piece::filled(
                RoundedRect::new(
                    screen.exact(mark_rect(target, aim)),
                    screen.radii(CornerRadii::uniform(TARGET_RADIUS / 2.0)),
                ),
                mark.scale_alpha(alpha),
            ));
        }
    }
    let window = anchor?;
    Panel::new(pieces, 1.0).map(|panel| JoinPreview { window, panel })
}

fn mark_rect(target: Rect<f64, Logical>, aim: Aim) -> Rect<f64, Logical> {
    let inner = Rect::new(
        Point::new(target.loc.x + MARK_INSET, target.loc.y + MARK_INSET),
        Size::new(
            (target.size.w - MARK_INSET * 2.0).max(0.0),
            (target.size.h - MARK_INSET * 2.0).max(0.0),
        ),
    );
    let (half_w, half_h) = (inner.size.w / 2.0, inner.size.h / 2.0);
    match aim {
        Aim::Tab => inner,
        Aim::Side(side) => match side {
            Direction::Left => Rect::new(inner.loc, Size::new(half_w, inner.size.h)),
            Direction::Right => Rect::new(
                Point::new(inner.loc.x + half_w, inner.loc.y),
                Size::new(half_w, inner.size.h),
            ),
            Direction::Up => Rect::new(inner.loc, Size::new(inner.size.w, half_h)),
            Direction::Down => Rect::new(
                Point::new(inner.loc.x, inner.loc.y + half_h),
                Size::new(inner.size.w, half_h),
            ),
        },
    }
}
