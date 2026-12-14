use crate::chat::Chat;
use crate::mono::{CODE_FONT_SIZE, mono};
use crate::prelude::*;
use crate::question::{question_chip, revealing};
use crate::secret_form::{SecretField, SecretForm};
use rikka_widgets::{column, row};

const TALLEST: f32 = 320.0;

pub(crate) fn view<C: Chat>(form: &SecretForm) -> impl View {
    column! {
        row! {
            question_chip(C::secret_heading().as_ref());
            spacer().grow(1.0);
        }
        .fill_width();
        scrollable(fields::<C>(form.fields()))
            .max_height(TALLEST)
            .fill_width();
        text(C::secret_about()).caption().muted().fill_width();
        onwards::<C>(form);
    }
    .gap(Space::NORMAL)
    .fill_width()
}

fn fields<C: Chat>(fields: &[SecretField]) -> impl View {
    column_of(
        fields
            .iter()
            .enumerate()
            .map(|(at, field)| entry::<C>(at, field, at == 0)),
    )
    .gap(Space::NORMAL)
    .fill_width()
}

fn entry<C: Chat>(at: usize, field: &SecretField, first: bool) -> impl View {
    let ask = field.ask();
    column! {
        mono(ask.name().to_string(), CODE_FONT_SIZE).color(palette().text);
        text(ask.description().to_owned()).caption().muted().fill_width();
        text_field(field.value())
            .placeholder(C::secret_placeholder())
            .control_size(ControlSize::Small)
            .secret(!field.is_shown())
            .trailing(revealing(field.is_shown()).on_press(C::reveal().map(move |()| (at,))))
            .autofocus(first)
            .on_change(C::typed())
            .on_submit(C::give())
            .fill_width();
    }
    .gap(Space::TIGHT)
    .fill_width()
}

fn onwards<C: Chat>(form: &SecretForm) -> impl View {
    row! {
        button(text(C::secret_decline()).caption())
            .ghost()
            .control_size(ControlSize::Small)
            .on_press(C::decline());
        spacer().grow(1.0);
        button(text(C::secret_give()).caption())
            .control_size(ControlSize::Small)
            .enabled(form.is_filled())
            .on_press(C::give());
    }
    .gap(Space::SNUG)
    .align_items(Align::Center)
    .shrink(0.0)
    .fill_width()
}
