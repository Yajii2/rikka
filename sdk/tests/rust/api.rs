use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rikka::{
    App, ButtonVariant, ByteUnits, CheckState, ColorRole, Credentials, DurationStyle, Element,
    FileChooser, FileChooserPurpose, Fit, Gradient, Image, KeyCode, ListStyle, MessageArgs,
    Modifiers, PlaybackState, SPACE_LOOSE, SPACE_SNUG, Settings, Sound, Status, TextDocument,
    TextList, TextRole, UnsavedAnswer, Video, View, WakeLock, Window, WindowBuilder, WindowRequest,
};

const SETTINGS_MANIFEST: &str = r#"
id = "org.rikka.sdk.Settings"
name = "Settings test"

[[settings]]
key = "font_size"
default = 14
minimum = 8
maximum = 72
"#;

const ENGLISH: &str = r#"
greeting = "Hello, {name}"
files = "{count, plural, one {# file} other {# files}}"
"#;

const JAPANESE: &str = r#"
greeting = "こんにちは、{name}"
files = "{count, plural, other {# 件}}"
"#;

struct Notes {
    document: TextDocument,
    picture: RefCell<Image>,
    clip: Video,
    items: Vec<String>,
    page: Cell<usize>,
    dark: Cell<bool>,
}

impl Notes {
    fn new() -> Rc<Self> {
        Rc::new(Self {
            document: TextDocument::new("draft"),
            picture: RefCell::new(Image::from_file("/nonexistent.png")),
            clip: Video::new("/nonexistent.webm"),
            items: vec!["one".to_owned(), "two".to_owned()],
            page: Cell::new(0),
            dark: Cell::new(false),
        })
    }
}

struct Tracker(Rc<Cell<usize>>);

impl Drop for Tracker {
    fn drop(&mut self) {
        self.0.set(self.0.get() + 1);
    }
}

fn declare(view: &mut View, notes: &Rc<Notes>) {
    notes.dark.set(view.is_dark());
    let accent = view.palette_color(ColorRole::Accent);
    view.column(|view| {
        view.text("Notes").text_style(TextRole::Title).tint(accent);
        view.row(|view| {
            let saved = Rc::clone(notes);
            view.button("Save")
                .button_style(ButtonVariant::Primary)
                .on_press(move |context| {
                    context.set_clipboard_text(saved.document.text());
                    context.after("autosave", 500, |later| later.skip_view());
                });
            let toggled = Rc::clone(notes);
            view.toggle(notes.dark.get())
                .on_toggle(move |_, on| toggled.dark.set(on));
            view.slider(0.5).range(0.0, 2.0).on_value(|_, _| {});
        })
        .gap(SPACE_SNUG);
        let paged = Rc::clone(notes);
        view.segmented(notes.page.get(), |view| {
            view.segment("Edit");
            view.icon_segment("visibility", "Preview");
        })
        .on_select(move |_, page| paged.page.set(page));
        view.text_editor(&notes.document)
            .code(true)
            .syntax("rust")
            .on_change(|_| {});
        let dropped = Rc::clone(notes);
        let typed = Rc::clone(notes);
        view.image_view(&notes.picture.borrow())
            .image_fit(Fit::Contain)
            .on_drop_files(move |_, paths| {
                if let Some(path) = paths.first() {
                    dropped.picture.replace(Image::from_file(path));
                }
            })
            .on_drop_text(move |_, text| typed.document.insert(text));
        view.video_view(&notes.clip)
            .image_fit(Fit::Cover)
            .height(120.0);
        let clip = notes.clip.clone();
        view.icon_button("play_arrow")
            .tooltip("Play")
            .on_press(move |context| {
                clip.on_end(&context.window(), |ended| {
                    ended.confirm("Again?", "The clip ended.", "Replay", |_, _| {});
                });
                clip.play();
            });
        let listed = Rc::clone(notes);
        view.lazy_list(notes.items.len(), move |item, index, selected| {
            item.list_item(&listed.items[index]).checked(selected);
        })
        .item_extent(32.0)
        .on_activate(|context, _| context.read_clipboard_text(|_, _, _| {}));
        view.memo(notes.document.revision(), |content| {
            content.spinner();
        });
        view.unsaved_prompt("draft", false, |context, answer| {
            if answer == UnsavedAnswer::Discard {
                context.request(WindowRequest::Close);
            }
        });
    })
    .padding(SPACE_LOOSE)
    .on_shortcut(KeyCode('s' as u32), Modifiers::CONTROL, |context| {
        let chooser = FileChooser::new(FileChooserPurpose::Save, "Save").name("notes.txt");
        context.choose_files(chooser, |done, chosen, paths| {
            if let (Ok(()), Some(path)) = (chosen, paths.first()) {
                done.window().set_title(path);
            }
        });
        context.run_in_background(|| {}, |done| done.window().invalidate());
    });
}

fn decorate<'a>(element: Element<'a>, gradient: &Gradient) -> Element<'a> {
    element
        .background_gradient(gradient)
        .check(CheckState::Indeterminate)
}

fn assert_thread_safe<T: Send + Sync>() {}

#[test]
fn text_round_trips_utf8() {
    let document = TextDocument::new("日本語 text");
    assert_eq!(document.text(), "日本語 text");
    assert_eq!(document.length(), "日本語 text".len());

    document.set_text("terminated ✓\0inside");
    assert_eq!(document.text(), "terminated ✓\0inside");

    document.set_text("");
    assert_eq!(document.length(), 0);
    assert!(document.text().is_empty());
}

#[test]
fn document_clones_share_edits_and_undo() {
    let document = TextDocument::new("first");
    assert!(!document.is_modified());
    assert!(!document.can_undo());

    let before = document.revision();
    let kept = document.clone();
    kept.set_text("second");
    assert_ne!(document.revision(), before);
    assert!(document.is_modified());
    assert_eq!(document.text(), "second");

    assert!(document.undo());
    assert_eq!(kept.text(), "first");
    assert!(document.redo());
    document.mark_saved();
    assert!(!kept.is_modified());

    document.select_all();
    document.insert("new");
    assert_eq!(kept.text(), "new");
    assert!(kept.selected_text().is_empty());

    document.reset("fresh");
    assert!(!document.can_undo());
    assert!(!document.undo());
}

#[test]
fn builders_release_their_closures() {
    let dropped = Rc::new(Cell::new(0));
    {
        let tracker = Tracker(Rc::clone(&dropped));
        let started = Tracker(Rc::clone(&dropped));
        let saved = Tracker(Rc::clone(&dropped));
        let _alone = WindowBuilder::new(move |_| {
            let _ = &tracker;
        })
        .title("Alone")
        .on_start(move |_| {
            let _ = &started;
        })
        .add_shortcut(KeyCode('s' as u32), Modifiers::CONTROL, move |_| {
            let _ = &saved;
        });
        assert_eq!(dropped.get(), 0);
    }
    assert_eq!(dropped.get(), 3);

    {
        let first = Tracker(Rc::clone(&dropped));
        let second = Tracker(Rc::clone(&dropped));
        let _app = App::new("org.rikka.sdk.test")
            .add_window(
                WindowBuilder::new(move |_| {
                    let _ = &first;
                })
                .size(320.0, 200.0),
            )
            .add_window(WindowBuilder::new(move |_| {
                let _ = &second;
            }));
        assert_eq!(dropped.get(), 3);
    }
    assert_eq!(dropped.get(), 5);
}

#[test]
fn images_share_one_reference() {
    let pixels = [0x7f_u8; 2 * 3 * 4];
    let rgba = Image::from_rgba(2, 3, &pixels);
    let kept = rgba.clone();
    assert_eq!(kept.as_raw(), rgba.as_raw());

    let raw = rgba.into_raw();
    let adopted = unsafe { Image::from_raw(raw) };
    assert_eq!(adopted.as_raw(), kept.as_raw());

    let png = Image::from_encoded(&[0x89, b'P', b'N', b'G']);
    assert_ne!(png.as_raw(), kept.as_raw());
}

#[test]
fn missing_sounds_fail_and_keep_settings() {
    let sound = Sound::new("/nonexistent.ogg");
    assert_eq!(sound.state(), PlaybackState::Failed);
    assert!(sound.error_message().contains("/nonexistent.ogg"));
    sound.set_volume(0.5);
    sound.set_looping(true);
    assert_eq!(sound.volume(), 0.5);
    assert!(sound.looping());

    let elsewhere = std::thread::spawn(move || sound.state());
    assert_eq!(elsewhere.join().unwrap(), PlaybackState::Failed);
}

#[test]
fn opening_a_relative_url_fails() {
    let error = rikka::open_url("example.org").unwrap_err();
    assert_eq!(error.status(), Status::Failed);
    assert!(error.message().contains("example.org"));
    assert_eq!(error.to_string(), error.message());
}

#[test]
fn running_without_a_display_fails() {
    let dropped = Rc::new(Cell::new(0));
    let tracker = Tracker(Rc::clone(&dropped));
    let notes = Notes::new();
    let gradient = Gradient::from_linear(90.0, view_color(0.0), view_color(1.0))
        .with_stop(0.5, view_color(0.5));
    let window = WindowBuilder::new(move |view| {
        let _ = &tracker;
        declare(view, &notes);
        decorate(view.spacer(), &gradient);
    })
    .title("Never shown");

    let error = App::new("org.rikka.sdk.test")
        .add_window(window)
        .run()
        .unwrap_err();
    assert_eq!(error.status(), Status::NoDisplay);
    assert!(!error.message().is_empty());
    assert_eq!(dropped.get(), 1);
}

#[test]
fn settings_keep_values_within_their_range() {
    let app = App::from_manifest(SETTINGS_MANIFEST);
    let settings = app.settings();
    assert_eq!(settings.get_int("font_size"), 14);
    settings.set_int("font_size", 20).unwrap();
    assert_eq!(settings.get_int("font_size"), 20);
    let refused = settings.set_int("font_size", 200).unwrap_err();
    assert_eq!(refused.status(), Status::Invalid);
    assert_eq!(settings.get_int("font_size"), 20);
    settings.reset("font_size").unwrap();
    assert_eq!(settings.get_int("font_size"), 14);
    assert!(!settings.is_locked("font_size"));
}

#[test]
fn messages_and_numbers_follow_the_chosen_language() {
    let _app = App::new("org.rikka.sdk.test")
        .add_catalog("en.toml", ENGLISH)
        .add_catalog("ja.toml", JAPANESE);
    rikka::set_language("en");
    assert_eq!(rikka::language(), "en");
    let args = MessageArgs::new().text("name", "Rikka").int("count", 1200);
    assert_eq!(rikka::tr_with("greeting", &args), "Hello, Rikka");
    assert_eq!(rikka::tr_with("files", &args), "1,200 files");
    assert_eq!(rikka::tr("missing.key"), "missing.key");
    assert_eq!(rikka::format_number(1234.5, 0, 2), "1,234.5");
    assert_eq!(rikka::format_percent(0.25, 0), "25%");
    assert_eq!(rikka::format_currency(9.5, "USD"), "$9.50");
    assert_eq!(rikka::format_bytes(1536, ByteUnits::Binary), "1.5\u{a0}KiB");
    assert_eq!(
        rikka::format_duration(3_723_000, DurationStyle::Digital),
        "1:02:03"
    );
    let mut fruit = TextList::new()
        .append("apples")
        .append("pears")
        .append("plums");
    assert_eq!(
        fruit.format(ListStyle::Conjunction),
        "apples, pears, and plums"
    );

    rikka::set_language("ja-JP");
    assert_eq!(rikka::language(), "ja");
    assert_eq!(rikka::tr_with("files", &args), "1,200 件");
    rikka::set_language("en");
}

#[test]
fn credentials_without_a_keyring_say_why() {
    let credentials = App::new("org.rikka.sdk.test").credentials();
    let credential = credentials.lookup("account");
    assert!(!credential.found());
    assert!(!credential.error_message().is_empty());
    assert_eq!(
        credentials.store("account", "secret").unwrap_err().status(),
        Status::Failed
    );
}

#[test]
fn flags_combine_and_open_enums_hold_any_value() {
    let chord = Modifiers::CONTROL | Modifiers::SHIFT;
    assert!(chord.contains(Modifiers::SHIFT));
    assert!(!chord.contains(Modifiers::ALT));
    assert_ne!(KeyCode('a' as u32), KeyCode::ENTER);
}

#[test]
fn the_library_matches_the_bindings() {
    assert_eq!(rikka::version() >> 22, rikka::BINDINGS_VERSION >> 22);
    assert!(rikka::version() >= rikka::BINDINGS_VERSION);
    assert_thread_safe::<Window>();
    assert_thread_safe::<Image>();
    assert_thread_safe::<Sound>();
    assert_thread_safe::<Settings>();
    assert_thread_safe::<Credentials>();
    assert_thread_safe::<WakeLock>();
    assert_thread_safe::<rikka::Error>();
}

fn view_color(level: f32) -> rikka::Color {
    rikka::Color {
        r: level,
        g: level,
        b: level,
        a: 1.0,
    }
}
