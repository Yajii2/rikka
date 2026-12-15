use std::path::Path;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use rikka::{
    Align, App, CheckState, Context, FileChooser, FileChooserPurpose, PlaybackState, SPACE_LOOSE,
    SPACE_ROOMY, SPACE_SNUG, Sound, TextRole, TextTone, View, WindowBuilder,
};

#[derive(Default)]
struct Playlist {
    tracks: Vec<String>,
    current: usize,
    sound: Option<Sound>,
    scrub: Option<f64>,
}

#[derive(Clone, Default)]
struct Player(Arc<Mutex<Playlist>>);

impl Player {
    fn lock(&self) -> MutexGuard<'_, Playlist> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn start(&self, context: &mut Context, playlist: &mut Playlist, index: usize) {
        if let Some(previous) = &playlist.sound {
            previous.stop();
        }
        let sound = Sound::new(&playlist.tracks[index]);
        let ended = self.clone();
        sound.on_end(&context.window(), move |context| ended.next(context));
        sound.play();
        playlist.current = index;
        playlist.scrub = None;
        playlist.sound = Some(sound);
    }

    fn play(&self, context: &mut Context, index: usize) {
        let mut playlist = self.lock();
        if index < playlist.tracks.len() {
            self.start(context, &mut playlist, index);
        }
    }

    fn next(&self, context: &mut Context) {
        let following = self.lock().current + 1;
        self.play(context, following);
    }

    fn previous(&self, context: &mut Context) {
        let current = self.lock().current;
        if let Some(index) = current.checked_sub(1) {
            self.play(context, index);
        }
    }

    fn choose(&self, context: &mut Context) {
        let chooser = FileChooser::new(FileChooserPurpose::Open, "Choose Music")
            .multiple(true)
            .add_filter("Music")
            .add_filter_mime_type("audio/*");
        let player = self.clone();
        context.choose_files(chooser, move |context, chosen, paths| {
            if chosen.is_err() || paths.is_empty() {
                return;
            }
            let mut playlist = player.lock();
            playlist.tracks = paths.iter().map(|path| (*path).to_owned()).collect();
            player.start(context, &mut playlist, 0);
        });
    }
}

fn clock(seconds: f64) -> String {
    let whole = seconds as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

fn music_player(view: &mut View, player: &Player) {
    let playlist = player.lock();
    view.column(|view| {
        view.row(|view| {
            view.text("Music").text_style(TextRole::Title).grow(1.0);
            let chooser = player.clone();
            view.button("Choose Music…")
                .on_press(move |context| chooser.choose(context));
        })
        .gap(SPACE_SNUG)
        .align_items(Align::Center);
        if playlist.tracks.is_empty() {
            view.text("Choose one or more music files to play them in order.")
                .tone(TextTone::Muted);
            return;
        }
        let selected = player.clone();
        view.list(|view| {
            for track in &playlist.tracks {
                let name = Path::new(track)
                    .file_stem()
                    .map(|name| name.to_string_lossy())
                    .unwrap_or_default();
                view.list_item(name).leading_icon("music_note");
            }
        })
        .selection(playlist.current)
        .on_select(move |context, index| selected.play(context, index))
        .grow(1.0);
        if let Some(sound) = &playlist.sound {
            controls(view, player, &playlist, sound);
        }
    })
    .gap(SPACE_ROOMY)
    .padding(SPACE_LOOSE)
    .fill_width()
    .fill_height();
}

fn controls(view: &mut View, player: &Player, playlist: &Playlist, sound: &Sound) {
    if sound.state() == PlaybackState::Failed {
        view.banner(sound.error_message());
        return;
    }
    let duration = sound.duration();
    let position = playlist.scrub.unwrap_or_else(|| sound.position());
    let scrubbed = player.clone();
    let committed = player.clone();
    let sought = sound.clone();
    view.slider(position)
        .range(0.0, duration.max(1.0))
        .enabled(duration > 0.0)
        .on_value(move |_, value| scrubbed.lock().scrub = Some(value))
        .on_value_commit(move |_, value| {
            committed.lock().scrub = None;
            sought.seek(value);
        });
    view.row(|view| {
        let back = player.clone();
        view.icon_button("skip_previous")
            .tooltip("Previous")
            .enabled(playlist.current > 0)
            .on_press(move |context| back.previous(context));
        let (icon, label) = if sound.is_playing() {
            ("pause", "Pause")
        } else {
            ("play_arrow", "Play")
        };
        let toggled = sound.clone();
        view.icon_button(icon).tooltip(label).on_press(move |_| {
            if toggled.is_playing() {
                toggled.pause();
            } else {
                toggled.play();
            }
        });
        let forward = player.clone();
        view.icon_button("skip_next")
            .tooltip("Next")
            .enabled(playlist.current + 1 < playlist.tracks.len())
            .on_press(move |context| forward.next(context));
        view.text(format!("{} / {}", clock(position), clock(duration)))
            .text_monospace();
        view.spacer();
        let repeat = if sound.looping() {
            CheckState::Checked
        } else {
            CheckState::Unchecked
        };
        let looped = sound.clone();
        view.checkbox(repeat, "Repeat")
            .on_toggle(move |_, on| looped.set_looping(on));
        view.icon("volume_up");
        let loudness = sound.clone();
        view.slider(sound.volume())
            .width(120.0)
            .on_value(move |_, value| loudness.set_volume(value));
    })
    .gap(SPACE_SNUG)
    .align_items(Align::Center);
}

fn main() -> ExitCode {
    let player = Player::default();
    let window = WindowBuilder::new(move |view| music_player(view, &player))
        .title("Music Player")
        .size(560.0, 520.0);
    match App::new("org.rikka.examples.music_player")
        .add_window(window)
        .run()
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("music_player: {error}");
            ExitCode::FAILURE
        }
    }
}
