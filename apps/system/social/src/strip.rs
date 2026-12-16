use rikka_app::prelude::*;

use crate::social::Social;

pub(crate) fn view(social: &Social) -> Element {
    let parts: Vec<Element> = social
        .services
        .iter()
        .filter_map(|surface| surface.now())
        .collect();
    let shown = (!parts.is_empty()).then(|| {
        row_of(parts)
            .gap(Space::LOOSE)
            .align_items(Align::Center)
            .padding(Inset::xy(Space::NORMAL, Space::SNUG))
            .fill_width()
            .background(palette().surface)
            .any()
    });
    collapsible(shown).fill_width().any()
}
