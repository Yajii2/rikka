use std::rc::Rc;

use rikka_app::prelude::*;
use rikka_widgets::{column, row};
use social_kit::ShareTarget;

use crate::desk::BODY;
use crate::sharing::Sharing;
use crate::social::Social;

const WIDTH: f32 = 480.0;
const ROW: f32 = 52.0;
const ROWS: usize = 7;
const FACE: f32 = 32.0;

struct Line {
    target: ShareTarget,
    mark: IconSource,
    accent: Color,
}

pub(crate) fn view(social: &Social) -> Vec<Element> {
    let Some(shared) = social.sharing.shared() else {
        return Vec::new();
    };
    let lines: Rc<Vec<Line>> = Rc::new(
        social
            .share_targets()
            .into_iter()
            .filter_map(|target| {
                let service = social.surface(target.service)?.service();
                Some(Line {
                    target,
                    mark: social_surface::mark(service),
                    accent: social_surface::accent(service),
                })
            })
            .collect(),
    );
    let count = lines.len();
    let shown = Rc::clone(&lines);
    let picked = Rc::clone(&lines);
    let targets: Element = match count {
        0 => text(tr!("social.share.nothing")).caption().muted().any(),
        _ => lazy_column(count, move |slot| line(&shown[slot.index]))
            .uniform(Length::px(ROW))
            .on_select(move |social: &mut Social, index: usize| {
                if let Some(line) = picked.get(index) {
                    social.share_with(&line.target);
                }
            })
            .height(ROW * ROWS.min(count) as f32)
            .fill_width()
            .any(),
    };
    let body = column! {
        text(tr!("social.share.title")).title().bold();
        text(shared.title.clone()).label().muted().no_wrap().fill_width();
        button(
            row! {
                icon(MaterialSymbol::CONTENT_COPY).extent(Length::px(18.0));
                text(tr!("social.share.copy")).label().medium();
            }
            .gap(Space::SNUG)
            .align_items(Align::Center),
        )
        .secondary()
        .on_press(Social::copy_shared)
        .fill_width();
        text_field(social.sharing.field())
            .placeholder(tr!("social.share.search"))
            .autofocus(true)
            .on_change(|sharing: &mut Sharing| sharing.typed())
            .fill_width();
        targets;
    }
    .gap(Space::SNUG)
    .width(WIDTH);
    vec![
        scrim().transition(fade()).any(),
        sheet(body)
            .on_dismiss(|sharing: &mut Sharing| sharing.close())
            .centered_on(BODY)
            .build()
            .keyed("social-share")
            .transition(fade_scale()),
    ]
}

fn line(line: &Line) -> Element {
    let target = &line.target;
    let face: Element = match target.picture.as_deref() {
        Some(picture) => social_surface::pictures::face(Some(picture), &target.title, FACE).any(),
        None => container(
            icon(line.mark.clone())
                .extent(Length::px(18.0))
                .color(line.accent),
        )
        .center()
        .size(Length::px(FACE), Length::px(FACE))
        .any(),
    };
    row! {
        face;
        column! {
            text(target.title.clone()).label().medium().no_wrap().fill_width();
            row! {
                icon(line.mark.clone()).extent(Length::px(12.0)).color(line.accent);
                text(target.detail.clone()).caption().muted().no_wrap().grow(1.0).min_width(0.0);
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
    .padding(Inset::xy(Space::SNUG, Space::NONE))
    .height(ROW)
    .fill_width()
    .any()
}
