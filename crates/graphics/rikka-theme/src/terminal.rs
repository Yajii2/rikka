use crate::overrides::ColorKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TerminalColor {
    Foreground,
    Background,
    Cursor,
    CursorText,
    SelectionBackground,
    SelectionForeground,
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    BrightBlack,
    BrightRed,
    BrightGreen,
    BrightYellow,
    BrightBlue,
    BrightMagenta,
    BrightCyan,
    BrightWhite,
}

impl TerminalColor {
    pub const ANSI: [TerminalColor; 16] = [
        TerminalColor::Black,
        TerminalColor::Red,
        TerminalColor::Green,
        TerminalColor::Yellow,
        TerminalColor::Blue,
        TerminalColor::Magenta,
        TerminalColor::Cyan,
        TerminalColor::White,
        TerminalColor::BrightBlack,
        TerminalColor::BrightRed,
        TerminalColor::BrightGreen,
        TerminalColor::BrightYellow,
        TerminalColor::BrightBlue,
        TerminalColor::BrightMagenta,
        TerminalColor::BrightCyan,
        TerminalColor::BrightWhite,
    ];

    #[must_use]
    pub fn ansi_index(self) -> Option<usize> {
        Self::ANSI.iter().position(|color| *color == self)
    }
}

impl ColorKey for TerminalColor {
    const ALL: &'static [TerminalColor] = &[
        TerminalColor::Foreground,
        TerminalColor::Background,
        TerminalColor::Cursor,
        TerminalColor::CursorText,
        TerminalColor::SelectionBackground,
        TerminalColor::SelectionForeground,
        TerminalColor::Black,
        TerminalColor::Red,
        TerminalColor::Green,
        TerminalColor::Yellow,
        TerminalColor::Blue,
        TerminalColor::Magenta,
        TerminalColor::Cyan,
        TerminalColor::White,
        TerminalColor::BrightBlack,
        TerminalColor::BrightRed,
        TerminalColor::BrightGreen,
        TerminalColor::BrightYellow,
        TerminalColor::BrightBlue,
        TerminalColor::BrightMagenta,
        TerminalColor::BrightCyan,
        TerminalColor::BrightWhite,
    ];

    fn slug(self) -> &'static str {
        match self {
            TerminalColor::Foreground => "foreground",
            TerminalColor::Background => "background",
            TerminalColor::Cursor => "cursor",
            TerminalColor::CursorText => "cursor-text",
            TerminalColor::SelectionBackground => "selection-background",
            TerminalColor::SelectionForeground => "selection-foreground",
            TerminalColor::Black => "black",
            TerminalColor::Red => "red",
            TerminalColor::Green => "green",
            TerminalColor::Yellow => "yellow",
            TerminalColor::Blue => "blue",
            TerminalColor::Magenta => "magenta",
            TerminalColor::Cyan => "cyan",
            TerminalColor::White => "white",
            TerminalColor::BrightBlack => "bright-black",
            TerminalColor::BrightRed => "bright-red",
            TerminalColor::BrightGreen => "bright-green",
            TerminalColor::BrightYellow => "bright-yellow",
            TerminalColor::BrightBlue => "bright-blue",
            TerminalColor::BrightMagenta => "bright-magenta",
            TerminalColor::BrightCyan => "bright-cyan",
            TerminalColor::BrightWhite => "bright-white",
        }
    }
}
