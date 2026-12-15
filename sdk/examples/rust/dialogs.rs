use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use rikka::{
    Align, App, ButtonVariant, Context, SPACE_LOOSE, SPACE_NORMAL, SPACE_ROOMY, TextRole, TextTone,
    View, WindowBuilder,
};

const WEBSITE: &str = "https://github.com/project-rikka/rikka";

fn dialogs(view: &mut View, answer: &Rc<RefCell<String>>) {
    view.column(|view| {
        view.text("Dialogs").text_style(TextRole::Title);
        view.button("Show a Message").on_press(|context| {
            context.alert("Hello", "This message was shown with Context::alert.");
        });
        view.row(|view| {
            let asked = Rc::clone(answer);
            view.button("Delete Everything…")
                .button_style(ButtonVariant::Danger)
                .on_press(move |context| ask_to_delete(context, &asked));
            view.text(answer.borrow().as_str()).tone(TextTone::Muted);
        })
        .gap(SPACE_NORMAL)
        .align_items(Align::Center);
        view.button("Visit the Website")
            .button_style(ButtonVariant::Secondary)
            .on_press(|context| {
                if let Err(error) = rikka::open_url(WEBSITE) {
                    context.alert("Couldn’t Open the Website", error.to_string());
                }
            });
    })
    .gap(SPACE_ROOMY)
    .padding(SPACE_LOOSE);
}

fn ask_to_delete(context: &mut Context, answer: &Rc<RefCell<String>>) {
    let answer = Rc::clone(answer);
    context.confirm(
        "Delete everything?",
        "This cannot be undone.",
        "Delete",
        move |_, confirmed| {
            let outcome = if confirmed {
                "Everything was deleted."
            } else {
                "You kept everything."
            };
            answer.replace(outcome.to_owned());
        },
    );
}

fn main() -> ExitCode {
    let answer = Rc::new(RefCell::new("Nothing was deleted yet.".to_owned()));
    let window = WindowBuilder::new(move |view| dialogs(view, &answer))
        .title("Dialogs")
        .size(480.0, 320.0);
    match App::new("org.rikka.examples.dialogs")
        .add_window(window)
        .run()
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("dialogs: {error}");
            ExitCode::FAILURE
        }
    }
}
