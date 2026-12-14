use rikka_app::prelude::*;
use rikka_theme::{
    ColorKey, Contrast, EditorColor, ResolvedColors, Role, TerminalColor, Theme, ThemeSpec, Token,
};
use rikka_widgets::{column, row};
use settings_themes::Draft;

use crate::appearance::component::Appearance;
use crate::appearance::editor::{Editor, change, toggle_group};

const AAA: f32 = 7.0;
const TWISTIE: f32 = 16.0;
const HEX_WIDTH: f32 = 72.0;
const RATIO_WIDTH: f32 = 96.0;
const STATE_WIDTH: f32 = 72.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Group {
    Surfaces,
    Inks,
    Accents,
    Hues,
    Terminal,
    Syntax,
    Editing,
}

impl Group {
    const ALL: [Group; 7] = [
        Group::Surfaces,
        Group::Inks,
        Group::Accents,
        Group::Hues,
        Group::Terminal,
        Group::Syntax,
        Group::Editing,
    ];

    fn label(self) -> Label {
        Label::translated(match self {
            Group::Surfaces => "settings.appearance.editor.groups.surfaces",
            Group::Inks => "settings.appearance.editor.groups.inks",
            Group::Accents => "settings.appearance.editor.groups.accents",
            Group::Hues => "settings.appearance.editor.groups.hues",
            Group::Terminal => "settings.appearance.editor.groups.terminal",
            Group::Syntax => "settings.appearance.editor.groups.syntax",
            Group::Editing => "settings.appearance.editor.groups.editing",
        })
    }

    fn entries(self) -> Vec<Entry> {
        let roles = |roles: &[Role]| roles.iter().copied().map(Entry::Role).collect();
        match self {
            Group::Surfaces => roles(&[Role::Base, Role::Surface, Role::Overlay, Role::Border]),
            Group::Inks => roles(&[Role::Text, Role::Subtext, Role::Muted, Role::Cursor]),
            Group::Accents => roles(&[Role::Accent, Role::Error, Role::Warning, Role::Success]),
            Group::Hues => roles(&[
                Role::Red,
                Role::Orange,
                Role::Yellow,
                Role::Green,
                Role::Cyan,
                Role::Blue,
                Role::Purple,
                Role::Magenta,
            ]),
            Group::Terminal => TerminalColor::ALL
                .iter()
                .copied()
                .map(Entry::Terminal)
                .collect(),
            Group::Syntax => Token::ALL.into_iter().map(Entry::Syntax).collect(),
            Group::Editing => EditorColor::ALL.into_iter().map(Entry::Editing).collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Entry {
    Role(Role),
    Terminal(TerminalColor),
    Syntax(Token),
    Editing(EditorColor),
}

impl Entry {
    fn label(self) -> Label {
        Label::translated(&match self {
            Entry::Role(role) => format!("settings.appearance.editor.roles.{}", role.slug()),
            Entry::Terminal(color) => {
                format!("settings.appearance.editor.terminal.{}", color.slug())
            }
            Entry::Syntax(token) => format!("settings.appearance.editor.syntax.{}", token.slug()),
            Entry::Editing(color) => {
                format!("settings.appearance.editor.editing.{}", color.slug())
            }
        })
    }

    fn is_tint(self) -> bool {
        matches!(self, Entry::Editing(color) if !color.is_mark())
    }

    fn is_required(self) -> bool {
        matches!(self, Entry::Role(role) if role.is_required())
    }

    fn declared(self, spec: &ThemeSpec) -> Option<Color> {
        match self {
            Entry::Role(role) => spec.colors.get(role),
            Entry::Terminal(color) => spec.terminal.get(color),
            Entry::Syntax(token) => spec.syntax.get(token),
            Entry::Editing(color) => spec.editor.get(color),
        }
    }

    fn shown(self, seen: &Seen<'_>) -> Color {
        match self {
            Entry::Role(role) => seen.colors.get(role),
            Entry::Terminal(color) => seen.theme.ansi().color(color),
            Entry::Syntax(token) => seen.theme.syntax().color(token),
            Entry::Editing(color) => seen.theme.editor().color(color),
        }
    }

    fn ground(self, seen: &Seen<'_>) -> Option<Color> {
        let Seen { spec, theme, .. } = seen;
        match self {
            Entry::Role(
                Role::Base | Role::Surface | Role::Overlay | Role::Border | Role::Cursor,
            ) => None,
            Entry::Role(_) => Some(spec.colors.base()),
            Entry::Terminal(
                TerminalColor::Background
                | TerminalColor::Cursor
                | TerminalColor::SelectionBackground,
            ) => None,
            Entry::Terminal(TerminalColor::CursorText) => Some(theme.ansi().cursor),
            Entry::Terminal(TerminalColor::SelectionForeground) => {
                Some(theme.ansi().selection_background)
            }
            Entry::Terminal(_) => Some(theme.ansi().background),
            Entry::Syntax(_) => Some(theme.opaque_palette().background),
            Entry::Editing(_) => None,
        }
    }

    fn set(self, draft: &mut Draft, color: Color) {
        match self {
            Entry::Role(role) => draft.set(role, color),
            Entry::Terminal(terminal) => draft.set_terminal(terminal, color),
            Entry::Syntax(token) => draft.set_syntax(token, color),
            Entry::Editing(editing) => draft.set_editor(editing, color),
        }
    }

    fn derive(self, draft: &mut Draft) {
        match self {
            Entry::Role(role) => draft.derive(role),
            Entry::Terminal(terminal) => draft.derive_terminal(terminal),
            Entry::Syntax(token) => draft.derive_syntax(token),
            Entry::Editing(color) => draft.derive_editor(color),
        }
    }
}

struct Seen<'a> {
    spec: &'a ThemeSpec,
    theme: &'a Theme,
    colors: ResolvedColors,
}

pub(super) fn view(editor: &Editor, theme: &Theme) -> impl View {
    let spec = editor.draft.spec();
    let seen = Seen {
        spec,
        theme,
        colors: spec.colors.resolve(spec.variant),
    };
    column! {
        for group in Group::ALL {
            group_view(&seen, group, editor.open.contains(&group));
        }
    }
    .gap(Space::SNUG)
    .fill_width()
}

fn group_view(seen: &Seen<'_>, group: Group, open: bool) -> impl View {
    column! {
        button(
            row! {
                twistie(open, TWISTIE, palette().text_muted);
                text(group.label()).label().semibold();
            }
            .gap(Space::TIGHT)
            .align_items(Align::Center),
        )
        .ghost()
        .on_press(move |appearance: &mut Appearance| toggle_group(appearance, group));
        collapsible(open.then(|| {
            column! {
                for entry in group.entries() {
                    entry_row(seen, entry);
                }
            }
            .gap(Space::TIGHT)
            .fill_width()
        }))
        .fill_width();
    }
    .align_items(Align::Start)
    .fill_width()
}

fn entry_row(seen: &Seen<'_>, entry: Entry) -> impl View {
    let shown = entry.shown(seen);
    let declared = entry.declared(seen.spec).is_some();
    let ground = entry.ground(seen);
    row! {
        text(entry.label()).body().no_wrap().grow(1.0);
        ground.map(|ground| contrast(shown, ground)).unwrap_or_else(|| {
            spacer().width(RATIO_WIDTH).build()
        });
        text(shown.to_hex())
            .caption()
            .muted()
            .family(Family::Monospace)
            .no_wrap()
            .width(HEX_WIDTH);
        swatch(shown, entry.is_tint(), move |draft, color| entry.set(draft, color));
        container(motion::swap(
            (entry, declared),
            match (declared, entry.is_required()) {
                (true, false) => button(icon(MaterialSymbol::RESTART_ALT))
                    .ghost()
                    .icon_only()
                    .small()
                    .on_press(move |appearance: &mut Appearance| {
                        change(appearance, true, |draft| entry.derive(draft));
                    })
                    .tooltip(tr!("settings.appearance.editor.derive")),
                (true, true) => spacer().build(),
                (false, _) => text(tr!("settings.appearance.editor.derived"))
                    .caption()
                    .faint()
                    .no_wrap()
                    .build(),
            },
        ))
        .width(STATE_WIDTH);
    }
    .gap(Space::SNUG)
    .align_items(Align::Center)
    .fill_width()
}

pub(super) fn well(color: Color, set: impl Fn(&mut Draft, Color) + Clone + 'static) -> impl View {
    swatch(color, false, set)
}

fn swatch(
    color: Color,
    alpha: bool,
    set: impl Fn(&mut Draft, Color) + Clone + 'static,
) -> impl View {
    let committed = set.clone();
    color_well(color)
        .alpha(alpha)
        .on_change(move |appearance: &mut Appearance, color: Color| {
            change(appearance, false, |draft| set(draft, color));
        })
        .on_commit(move |appearance: &mut Appearance, color: Color| {
            change(appearance, true, |draft| committed(draft, color));
        })
}

fn contrast(ink: Color, ground: Color) -> Element {
    let ratio = ground.contrast_ratio(ink);
    let legible = Contrast::Body.ratio();
    let (grade, color) = match ratio {
        ratio if ratio >= AAA => ("AAA ", palette().text_muted),
        ratio if ratio >= legible => ("AA ", palette().text_muted),
        _ => ("", palette().warning),
    };
    row! {
        (ratio < legible).then(|| icon(MaterialSymbol::WARNING).color(palette().warning));
        text(format!("{grade}{ratio:.1}:1"))
            .caption()
            .tabular()
            .no_wrap()
            .color(color);
    }
    .gap(Space::TIGHT)
    .align_items(Align::Center)
    .width(RATIO_WIDTH)
    .build()
}
