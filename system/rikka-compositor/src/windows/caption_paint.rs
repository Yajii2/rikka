use rikka_compositor_caption::{Button, Caption};
use rikka_compositor_desktop::WindowId;
use rikka_types::Color;

use super::Windows;
use super::caption_pointer::Lit;
use super::group::{StripTab, StripTabs};
use crate::policy::CaptionLook;
use crate::render::{ButtonPaint, CaptionContent, CaptionPaint, TabPaint, TabsPaint};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ButtonLight {
    pub(crate) amount: f32,
    pub(crate) pressed: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct CaptionFocus {
    pub(crate) frame: f32,
    pub(crate) title: f32,
}

impl CaptionFocus {
    pub(crate) fn whole(amount: f32) -> Self {
        Self {
            frame: amount,
            title: amount,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct StripMotion {
    pub(crate) pill: f64,
    pub(crate) slots: Vec<f64>,
}

impl Windows {
    pub(crate) fn caption_of(&self, window: WindowId) -> Option<Caption> {
        if self.group_of(window).is_some() {
            return self.strip_caption(window);
        }
        let record = self.desktop.window(window)?;
        let frame = record.frame();
        if record.is_group() {
            return Some(
                Caption::new(record.geometry().size)
                    .with_reach(frame.reach)
                    .with_buttons(false),
            );
        }
        if frame.title == 0 {
            return None;
        }
        let policy = self.desktop.policy(window)?;
        let decorated = policy.decorated.as_ref()?;
        Some(
            Caption::new(record.geometry().size)
                .with_reach(frame.reach)
                .with_resizable(decorated.resizable)
                .with_maximized(policy.mode.enlargements().maximized),
        )
    }

    pub(crate) fn caption_paint(
        &self,
        window: WindowId,
        look: CaptionLook,
        focus: CaptionFocus,
        light: impl Fn(Lit) -> ButtonLight,
        motion: Option<&StripMotion>,
    ) -> Option<CaptionPaint> {
        let caption = self.caption_of(window)?;
        let geometry = self.desktop.window(window)?.geometry();
        let frame_colour = look.title_unfocused.mix(look.title, focus.frame);
        let title_colour = look.title_unfocused.mix(look.title, focus.title);
        let buttons = caption
            .buttons()
            .map(|(button, _)| button_paint(look, button, frame_colour, light(Lit::Button(button))))
            .collect();
        let tabs = caption.tabs().and_then(|_| self.strip_tabs(window));
        let (content, title_size) = match tabs {
            Some(StripTabs { tabs, selected }) => {
                let resting = StripMotion {
                    pill: selected as f64,
                    slots: (0..tabs.len()).map(|index| index as f64).collect(),
                };
                let motion = motion
                    .filter(|motion| motion.slots.len() == tabs.len())
                    .unwrap_or(&resting);
                (
                    CaptionContent::Tabs(tabs_paint(
                        &tabs,
                        motion,
                        look,
                        title_colour,
                        &light,
                        caption.new_tab().is_some(),
                    )),
                    look.tab_size,
                )
            }
            None => {
                let title = match self.group_of(window) {
                    Some(_) => self.member_title(window)?,
                    None => self
                        .desktop
                        .policy(window)?
                        .decorated
                        .as_ref()?
                        .title
                        .clone(),
                };
                (CaptionContent::Title(title), look.title_size)
            }
        };
        let fill = caption.is_framed().then_some(look.fill);
        Some(CaptionPaint {
            caption,
            geometry,
            content,
            title_colour,
            title_size,
            fill,
            separator: look.separator,
            buttons,
            steady: false,
        })
    }
}

fn tabs_paint(
    tabs: &[StripTab],
    motion: &StripMotion,
    look: CaptionLook,
    ink: Color,
    light: &impl Fn(Lit) -> ButtonLight,
    opens: bool,
) -> TabsPaint {
    let pill = motion.pill;
    let lit = |lit: Lit| light(lit).amount;
    let hover = (0..tabs.len())
        .map(|index| (index, lit(Lit::Tab(index))))
        .filter(|(_, amount)| *amount > 0.0)
        .max_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(index, amount)| (motion.slots[index], look.hover.scale_alpha(amount)));
    let close_hover = (0..tabs.len())
        .map(|index| (index, lit(Lit::Close(index))))
        .filter(|(_, amount)| *amount > 0.0)
        .max_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(index, amount)| (index, look.hover.scale_alpha(amount)));
    TabsPaint {
        tabs: tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let at = motion.slots[index];
                let emphasis = (1.0 - (pill - at).abs()).clamp(0.0, 1.0) as f32;
                TabPaint {
                    at,
                    title: tab.title.clone(),
                    icon: tab.icon,
                    ink: ink.mix(look.on_selection, emphasis),
                    strong: emphasis >= 0.5,
                    close: tab.closable.then_some(look.title_unfocused),
                }
            })
            .collect(),
        selection: Some((pill, look.selection)),
        hover,
        close_hover,
        divider: look.separator,
        new: opens.then_some(ink),
    }
}

fn button_paint(
    look: CaptionLook,
    button: Button,
    resting: Color,
    light: ButtonLight,
) -> ButtonPaint {
    let (fill, glyph) = match (button, light.pressed) {
        (Button::Close, true) => (
            look.danger_pressed,
            resting.mix(look.on_danger, light.amount),
        ),
        (Button::Close, false) => (look.danger, resting.mix(look.on_danger, light.amount)),
        (Button::Minimize | Button::Maximize | Button::Restore, true) => (look.press, resting),
        (Button::Minimize | Button::Maximize | Button::Restore, false) => (look.hover, resting),
    };
    ButtonPaint {
        button,
        fill: fill.scale_alpha(light.amount),
        glyph,
    }
}
