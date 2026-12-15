use rikka_app::prelude::*;
use rikka_format::format_duration;
use rikka_widgets::{column, row};
use twitter_core::{Media, MediaKind, PictureSize};

use crate::app::Twitter;
use crate::gallery::Gallery;
use crate::pictures;

const BACKDROP: Color = Color::rgba(0.0, 0.0, 0.0, 0.88);
const CONTROLS: f32 = 40.0;

pub(crate) fn lightbox(twitter: &Twitter) -> Element {
    let gallery = twitter.gallery();
    let Some(viewing) = gallery.viewing() else {
        return spacer().any();
    };
    let tweet = &viewing.tweet;
    let Some(media) = tweet.media.get(viewing.index).cloned() else {
        return spacer().any();
    };
    let count = tweet.media.len();
    let picture = pictures::fetched(&media.picture_url(PictureSize::Large))
        .or_else(|| pictures::fetched(&media.picture_url(PictureSize::Small)));
    let shown = match picture {
        Some(picture) => picture
            .image()
            .fit(ImageFit::Contain)
            .position(0.0, 0.0)
            .fill()
            .any(),
        None => container(spinner()).center().fill().any(),
    };
    let arrow = |symbol: MaterialSymbol, by: isize, label: Label| {
        button(icon(symbol).extent(Length::px(24.0)).color(Color::WHITE))
            .icon_only()
            .secondary()
            .large()
            .on_press(move |gallery: &mut Gallery| gallery.step(by))
            .tooltip(label)
    };
    let saved = media.clone();
    let top = row! {
        button(icon(MaterialSymbol::CLOSE).extent(Length::px(22.0)).color(Color::WHITE))
            .icon_only()
            .ghost()
            .on_press(|gallery: &mut Gallery| gallery.close())
            .tooltip(tr!("twitter.close"));
        spacer().grow(1.0);
        if count > 1 {
            text(format!("{} / {count}", viewing.index + 1)).label().color(Color::WHITE).tabular();
        }
        button(icon(MaterialSymbol::DOWNLOAD).extent(Length::px(22.0)).color(Color::WHITE))
            .icon_only()
            .ghost()
            .on_press(move |twitter: &mut Twitter| twitter.save_media(saved.clone()))
            .tooltip(tr!("twitter.media.save"));
    }
    .gap(Space::SNUG)
    .align_items(Align::Center)
    .padding(Inset::all(Space::NORMAL))
    .fill_width();
    let middle = row! {
        if count > 1 {
            arrow(MaterialSymbol::CHEVRON_LEFT, -1, tr!("twitter.media.previous"));
        }
        motion::through(viewing.index, container(shown).grow(1.0).fill_height()).grow(1.0);
        if count > 1 {
            arrow(MaterialSymbol::CHEVRON_RIGHT, 1, tr!("twitter.media.next"));
        }
    }
    .gap(Space::NORMAL)
    .align_items(Align::Center)
    .padding(Inset::xy(Space::NORMAL, Space::NONE))
    .grow(1.0)
    .fill_width();
    let alt = media.alt.clone().map(|alt| {
        container(
            text(alt)
                .label()
                .color(Color::WHITE)
                .align(TextAlign::Center)
                .fill_width(),
        )
        .padding(Inset::all(Space::NORMAL))
        .fill_width()
    });
    container(
        column! {
            top;
            middle;
            alt;
        }
        .fill(),
    )
    .background(BACKDROP)
    .on_chord(Key::ArrowLeft, Modifiers::NONE, |gallery: &mut Gallery| {
        gallery.step(-1)
    })
    .on_chord(Key::ArrowRight, Modifiers::NONE, |gallery: &mut Gallery| {
        gallery.step(1)
    })
    .fill()
    .any()
}

pub(crate) fn video_frame(gallery: &Gallery, media: &Media, width: f32, height: f32) -> Element {
    let Some(controller) = gallery.video() else {
        return spacer().any();
    };
    let looping = matches!(media.kind, MediaKind::Gif { .. });
    let paused = gallery.is_paused();
    let mut layers = vec![
        video(controller)
            .fit(ImageFit::Contain)
            .size(Length::px(width), Length::px(height))
            .any(),
    ];
    if gallery.is_opening() {
        layers.push(
            container(spinner())
                .center()
                .size(Length::px(width), Length::px(height))
                .position(0.0, 0.0)
                .any(),
        );
    }
    if !looping {
        let (position, duration) = gallery.position();
        let clock = match duration {
            Some(duration) => format!(
                "{} / {}",
                format_duration(position),
                format_duration(duration)
            ),
            None => format_duration(position),
        };
        layers.push(
            row! {
                button(
                    icon(if paused { MaterialSymbol::PLAY_ARROW } else { MaterialSymbol::PAUSE })
                        .extent(Length::px(20.0))
                        .color(Color::WHITE),
                )
                .icon_only()
                .ghost()
                .small()
                .on_press(|gallery: &mut Gallery| gallery.toggle_pause());
                text(clock).caption().color(Color::WHITE).tabular();
                spacer().grow(1.0);
                button(icon(MaterialSymbol::STOP).extent(Length::px(20.0)).color(Color::WHITE))
                    .icon_only()
                    .ghost()
                    .small()
                    .on_press(|gallery: &mut Gallery| gallery.stop());
            }
            .gap(Space::SNUG)
            .align_items(Align::Center)
            .padding(Inset::xy(Space::SNUG, Space::NONE))
            .background(Color::rgba(0.0, 0.0, 0.0, 0.55))
            .size(Length::px(width), Length::px(CONTROLS))
            .position(0.0, height - CONTROLS)
            .any(),
        );
    }
    container(column_of(layers))
        .background(Color::BLACK)
        .size(Length::px(width), Length::px(height))
        .on_press(|gallery: &mut Gallery| gallery.toggle_pause())
        .any()
}
