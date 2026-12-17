use rikka_text_font::{OutlineScratch, OutlineSink, Tag};

use crate::icon_files;

const FILL: Tag = Tag::new(b"FILL");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IconFont {
    #[default]
    MaterialSymbols,
    FontAwesomeBrands,
    #[cfg(unix)]
    NerdSymbols,
}

impl IconFont {
    pub const fn file(self) -> &'static str {
        match self {
            Self::MaterialSymbols => "MaterialSymbolsRounded.ttf",
            Self::FontAwesomeBrands => "FontAwesomeBrands.otf",
            #[cfg(unix)]
            Self::NerdSymbols => "SymbolsNerdFontMono.ttf",
        }
    }

    #[must_use]
    pub fn covers(self, glyph: char) -> bool {
        icon_files::font(self)
            .and_then(|font| font.charmap()?.map(u32::from(glyph)))
            .is_some_and(|found| found.0 != 0)
    }

    pub fn outline(self, glyph: char, filled: bool, path: &mut impl OutlineSink) -> Option<u16> {
        let font = icon_files::font(self)?;
        let id = font
            .charmap()?
            .map(u32::from(glyph))
            .filter(|id| id.0 != 0)?;
        let fill = if filled { 1.0 } else { 0.0 };
        let location = font.location([(FILL, fill)]);
        font.outline(id, &location, &mut OutlineScratch::default(), path)
            .ok()?;
        Some(font.units_per_em())
    }

    pub(crate) const fn middle(self) -> f32 {
        match self {
            Self::MaterialSymbols => 0.5,
            Self::FontAwesomeBrands => 0.375,
            #[cfg(unix)]
            Self::NerdSymbols => 0.3,
        }
    }
}
