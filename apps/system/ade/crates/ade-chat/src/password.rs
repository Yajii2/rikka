use crate::chat::Chat;
use crate::mono::{CODE_FONT_SIZE, mono};
use crate::password_form::PasswordForm;
use crate::prelude::*;
use crate::question::{question_chip, revealing};
use rikka_widgets::{column, row};

const RETRY: &str = "chat-password-retry";

pub(crate) fn view<C: Chat>(form: &PasswordForm) -> impl View {
    let ask = form.ask();
    column! {
        row! {
            question_chip(C::password_heading().as_ref());
            spacer().grow(1.0);
        }
        .fill_width();
        container(mono(ask.command().to_owned(), CODE_FONT_SIZE).color(palette().text))
            .background(palette().surface_variant)
            .radius(Corner::Item)
            .padding(Inset::xy(8.0, 6.0))
            .fill_width();
        if let Some(folder) = ask.folder() {
            text(folder.display().to_string()).caption().muted().fill_width();
        }
        if ask.is_retry() {
            motion::unfold(RETRY, text(C::password_retry()).caption().danger());
        }
        text_field(form.value())
            .placeholder(placeholder::<C>(ask.prompt()))
            .control_size(ControlSize::Small)
            .secret(!form.is_shown())
            .trailing(revealing(form.is_shown()).on_press(C::reveal().map(|()| (0,))))
            .autofocus(true)
            .on_change(C::typed())
            .on_submit(C::give())
            .fill_width();
        onwards::<C>(form);
    }
    .gap(Space::NORMAL)
    .fill_width()
}

fn placeholder<C: Chat>(prompt: &str) -> Label {
    match prompt.trim().trim_end_matches(':').trim() {
        "" => C::password_placeholder(),
        prompt => Label::from(prompt.to_owned()),
    }
}

fn onwards<C: Chat>(form: &PasswordForm) -> impl View {
    row! {
        checkbox(form.remembers())
            .label(text(C::password_remember()).caption())
            .control_size(ControlSize::Small)
            .on_toggle(C::remember_password());
        spacer().grow(1.0);
        button(text(C::password_refuse()).caption())
            .ghost()
            .control_size(ControlSize::Small)
            .on_press(C::decline());
        button(text(C::password_run()).caption())
            .control_size(ControlSize::Small)
            .enabled(form.is_filled())
            .on_press(C::give());
    }
    .gap(Space::SNUG)
    .align_items(Align::Center)
    .shrink(0.0)
    .fill_width()
}
