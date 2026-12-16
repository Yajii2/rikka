use std::rc::Rc;

use rikka_app::prelude::*;
use rikka_widgets::{column, row};
use social_kit::Found;

use crate::finder::Finder;
use crate::social::Social;

const WIDTH: f32 = 600.0;
const ROW: f32 = 52.0;
const ROWS: usize = 8;
const FACE: f32 = 32.0;

struct Line {
    found: Found,
    mark: IconSource,
    accent: Color,
}

pub(crate) fn view(social: &Social) -> Option<Element> {
    if !social.finder.is_open() {
        return None;
    }
    let lines: Rc<Vec<Line>> = Rc::new(
        social
            .found()
            .into_iter()
            .filter_map(|found| {
                let service = social.surface(found.service)?.service();
                Some(Line {
                    found,
                    mark: social_surface::mark(service),
                    accent: social_surface::accent(service),
                })
            })
            .collect(),
    );
    let count = lines.len();
    let chosen = social.finder.chosen().min(count.saturating_sub(1));
    let typed = !social.finder.query().is_empty();
    let entered = Rc::clone(&lines);
    let field = text_field(social.finder.field())
        .placeholder(tr!("social.finder.placeholder"))
        .autofocus(true)
        .claims_focus(true)
        .on_change(Social::finder_typed)
        .on_key(
            move |social: &mut Social, key: Key, modifiers: Modifiers| match key {
                Key::ArrowDown => {
                    social.finder.step(1, count);
                    true
                }
                Key::ArrowUp => {
                    social.finder.step(-1, count);
                    true
                }
                Key::Enter => {
                    if let Some(line) = entered.get(chosen) {
                        social.choose_found(&line.found, modifiers.control);
                    }
                    true
                }
                _ => false,
            },
        )
        .fill_width();
    let shown = Rc::clone(&lines);
    let picked = Rc::clone(&lines);
    let named = Rc::clone(&lines);
    let results: Element = match (typed, count) {
        (false, _) => Element::empty(),
        (true, 0) => text(tr!("social.finder.nothing")).caption().muted().any(),
        (true, _) => lazy_column(count, move |slot| {
            line(&shown[slot.index], slot.index == chosen)
        })
        .uniform(Length::px(ROW))
        .named(move |index| {
            named
                .get(index)
                .map_or(0, |line| rikka_ui::hash_of(&line.found.address.url))
        })
        .reveals(chosen)
        .on_select(move |social: &mut Social, index: usize| {
            if let Some(line) = picked.get(index) {
                social.choose_found(&line.found, false);
            }
        })
        .height(ROW * ROWS.min(count) as f32)
        .fill_width()
        .any(),
    };
    Some(
        container(
            popover(
                column! {
                    field;
                    results;
                }
                .gap(Space::SNUG)
                .width(WIDTH),
            )
            .on_dismiss(|finder: &mut Finder| finder.close()),
        )
        .align_x(Align::Center)
        .padding(Inset::edges(
            Space::WIDE,
            Space::NONE,
            Space::NONE,
            Space::NONE,
        ))
        .position(0.0, 0.0)
        .fill_width()
        .build()
        .keyed("social-finder")
        .transition(fade_scale()),
    )
}

fn line(line: &Line, chosen: bool) -> Element {
    let found = &line.found;
    let face: Element = match found.picture.as_deref() {
        Some(picture) => social_surface::pictures::face(Some(picture), &found.title, FACE).any(),
        None => container(
            icon(line.mark.clone())
                .extent(Length::px(18.0))
                .color(line.accent),
        )
        .center()
        .size(Length::px(FACE), Length::px(FACE))
        .any(),
    };
    container(
        row! {
            face;
            column! {
                text(found.title.clone()).label().medium().no_wrap().fill_width();
                row! {
                    icon(line.mark.clone()).extent(Length::px(12.0)).color(line.accent);
                    text(found.detail.clone()).caption().muted().no_wrap().grow(1.0).min_width(0.0);
                }
                .gap(Space::TIGHT)
                .align_items(Align::Center)
                .fill_width();
            }
            .gap(Space::HAIR)
            .grow(1.0)
            .min_width(0.0);
        }
        .gap(Space::SNUG)
        .align_items(Align::Center)
        .fill(),
    )
    .padding(Inset::xy(Space::SNUG, Space::NONE))
    .background(match chosen {
        true => palette().selection,
        false => Color::TRANSPARENT,
    })
    .radius(Corner::Item)
    .height(ROW)
    .fill_width()
    .any()
}
