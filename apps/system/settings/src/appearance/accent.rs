use std::rc::Rc;

use rikka_app::prelude::*;
use rikka_theme::{Accent, AccentPreset, MaterialYou, Role};
use rikka_widgets::{column, row};

use crate::appearance::component::Appearance;
use crate::appearance::themes::{Installed, PREVIEW_BORDER, PREVIEW_BORDER_ALPHA};

const TILE_WIDTH: f32 = 72.0;
const SWATCH: f32 = 28.0;

struct Choice {
    accent: Accent,
    color: Color,
    name: Label,
}

pub(super) fn accent(
    appearance: &Appearance,
    worn: Option<&Installed>,
    material: MaterialYou,
) -> impl View {
    let own = worn.map_or_else(
        || Theme::light().opaque_palette().accent,
        |theme| {
            let spec = theme.spec(material);
            spec.colors.resolve(spec.variant).get(Role::Accent)
        },
    );
    let chosen = appearance.accent();
    let choices: Rc<[Choice]> = std::iter::once(Choice {
        accent: Accent::Theme,
        color: own,
        name: tr!("settings.appearance.accent.theme"),
    })
    .chain(AccentPreset::ALL.into_iter().map(|preset| Choice {
        accent: Accent::Preset(preset),
        color: preset.fitted(own),
        name: Label::translated(&format!("settings.appearance.accent.{}", preset.slug())),
    }))
    .collect();
    let selected = choices.iter().position(|choice| choice.accent == chosen);
    let custom = match chosen {
        Accent::Custom(color) => color,
        Accent::Theme | Accent::Preset(_) => own,
    };
    let drawn = Rc::clone(&choices);
    column! {
        text(tr!("settings.appearance.accent.title")).label().muted();
        lazy_tiles(Length::px(TILE_WIDTH), drawn.len(), move |slot| {
            tile(&drawn[slot.index], slot.selected)
        })
        .selected(selected)
        .lit(true)
        .gap(Space::TIGHT)
        .on_select(move |appearance: &mut Appearance, at: usize| {
            if let Some(choice) = choices.get(at) {
                appearance.wear_accent(choice.accent);
            }
        })
        .fill_width();
        field(
            tr!("settings.appearance.accent.custom"),
            row! {
                matches!(chosen, Accent::Custom(_)).then(|| {
                    icon(MaterialSymbol::CHECK).color(palette().accent)
                });
                color_well(custom)
                    .alpha(false)
                    .on_change(|_: Color| {})
                    .on_commit(|appearance: &mut Appearance, color: Color| {
                        appearance.wear_accent(Accent::Custom(color));
                    });
            }
            .gap(Space::SNUG)
            .align_items(Align::Center),
        );
    }
    .gap(Space::SNUG)
    .fill_width()
}

fn tile(choice: &Choice, selected: bool) -> impl View + use<> {
    column! {
        container(spacer())
            .background(choice.color)
            .border(PREVIEW_BORDER, palette().outline.with_alpha(PREVIEW_BORDER_ALPHA))
            .radius(SWATCH / 2.0)
            .width(SWATCH)
            .height(SWATCH);
        text(choice.name.clone())
            .caption()
            .no_wrap()
            .color(palette().ink(selected));
    }
    .gap(Space::TIGHT)
    .padding(Space::SNUG)
    .align_items(Align::Center)
    .fill_width()
}
