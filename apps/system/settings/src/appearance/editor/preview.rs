use std::ops::Range;

use rikka_app::prelude::*;
use rikka_theme::{Ansi, EditorColor, EditorColors, Palette, Syntax, TerminalColor, Token};
use rikka_widgets::{column, row};

const SIDEBAR: f32 = 132.0;
const CHIP: f32 = 14.0;
const PANE_HEIGHT: f32 = 168.0;
const FIELD_WIDTH: f32 = 160.0;
const MARK_WIDTH: f32 = 3.0;

const SIDEBAR_ITEMS: [&str; 3] = [
    "settings.appearance.editor.preview.inbox",
    "settings.appearance.editor.preview.drafts",
    "settings.appearance.editor.preview.archive",
];

#[derive(Clone, Copy)]
struct Piece {
    text: &'static str,
    token: Token,
    mark: Option<EditorColor>,
}

const fn piece(text: &'static str, token: Token) -> Piece {
    Piece {
        text,
        token,
        mark: None,
    }
}

const fn marked(text: &'static str, token: Token, mark: EditorColor) -> Piece {
    Piece {
        text,
        token,
        mark: Some(mark),
    }
}

#[derive(Clone, Copy)]
enum Change {
    Kept,
    Inserted,
    Removed,
}

impl Change {
    fn colors(self, editor: EditorColors) -> (Color, Color) {
        match self {
            Change::Kept => (Color::TRANSPARENT, Color::TRANSPARENT),
            Change::Inserted => (
                editor.color(EditorColor::Inserted),
                editor.color(EditorColor::GutterAdded),
            ),
            Change::Removed => (
                editor.color(EditorColor::Removed),
                editor.color(EditorColor::GutterDeleted),
            ),
        }
    }
}

const CODE: [(Change, &[Piece]); 6] = [
    (
        Change::Kept,
        &[piece("// Greets every guest", Token::Comment)],
    ),
    (
        Change::Kept,
        &[
            piece("fn", Token::Keyword),
            piece(" ", Token::Variable),
            marked("greet", Token::Function, EditorColor::Selection),
            piece("(", Token::Punctuation),
            piece("name", Token::Parameter),
            piece(": ", Token::Punctuation),
            piece("&", Token::Operator),
            piece("str", Token::Type),
            piece(") -> ", Token::Punctuation),
            piece("String", Token::Type),
            piece(" {", Token::Punctuation),
        ],
    ),
    (
        Change::Removed,
        &[
            piece("    let", Token::Keyword),
            piece(" count ", Token::Variable),
            piece("=", Token::Operator),
            piece(" ", Token::Variable),
            piece("41", Token::Number),
            piece(";", Token::Punctuation),
        ],
    ),
    (
        Change::Inserted,
        &[
            piece("    let", Token::Keyword),
            piece(" count ", Token::Variable),
            piece("=", Token::Operator),
            piece(" ", Token::Variable),
            piece("42", Token::Number),
            piece(";", Token::Punctuation),
        ],
    ),
    (
        Change::Kept,
        &[
            piece("    format!", Token::Function),
            piece("(", Token::Punctuation),
            piece("\"Hello, {", Token::String),
            marked("name", Token::String, EditorColor::FindMatch),
            piece("}!", Token::String),
            piece("\\n", Token::Escape),
            piece("\"", Token::String),
            piece(")", Token::Punctuation),
        ],
    ),
    (Change::Kept, &[piece("}", Token::Punctuation)]),
];

type Cells = &'static [(&'static str, TerminalColor)];

const TERMINAL: [Cells; 5] = [
    &[
        ("rikka", TerminalColor::Green),
        (" ~/src ", TerminalColor::Blue),
        ("$ ", TerminalColor::Foreground),
        ("ls", TerminalColor::Foreground),
    ],
    &[
        ("build.sh  ", TerminalColor::Green),
        ("docs/  ", TerminalColor::Blue),
        ("notes.txt", TerminalColor::SelectionForeground),
    ],
    &[
        ("rikka", TerminalColor::Green),
        (" ~/src ", TerminalColor::Blue),
        ("$ ", TerminalColor::Foreground),
        ("git diff --stat", TerminalColor::Foreground),
    ],
    &[
        (" theme.toml | 4 ", TerminalColor::Foreground),
        ("++", TerminalColor::Green),
        ("--", TerminalColor::Red),
    ],
    &[
        ("warning: ", TerminalColor::Yellow),
        ("1 file changed", TerminalColor::BrightBlack),
    ],
];

pub(super) fn view(theme: &Theme) -> impl View {
    let colors = theme.opaque_palette();
    column! {
        window(colors);
        row! {
            terminal(theme.ansi()).grow(1.0);
            code(colors, theme.syntax(), theme.editor()).grow(1.0);
        }
        .gap(Space::SNUG)
        .fill_width();
    }
    .gap(Space::SNUG)
    .fill_width()
}

fn window(colors: Palette) -> impl View {
    container(
        row! {
            container(
                column! {
                    for (index, key) in SIDEBAR_ITEMS.iter().enumerate() {
                        sidebar_item(colors, Label::translated(key), index == 0);
                    }
                }
                .gap(Space::TIGHT),
            )
            .background(colors.surface)
            .radius(Corner::Item)
            .padding(Space::SNUG)
            .width(SIDEBAR)
            .fill_height();
            content(colors).grow(1.0);
        }
        .gap(Space::SNUG)
        .fill(),
    )
    .background(colors.background)
    .border(1.0, colors.outline)
    .radius(Corner::Panel)
    .padding(Space::SNUG)
    .fill_width()
    .height(PANE_HEIGHT)
}

fn sidebar_item(colors: Palette, label: Label, selected: bool) -> impl View {
    let (fill, ink) = match selected {
        true => (colors.selection, colors.on_selection),
        false => (Color::TRANSPARENT, colors.text),
    };
    container(text(label).label().no_wrap().color(ink))
        .background(fill)
        .radius(Corner::Item)
        .padding(Space::TIGHT)
        .fill_width()
}

fn content(colors: Palette) -> Flex {
    column! {
        text(tr!("settings.appearance.editor.preview.title"))
            .subheading()
            .semibold()
            .no_wrap()
            .color(colors.text);
        text(tr!("settings.appearance.editor.preview.body"))
            .caption()
            .color(colors.text_muted);
        container(
            text(tr!("settings.appearance.editor.preview.search"))
                .caption()
                .no_wrap()
                .color(colors.text_muted),
        )
        .background(colors.surface_variant)
        .border(1.0, colors.outline)
        .radius(Corner::Control)
        .padding(Space::TIGHT)
        .width(FIELD_WIDTH);
        row! {
            pill(colors.accent, colors.on_accent, tr!("settings.appearance.editor.preview.primary"));
            pill(colors.surface_variant, colors.text, tr!("settings.appearance.editor.preview.secondary"));
        }
        .gap(Space::TIGHT);
        row! {
            pill(colors.danger, colors.on_danger, tr!("settings.appearance.editor.preview.error"));
            pill(colors.warning, colors.on_warning, tr!("settings.appearance.editor.preview.warning"));
            pill(colors.success, colors.on_success, tr!("settings.appearance.editor.preview.success"));
        }
        .gap(Space::TIGHT);
    }
    .gap(Space::SNUG)
}

fn pill(fill: Color, ink: Color, label: Label) -> impl View {
    container(text(label).caption().semibold().no_wrap().color(ink))
        .background(fill)
        .radius(Corner::Control)
        .padding(Inset::xy(Space::SNUG, Space::TIGHT))
}

fn terminal(ansi: Ansi) -> Container {
    container(
        column! {
            for cells in TERMINAL {
                line(cells.iter().map(|(text, color)| {
                    let ground = (*color == TerminalColor::SelectionForeground)
                        .then_some(ansi.selection_background);
                    (*text, ansi.color(*color), ground)
                }));
            }
            column! {
                for bright in [false, true] {
                    row! {
                        for index in 0..8 {
                            container(spacer())
                                .background(ansi.colors[index + usize::from(bright) * 8])
                                .radius(Corner::Detail)
                                .width(CHIP)
                                .height(CHIP);
                        }
                    }
                    .gap(Space::TIGHT);
                }
            }
            .gap(Space::TIGHT);
        }
        .gap(Space::TIGHT),
    )
    .background(ansi.background)
    .radius(Corner::Item)
    .padding(Space::SNUG)
    .fill_width()
    .height(PANE_HEIGHT)
}

fn code(colors: Palette, syntax: Syntax, editor: EditorColors) -> Container {
    container(
        column! {
            for (change, pieces) in CODE {
                code_line(change, pieces, syntax, editor);
            }
        }
        .fill_width(),
    )
    .background(colors.background)
    .border(1.0, colors.outline)
    .radius(Corner::Item)
    .padding(Space::SNUG)
    .fill_width()
    .height(PANE_HEIGHT)
}

fn code_line(change: Change, pieces: &[Piece], syntax: Syntax, editor: EditorColors) -> impl View {
    let (ground, mark) = change.colors(editor);
    container(
        row! {
            container(spacer())
                .background(mark)
                .radius(Corner::Detail)
                .width(MARK_WIDTH)
                .fill_height();
            line(pieces.iter().map(|piece| {
                let ground = piece.mark.map(|mark| editor.color(mark));
                (piece.text, syntax.color(piece.token), ground)
            }));
        }
        .gap(Space::TIGHT)
        .align_items(Align::Stretch)
        .fill_width(),
    )
    .background(ground)
    .fill_width()
}

fn line<'a>(pieces: impl Iterator<Item = (&'a str, Color, Option<Color>)>) -> impl View {
    let mut content = String::new();
    let mut spans = Vec::new();
    let mut fills = Vec::new();
    for (piece, color, ground) in pieces {
        let range: Range<usize> = content.len()..content.len() + piece.len();
        content.push_str(piece);
        if let Some(ground) = ground {
            fills.push(SpanFill::new(range.clone(), ground));
        }
        spans.push(TextSpan::new(range).color(color));
    }
    rich_text(content)
        .spans(spans)
        .fills(fills)
        .caption()
        .family(Family::Monospace)
        .no_wrap()
}
