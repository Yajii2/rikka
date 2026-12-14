use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

use rikka::{
    Align, App, ButtonVariant, Color, Context, FileChooser, FileChooserPurpose, Fit, PlaybackState,
    SPACE_NORMAL, SPACE_SNUG, Video, View, WindowBuilder,
};

const BLACK: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};

#[derive(Default)]
struct Playback {
    video: Option<Video>,
    scrub: Option<f64>,
}

type Player = Rc<RefCell<Playback>>;

fn clock(seconds: f64) -> String {
    let whole = seconds as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

fn video_player(view: &mut View, player: &Player) {
    let Some(video) = player.borrow().video.clone() else {
        let chooser = Rc::clone(player);
        view.status_page("movie", "Open a video to play it.", |view| {
            view.button("Open Video…")
                .on_press(move |context| choose(context, &chooser));
        })
        .fill_width()
        .fill_height();
        return;
    };
    view.column(|view| {
        view.video_view(&video)
            .image_fit(Fit::Contain)
            .background(BLACK)
            .fill_width()
            .grow(1.0);
        view.column(|view| {
            let message = video.error_message();
            if !message.is_empty() {
                view.banner(message);
            }
            controls(view, player, &video);
        })
        .gap(SPACE_SNUG)
        .padding(SPACE_NORMAL);
    })
    .fill_width()
    .fill_height();
}

fn controls(view: &mut View, player: &Player, video: &Video) {
    let duration = video.duration();
    let position = player.borrow().scrub.unwrap_or_else(|| video.position());
    let scrubbed = Rc::clone(player);
    let committed = Rc::clone(player);
    let sought = video.clone();
    view.slider(position)
        .range(0.0, duration.max(1.0))
        .enabled(duration > 0.0)
        .on_value(move |_, value| scrubbed.borrow_mut().scrub = Some(value))
        .on_value_commit(move |_, value| {
            committed.borrow_mut().scrub = None;
            sought.seek(value);
        });
    view.row(|view| {
        let (icon, label) = if video.is_playing() {
            ("pause", "Pause")
        } else {
            ("play_arrow", "Play")
        };
        let toggled = video.clone();
        view.icon_button(icon)
            .tooltip(label)
            .enabled(video.state() != PlaybackState::Failed)
            .on_press(move |_| {
                if toggled.is_playing() {
                    toggled.pause();
                } else {
                    toggled.play();
                }
            });
        let stopped = video.clone();
        view.icon_button("stop")
            .tooltip("Stop")
            .on_press(move |_| stopped.stop());
        view.text(format!("{} / {}", clock(position), clock(duration)))
            .text_monospace();
        view.spacer();
        view.icon("volume_up");
        let loudness = video.clone();
        view.slider(video.volume())
            .width(120.0)
            .on_value(move |_, value| loudness.set_volume(value));
        let chooser = Rc::clone(player);
        view.button("Open Video…")
            .button_style(ButtonVariant::Secondary)
            .on_press(move |context| choose(context, &chooser));
    })
    .gap(SPACE_SNUG)
    .align_items(Align::Center);
}

fn choose(context: &mut Context, player: &Player) {
    let chooser = FileChooser::new(FileChooserPurpose::Open, "Open Video")
        .add_filter("Videos")
        .add_filter_mime_type("video/*");
    let player = Rc::clone(player);
    context.choose_files(chooser, move |_, chosen, paths| {
        let (Ok(()), Some(path)) = (chosen, paths.first()) else {
            return;
        };
        if let Some(previous) = &player.borrow().video {
            previous.stop();
        }
        let video = Video::new(path);
        video.play();
        player.replace(Playback {
            video: Some(video),
            scrub: None,
        });
    });
}

fn main() -> ExitCode {
    let player = Player::default();
    let window = WindowBuilder::new(move |view| video_player(view, &player))
        .title("Video Player")
        .size(800.0, 560.0);
    match App::new("org.rikka.examples.video_player")
        .add_window(window)
        .run()
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("video_player: {error}");
            ExitCode::FAILURE
        }
    }
}
