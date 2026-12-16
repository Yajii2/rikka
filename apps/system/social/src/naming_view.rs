use rikka_app::prelude::*;
use rikka_widgets::{column, row};

use crate::desk::BODY;
use crate::naming::Naming;
use crate::social::Social;

const WIDTH: f32 = 400.0;

pub(crate) fn view(social: &Social) -> Vec<Element> {
    if !social.naming.is_open() {
        return Vec::new();
    }
    let body = column! {
        text(tr!("social.layouts.title")).title().bold();
        text_field(social.naming.field())
            .placeholder(tr!("social.layouts.placeholder"))
            .autofocus(true)
            .on_change(|naming: &mut Naming| naming.typed())
            .on_submit(Social::name_workspace)
            .fill_width();
        row! {
            spacer().grow(1.0);
            button(text(tr!("social.layouts.cancel")))
                .ghost()
                .on_press(|naming: &mut Naming| naming.close());
            button(text(tr!("social.layouts.save")))
                .primary()
                .enabled(social.naming.is_named())
                .on_press(Social::name_workspace);
        }
        .gap(Space::SNUG)
        .fill_width();
    }
    .gap(Space::NORMAL)
    .width(WIDTH);
    vec![
        scrim().transition(fade()).any(),
        sheet(body)
            .on_dismiss(|naming: &mut Naming| naming.close())
            .centered_on(BODY)
            .build()
            .keyed("social-naming")
            .transition(fade_scale()),
    ]
}
