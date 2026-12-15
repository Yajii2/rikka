use std::cell::Cell;
use std::process::ExitCode;
use std::rc::Rc;

use rikka::{
    App, ButtonVariant, SPACE_LOOSE, SPACE_ROOMY, SPACE_SNUG, TextRole, View, WindowBuilder,
};

fn counter(view: &mut View, count: &Rc<Cell<i64>>) {
    view.column(|view| {
        view.text(count.get().to_string())
            .text_style(TextRole::Display);
        view.row(|view| {
            let add = Rc::clone(count);
            view.button("Add").on_press(move |_| add.set(add.get() + 1));
            let remove = Rc::clone(count);
            view.button("Remove")
                .button_style(ButtonVariant::Secondary)
                .enabled(count.get() > 0)
                .on_press(move |_| remove.set(remove.get() - 1));
        })
        .gap(SPACE_SNUG);
    })
    .gap(SPACE_ROOMY)
    .padding(SPACE_LOOSE);
}

fn main() -> ExitCode {
    let count = Rc::new(Cell::new(0));
    let window = WindowBuilder::new(move |view| counter(view, &count))
        .title("Counter")
        .size(360.0, 240.0);
    match App::new("org.rikka.examples.counter")
        .add_window(window)
        .run()
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("counter: {error}");
            ExitCode::FAILURE
        }
    }
}
