use rikka_app::prelude::*;
use rikka_theme::{AccentPreset, Role, Theme, Variant};
use rikka_widgets::{column, row};

use crate::appearance::component::Appearance;
use crate::appearance::editor::{
    Editor, Mode, change, choose_mode, preview, rename, revert, swatches,
};

const NAME_LIMIT: usize = 64;
const NAME_WIDTH: f32 = 240.0;
const PRESET: f32 = 22.0;
const FIXED: &str = "settings-appearance-editor-fixed";
const VARIANTS: [Variant; 2] = [Variant::Light, Variant::Dark];

pub(in crate::appearance) fn view(editor: &Editor) -> impl View {
    let spec = editor.draft.spec();
    let theme = Theme::from_spec(spec);
    let mode_at = Mode::ALL
        .iter()
        .position(|mode| *mode == editor.mode)
        .unwrap_or_default();
    column! {
        header(editor);
        row! {
            segmented(VARIANTS.iter().position(|variant| *variant == spec.variant).unwrap_or_default())
                .segments(VARIANTS.map(|variant| match variant {
                    Variant::Light => tr!("settings.appearance.variants.light"),
                    Variant::Dark => tr!("settings.appearance.variants.dark"),
                }))
                .on_select(|appearance: &mut Appearance, at: usize| {
                    if let Some(variant) = VARIANTS.get(at).copied() {
                        change(appearance, true, |draft| draft.turn(variant));
                    }
                })
                .grow(1.0);
            segmented(mode_at)
                .segments(Mode::ALL.map(Mode::label))
                .on_select(|appearance: &mut Appearance, at: usize| {
                    if let Some(mode) = Mode::ALL.get(at).copied() {
                        choose_mode(appearance, mode);
                    }
                })
                .grow(1.0);
        }
        .gap(Space::SNUG)
        .align_items(Align::Center)
        .fill_width();
        card(preview::view(&theme));
        page_stack(
            mode_at,
            match editor.mode {
                Mode::Simple => simple(editor).build(),
                Mode::Detailed => swatches::view(editor, &theme).build(),
            },
        )
        .fill_width();
    }
    .gap(Space::ROOMY)
    .fill_width()
}

fn header(editor: &Editor) -> impl View {
    let draft = &editor.draft;
    let trying = editor.trying;
    let revertible = !draft.is_new() && draft.is_modified();
    let deletable = draft.file().is_some();
    let named = !editor.name.text().trim().is_empty();
    row! {
        button(icon(MaterialSymbol::ARROW_BACK))
            .ghost()
            .icon_only()
            .on_press(Appearance::leave_editor);
        text_field(&editor.name)
            .max_len(NAME_LIMIT)
            .placeholder(tr!("settings.appearance.editor.name"))
            .error(!named)
            .on_change(|| {})
            .on_blur(rename)
            .on_submit(rename)
            .width(NAME_WIDTH);
        spacer();
        button(row! {
            icon(MaterialSymbol::VISIBILITY);
            text(tr!("settings.appearance.editor.try-on"));
        }.gap(Space::TIGHT).align_items(Align::Center))
        .variant(match trying {
            true => ButtonVariant::Primary,
            false => ButtonVariant::Secondary,
        })
        .on_press(move |appearance: &mut Appearance| appearance.try_on(!trying));
        button(text(tr!("settings.appearance.editor.save")))
            .primary()
            .enabled(named && draft.is_modified())
            .loading(editor.saving)
            .on_press(|appearance: &mut Appearance| appearance.save(None));
        menu_button(icon(MaterialSymbol::MORE_VERT), move || {
            let mut items = vec![
                menu_item(tr!("settings.appearance.actions.export"))
                    .icon(MaterialSymbol::DOWNLOAD)
                    .on_press(Appearance::export_draft),
                menu_item(tr!("settings.appearance.editor.revert"))
                    .icon(MaterialSymbol::UNDO)
                    .enabled(revertible)
                    .on_press(revert),
            ];
            if deletable {
                items.push(menu_separator());
                items.push(
                    menu_item(tr!("settings.appearance.actions.delete"))
                        .icon(MaterialSymbol::DELETE)
                        .on_press(Appearance::delete_draft),
                );
            }
            items
        })
        .ghost()
        .icon_only()
        .align_end();
    }
    .gap(Space::SNUG)
    .align_items(Align::Center)
    .fill_width()
}

fn simple(editor: &Editor) -> impl View {
    let spec = editor.draft.spec();
    let base = spec.colors.base();
    let accent = spec.colors.accent();
    let fixed = editor.draft.overrides();
    column! {
        (fixed > 0).then(|| {
            motion::unfold(
                FIXED,
                container(
                    banner(tr!("settings.appearance.editor.fixed", count = fixed))
                        .symbol(MaterialSymbol::TUNE)
                        .tint(palette().text_muted)
                        .on_dismiss(
                            tr!("settings.appearance.editor.derive-all"),
                            |appearance: &mut Appearance| {
                                change(appearance, true, |draft| draft.derive_all());
                            },
                        ),
                )
                .surface()
                .radius(Corner::Panel)
                .padding(Space::NORMAL),
            )
        });
        field(
            tr!("settings.appearance.editor.roles.base"),
            swatches::well(base, |draft, color| draft.set(Role::Base, color)),
        );
        field(
            tr!("settings.appearance.editor.roles.accent"),
            row! {
                for preset in AccentPreset::ALL {
                    preset_button(preset.fitted(accent), preset);
                }
                swatches::well(accent, |draft, color| draft.set(Role::Accent, color));
            }
            .gap(Space::TIGHT)
            .align_items(Align::Center),
        );
    }
    .gap(Space::SNUG)
    .fill_width()
}

fn preset_button(color: Color, preset: AccentPreset) -> impl View {
    button(
        container(spacer())
            .background(color)
            .radius(PRESET / 2.0)
            .width(PRESET)
            .height(PRESET),
    )
    .ghost()
    .icon_only()
    .small()
    .on_press(move |appearance: &mut Appearance| {
        change(appearance, true, |draft| draft.set(Role::Accent, color));
    })
    .tooltip(Label::translated(&format!(
        "settings.appearance.accent.{}",
        preset.slug()
    )))
}
