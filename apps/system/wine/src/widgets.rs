use std::path::Path;
use std::sync::Arc;

use rikka_app::prelude::*;
use rikka_ui::Element;
use rikka_widgets::{column, row};
use wine_bottles::Kind;

pub(crate) fn labelled(symbol: MaterialSymbol, label: impl Into<Label>) -> impl View {
    row! {
        icon(symbol).extent(Length::px(18.0));
        text(label).no_wrap();
    }
    .gap(Space::SNUG)
    .align_items(Align::Center)
}

pub(crate) fn heading(title: impl Into<Label>) -> Element {
    text(title).heading().bold().any()
}

pub(crate) fn stat(symbol: MaterialSymbol, value: impl Into<Label>) -> Element {
    row! {
        icon(symbol).extent(Length::px(15.0)).color(palette().text_muted);
        text(value).caption().muted().no_wrap();
    }
    .gap(Space::TIGHT)
    .align_items(Align::Center)
    .any()
}

pub(crate) fn kind_symbol(kind: Kind) -> MaterialSymbol {
    match kind {
        Kind::Game => MaterialSymbol::SPORTS_ESPORTS,
        Kind::Application => MaterialSymbol::APPS,
    }
}

pub(crate) fn picture(path: Option<&Path>, fallback: MaterialSymbol, size: f32) -> Element {
    let frame = Length::px(size);
    match path {
        Some(path) => image(ImageSource::file(Arc::from(path)))
            .fit(ImageFit::Contain)
            .size(frame, frame)
            .any(),
        None => container(
            icon(fallback)
                .extent(Length::px(size * 0.55))
                .color(palette().accent),
        )
        .center()
        .background(palette().surface_variant)
        .radius(size * 0.25)
        .size(frame, frame)
        .any(),
    }
}

pub(crate) fn status_line(title: impl Into<Label>, problem: Option<Label>) -> Element {
    let (symbol, tint) = match problem {
        None => (MaterialSymbol::CHECK_CIRCLE, palette().success),
        Some(_) => (MaterialSymbol::WARNING, palette().warning),
    };
    row! {
        icon(symbol).filled().extent(Length::px(22.0)).color(tint);
        column! {
            text(title).label().semibold();
            problem.map(|problem| text(problem).caption().muted().fill_width());
        }
        .gap(Space::HAIR)
        .grow(1.0)
        .min_width(0.0);
    }
    .gap(Space::NORMAL)
    .align_items(Align::Center)
    .fill_width()
    .any()
}
