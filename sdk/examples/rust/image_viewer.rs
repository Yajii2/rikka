use std::cell::RefCell;
use std::path::Path;
use std::process::ExitCode;
use std::rc::Rc;

use rikka::{
    Align, App, Context, FileChooser, FileChooserPurpose, Fit, Image, SPACE_NORMAL, SPACE_SNUG,
    View, WindowBuilder,
};

#[derive(Default)]
struct Picture {
    path: String,
    image: Option<Image>,
}

type Viewer = Rc<RefCell<Picture>>;

fn image_viewer(view: &mut View, viewer: &Viewer) {
    let picture = viewer.borrow();
    let dropped = Rc::clone(viewer);
    view.column(|view| {
        view.row(|view| {
            let chooser = Rc::clone(viewer);
            view.button("Open Picture…")
                .on_press(move |context| choose(context, &chooser));
            let opener = Rc::clone(viewer);
            view.icon_button("open_in_new")
                .tooltip("Open in Default App")
                .enabled(!picture.path.is_empty())
                .on_press(move |context| open_elsewhere(context, &opener));
            let name = Path::new(&picture.path)
                .file_name()
                .map(|name| name.to_string_lossy())
                .unwrap_or_default();
            view.text(name).text_no_wrap().grow(1.0);
        })
        .gap(SPACE_SNUG)
        .padding(SPACE_NORMAL)
        .align_items(Align::Center);
        view.divider();
        match &picture.image {
            Some(image) => {
                view.image_view(image)
                    .image_fit(Fit::Contain)
                    .fill_width()
                    .grow(1.0);
            }
            None => {
                view.status_page("image", "Drop a picture here, or open one.", |_| {})
                    .grow(1.0);
            }
        }
    })
    .fill_width()
    .fill_height()
    .on_drop_files(move |_, paths| {
        if let Some(path) = paths.first() {
            show(&dropped, path);
        }
    });
}

fn show(viewer: &Viewer, path: &str) {
    viewer.replace(Picture {
        path: path.to_owned(),
        image: Some(Image::from_file(path)),
    });
}

fn choose(context: &mut Context, viewer: &Viewer) {
    let chooser = FileChooser::new(FileChooserPurpose::Open, "Open Picture")
        .add_filter("Pictures")
        .add_filter_mime_type("image/*");
    let viewer = Rc::clone(viewer);
    context.choose_files(chooser, move |_, chosen, paths| {
        if let (Ok(()), Some(path)) = (chosen, paths.first()) {
            show(&viewer, path);
        }
    });
}

fn open_elsewhere(context: &mut Context, viewer: &Viewer) {
    let path = viewer.borrow().path.clone();
    if let Err(error) = rikka::open_file(&path) {
        context.alert("Couldn’t Open the Picture", error.to_string());
    }
}

fn main() -> ExitCode {
    let viewer = Viewer::default();
    let window = WindowBuilder::new(move |view| image_viewer(view, &viewer))
        .title("Image Viewer")
        .size(720.0, 540.0);
    match App::new("org.rikka.examples.image_viewer")
        .add_window(window)
        .run()
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("image_viewer: {error}");
            ExitCode::FAILURE
        }
    }
}
