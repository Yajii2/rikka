use std::sync::Arc;

use rikka_app::prelude::*;
use rikka_widgets::{column, row};
use twitter_core::{MEDIA_LIMIT, POLL_CHOICE_LIMIT, POLL_CHOICES, ReplyAudience, Tweet};

use crate::app::Twitter;
use crate::composer::{Composer, POLL_LENGTHS};
use crate::desk::BODY;
use crate::posts::{FACE, rich};
use crate::{brand, format, pictures};

const WIDTH: f32 = 600.0;
const PREVIEW: f32 = 120.0;
const EDITOR: std::ops::RangeInclusive<f32> = 96.0..=360.0;
const WARNING_LEFT: usize = 20;
const EXCERPT: usize = 280;

pub(crate) fn view() -> Vec<Element> {
    sheet(component(|twitter: &Twitter| twitter, body))
        .width(WIDTH)
        .centered_on(BODY)
        .keyed("twitter-composer")
        .on_dismiss(Twitter::close_composer)
        .on_chord(Key::Enter, Modifiers::CONTROL, Twitter::send)
        .with_scrim()
}

fn body(twitter: &Twitter) -> Element {
    let composer = twitter.composer();
    let limit = twitter.post_limit();
    let length = composer.length();
    let sending = composer.is_sending();
    let draft = composer.draft_value();
    let ready = draft.is_sendable(limit) && !sending;
    let placeholder = if composer.reply_to().is_some() {
        tr!("twitter.composer.reply-placeholder")
    } else {
        tr!("twitter.composer.placeholder")
    };
    let me = twitter.me().cloned();
    let editor = text_editor(composer.draft())
        .placeholder(placeholder)
        .gutter(false)
        .font_size(20.0)
        .line_height(28.0)
        .fits_text(EDITOR)
        .autofocus(true)
        .on_change(|composer: &mut Composer| composer.typed())
        .fill_width();
    let progress_line = composer.progress().map(|upload| {
        let share = if upload.total == 0 { 0.0 } else { upload.sent as f32 / upload.total as f32 };
        column! {
            text(tr!("twitter.composer.uploading", number = (upload.index + 1) as i64)).caption().muted();
            progress(share).color(brand::accent()).fill_width();
        }
        .gap(Space::HAIR)
        .fill_width()
    });
    column! {
        row! {
            button(icon(MaterialSymbol::CLOSE).extent(Length::px(20.0)))
                .ghost()
                .icon_only()
                .enabled(!sending)
                .on_press(Twitter::close_composer)
                .tooltip(tr!("twitter.close"));
            spacer().grow(1.0);
        }
        .fill_width();
        composer.reply_to().map(replying);
        row! {
            me.as_ref().map(|me| pictures::face(me, FACE));
            column! {
                editor;
                attachments(twitter);
                poll_editor(twitter);
                composer.quote().map(quote_preview);
            }
            .gap(Space::SNUG)
            .grow(1.0);
        }
        .gap(Space::SNUG)
        .align_items(Align::Start)
        .fill_width();
        if composer.reply_to().is_none() {
            audience_picker(composer.audience());
        }
        rule();
        row! {
            button(icon(MaterialSymbol::IMAGE).extent(Length::px(20.0)).color(brand::accent()))
                .ghost()
                .icon_only()
                .enabled(composer.can_attach() && !sending)
                .on_press(Twitter::pick_media)
                .tooltip(tr!("twitter.composer.media"));
            button(icon(MaterialSymbol::BALLOT).extent(Length::px(20.0)).color(brand::accent()))
                .ghost()
                .icon_only()
                .enabled(composer.media().is_empty() && !sending)
                .on_press(Composer::toggle_poll)
                .tooltip(tr!("twitter.composer.poll"));
            spacer().grow(1.0);
            counter(length, limit);
            button(text(if composer.reply_to().is_some() { tr!("twitter.reply") } else { tr!("twitter.post-action") }).label().bold())
                .primary()
                .enabled(ready)
                .loading(sending)
                .on_press(Twitter::send);
        }
        .gap(Space::SNUG)
        .align_items(Align::Center)
        .fill_width();
        collapsible(progress_line).fill_width();
        if let Some(error) = composer.error_message() {
            text(error.to_owned()).caption().danger().fill_width();
        }
    }
    .gap(Space::NORMAL)
    .padding(Inset::all(Space::NORMAL))
    .fill_width()
    .any()
}

fn replying(parent: &Arc<Tweet>) -> Element {
    row! {
        pictures::face(&parent.author, FACE);
        column! {
            row! {
                text(parent.author.name.clone()).label().bold().no_wrap();
                text(format!("@{} · {}", parent.author.handle, format::since(parent.created_at))).label().muted().no_wrap();
            }
            .gap(Space::TIGHT);
            text(format::excerpt(parent.text.text(), EXCERPT)).label();
            row! {
                text(tr!("twitter.post.replying-to")).label().muted();
                text(format!("@{}", parent.author.handle)).label().color(brand::accent());
            }
            .gap(Space::TIGHT);
        }
        .gap(Space::TIGHT)
        .grow(1.0);
    }
    .gap(Space::SNUG)
    .fill_width()
    .any()
}

fn quote_preview(quoted: &Arc<Tweet>) -> Element {
    brand::outlined(
        column! {
            row! {
                pictures::face(&quoted.author, 20.0);
                text(quoted.author.name.clone()).label().bold().no_wrap();
                text(format!("@{}", quoted.author.handle)).label().muted().no_wrap();
            }
            .gap(Space::TIGHT)
            .align_items(Align::Center);
            rich(&quoted.text, 15.0, quoted.id.get());
        }
        .gap(Space::TIGHT)
        .fill_width(),
    )
    .fill_width()
    .any()
}

fn attachments(twitter: &Twitter) -> Option<Element> {
    let composer = twitter.composer();
    let media = composer.media();
    if media.is_empty() {
        return None;
    }
    let tiles = media.iter().enumerate().map(|(index, picked)| {
        let placeholder = |symbol: Option<MaterialSymbol>| {
            container(symbol.map(|symbol| {
                icon(symbol)
                    .extent(Length::px(40.0))
                    .color(palette().text_muted)
            }))
            .center()
            .background(palette().surface_variant)
            .size(Length::px(PREVIEW), Length::px(PREVIEW))
            .any()
        };
        let preview = match picked.video {
            true => placeholder(Some(MaterialSymbol::MOVIE)),
            false => pictures::local(&picked.path).map_or_else(
                || placeholder(None),
                |picture| {
                    picture
                        .image()
                        .fit(ImageFit::Cover)
                        .size(Length::px(PREVIEW), Length::px(PREVIEW))
                        .any()
                },
            ),
        };
        let alt = composer.alt(index).map(|alt| {
            text_field(alt)
                .placeholder(tr!("twitter.composer.alt"))
                .control_size(ControlSize::Small)
                .width(PREVIEW)
        });
        column! {
            column_of([
                container(preview).radius(Corner::Panel).clip_content().any(),
                button(icon(MaterialSymbol::CLOSE).extent(Length::px(16.0)).color(Color::WHITE))
                    .icon_only()
                    .small()
                    .secondary()
                    .on_press(move |composer: &mut Composer| composer.detach(index))
                    .tooltip(tr!("twitter.composer.remove"))
                    .position(PREVIEW - 32.0, 4.0)
                    .any(),
            ]);
            alt;
        }
        .gap(Space::TIGHT)
        .any()
    });
    Some(
        column! {
            row_of(tiles).gap(Space::SNUG).wrap_items();
            text(tr!("twitter.composer.media-count", count = media.len() as i64, limit = MEDIA_LIMIT as i64))
                .caption()
                .muted();
        }
        .gap(Space::TIGHT)
        .fill_width()
        .any(),
    )
}

fn poll_editor(twitter: &Twitter) -> Option<Element> {
    let composer = twitter.composer();
    if !composer.has_poll() {
        return None;
    }
    let choices = composer
        .choices()
        .iter()
        .enumerate()
        .map(|(index, choice)| {
            text_field(choice)
                .placeholder(tr!("twitter.composer.choice", number = (index + 1) as i64))
                .max_len(POLL_CHOICE_LIMIT)
                .fill_width()
                .any()
        });
    let chosen = POLL_LENGTHS
        .iter()
        .position(|minutes| *minutes == composer.poll_minutes())
        .unwrap_or(2);
    Some(
        brand::outlined(
            column! {
                column_of(choices).gap(Space::SNUG).fill_width();
                row! {
                    if composer.choices().len() < *POLL_CHOICES.end() {
                        button(text(tr!("twitter.composer.add-choice")))
                            .ghost()
                            .on_press(Composer::add_choice);
                    }
                    spacer().grow(1.0);
                    text(tr!("twitter.composer.poll-length")).caption().muted();
                    dropdown(chosen)
                        .options(POLL_LENGTHS.iter().map(|minutes| poll_length(*minutes)))
                        .on_select(|composer: &mut Composer, index: usize| {
                            if let Some(minutes) = POLL_LENGTHS.get(index) {
                                composer.set_poll_minutes(*minutes);
                            }
                        })
                        .width(140.0);
                    button(text(tr!("twitter.composer.remove-poll")))
                        .ghost()
                        .on_press(Composer::toggle_poll);
                }
                .gap(Space::SNUG)
                .align_items(Align::Center)
                .fill_width();
            }
            .gap(Space::SNUG)
            .fill_width(),
        )
        .fill_width()
        .any(),
    )
}

fn poll_length(minutes: u32) -> Label {
    match minutes {
        0..=59 => tr!("twitter.composer.minutes", count = i64::from(minutes)),
        60..=1439 => tr!("twitter.composer.hours", count = i64::from(minutes / 60)),
        _ => tr!("twitter.composer.days", count = i64::from(minutes / 1440)),
    }
}

fn audience_picker(audience: ReplyAudience) -> Element {
    let chosen = ReplyAudience::ALL
        .iter()
        .position(|known| *known == audience)
        .unwrap_or(0);
    row! {
        icon(MaterialSymbol::PUBLIC).extent(Length::px(16.0)).color(brand::accent());
        dropdown(chosen)
            .options(ReplyAudience::ALL.iter().map(|audience| audience_label(*audience)))
            .on_select(|composer: &mut Composer, index: usize| {
                if let Some(audience) = ReplyAudience::ALL.get(index) {
                    composer.set_audience(*audience);
                }
            })
            .width(260.0);
    }
    .gap(Space::SNUG)
    .align_items(Align::Center)
    .any()
}

fn audience_label(audience: ReplyAudience) -> Label {
    match audience {
        ReplyAudience::Everyone => tr!("twitter.composer.audience.everyone"),
        ReplyAudience::Following => tr!("twitter.composer.audience.following"),
        ReplyAudience::Verified => tr!("twitter.composer.audience.verified"),
        ReplyAudience::Mentioned => tr!("twitter.composer.audience.mentioned"),
    }
}

fn counter(length: usize, limit: usize) -> Option<Element> {
    if length == 0 {
        return None;
    }
    let share = (length as f32 / limit as f32).min(1.0);
    let left = limit as i64 - length as i64;
    let tint = if left < 0 {
        palette().danger
    } else if left <= WARNING_LEFT as i64 {
        brand::gold()
    } else {
        brand::accent()
    };
    Some(
        row! {
            if left <= WARNING_LEFT as i64 {
                text(left.to_string()).caption().color(tint).tabular();
            }
            gauge(share).color(tint).extent(Length::px(24.0));
        }
        .gap(Space::TIGHT)
        .align_items(Align::Center)
        .any(),
    )
}
