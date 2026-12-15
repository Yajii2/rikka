mod view;

use std::path::PathBuf;
use std::sync::Arc;

use futures_channel::mpsc;
use rikka_app::prelude::*;
use rikka_dialog::{Chooser, ChooserResponse};
use rikka_movie::{Movie, MovieEvent};
use twitter_core::{Media, MediaKind, Tweet};

use crate::app::Twitter;
use crate::pictures;

pub(crate) use view::{lightbox, video_frame};

const LISTENING: &str = "twitter-video-events";
const PREPARING: &str = "twitter-video-download";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Viewing {
    pub(crate) tweet: Arc<Tweet>,
    pub(crate) index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heard {
    Changed,
    Ended,
}

#[derive(State)]
pub(crate) struct Gallery {
    viewing: Tracked<Option<Viewing>>,
    playing: Tracked<Option<String>>,
    preparing: Tracked<Option<String>>,
    paused: Tracked<bool>,
    #[untracked]
    movie: Option<Movie>,
    clock: Revision,
}

impl Gallery {
    pub(crate) fn new() -> Gallery {
        Gallery {
            viewing: Tracked::new(None),
            playing: Tracked::new(None),
            preparing: Tracked::new(None),
            paused: Tracked::new(false),
            movie: None,
            clock: Revision::new(),
        }
    }

    pub(crate) fn viewing(&self) -> Option<&Viewing> {
        self.viewing.as_ref()
    }

    pub(crate) fn is_playing(&self, media: &Media) -> bool {
        self.playing.as_deref() == Some(media.key.as_str())
    }

    pub(crate) fn is_preparing(&self, media: &Media) -> bool {
        self.preparing.as_deref() == Some(media.key.as_str())
    }

    pub(crate) fn is_paused(&self) -> bool {
        *self.paused
    }

    pub(crate) fn video(&self) -> Option<&VideoController> {
        self.movie.as_ref().map(Movie::video)
    }

    pub(crate) fn position(&self) -> (std::time::Duration, Option<std::time::Duration>) {
        self.clock.read();
        self.movie
            .as_ref()
            .map_or((std::time::Duration::ZERO, None), |movie| {
                (movie.position(), movie.duration())
            })
    }

    pub(crate) fn close(&mut self) {
        if self.viewing.is_some() {
            self.viewing.set(None);
        }
    }

    pub(crate) fn step(&mut self, by: isize) {
        let Some(viewing) = self.viewing.as_ref() else {
            return;
        };
        let count = viewing.tweet.media.len() as isize;
        let index = (viewing.index as isize + by).rem_euclid(count.max(1)) as usize;
        let tweet = Arc::clone(&viewing.tweet);
        with_animation(Motion::Standard, || {
            self.viewing.set(Some(Viewing { tweet, index }));
        });
    }

    pub(crate) fn toggle_pause(&mut self) {
        let Some(movie) = &self.movie else {
            return;
        };
        let paused = !*self.paused;
        if paused {
            movie.pause();
        } else {
            movie.play();
        }
        self.paused.set(paused);
    }

    pub(crate) fn stop(&mut self) {
        cancel(PREPARING);
        cancel(LISTENING);
        if let Some(movie) = self.movie.take() {
            movie.pause();
        }
        if self.playing.is_some() {
            self.playing.set(None);
        }
        if self.preparing.is_some() {
            self.preparing.set(None);
        }
        self.paused.set(false);
    }

    fn start(&mut self, media: &Media, path: PathBuf) {
        self.stop();
        let movie = Movie::open(path);
        let looping = matches!(media.kind, MediaKind::Gif { .. });
        movie.set_looping(looping);
        if looping {
            movie.set_volume(0.0);
        }
        let (told, heard) = mpsc::unbounded();
        movie.on_change(move |event| {
            let heard = match event {
                MovieEvent::Changed | MovieEvent::Progressed => Heard::Changed,
                MovieEvent::Ended => Heard::Ended,
            };
            if told.unbounded_send(heard).is_err() {
                tracing::debug!("the gallery stopped listening to its video");
            }
        });
        movie.play();
        self.movie = Some(movie);
        self.playing.set(Some(media.key.clone()));
        stream_keyed(
            LISTENING,
            heard,
            |gallery: &mut Gallery, heard: Heard| match heard {
                Heard::Changed => {
                    let failed = gallery
                        .movie
                        .as_ref()
                        .is_some_and(|movie| movie.picture() == VideoState::Failed);
                    if failed {
                        gallery.stop();
                    } else {
                        gallery.clock.changed();
                    }
                }
                Heard::Ended => gallery.paused.set(true),
            },
        );
    }
}

impl std::fmt::Debug for Gallery {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Gallery")
            .field("viewing", &self.viewing.is_some())
            .field("playing", &*self.playing)
            .finish_non_exhaustive()
    }
}

fn video_cache() -> Option<&'static rikka_net::DiskCache> {
    static CACHE: std::sync::OnceLock<Option<rikka_net::DiskCache>> = std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| pictures::disk_cache_in("videos"))
        .as_ref()
}

impl Twitter {
    pub(crate) fn view_media(&mut self, tweet: Arc<Tweet>, index: usize) {
        self.gallery.stop();
        self.gallery.viewing.set(Some(Viewing { tweet, index }));
    }

    pub(crate) fn play(&mut self, media: Media) {
        if self.gallery.is_playing(&media) {
            self.gallery.toggle_pause();
            return;
        }
        let Some(variant) = media.best_mp4().cloned() else {
            self.show_toast(tr!("twitter.media.unplayable").to_string());
            return;
        };
        let Some(cache) = video_cache() else {
            self.show_toast(tr!("twitter.media.unplayable").to_string());
            return;
        };
        let path = cache.path_for(&variant.url, "mp4");
        self.gallery.stop();
        if path.exists() {
            self.gallery.start(&media, path);
            return;
        }
        self.gallery.preparing.set(Some(media.key.clone()));
        let url = variant.url.clone();
        let target = path.clone();
        spawn_keyed(
            PREPARING,
            async move {
                rikka_net::Client::new()
                    .download(url, &target)
                    .start()
                    .await
                    .map(drop)
            },
            move |twitter: &mut Twitter, fetched: rikka_net::Result<()>| {
                twitter.gallery.preparing.set(None);
                match fetched {
                    Ok(()) => twitter.gallery.start(&media, path.clone()),
                    Err(error) => twitter.show_toast(error.to_string()),
                }
            },
        );
    }

    pub(crate) fn save_media(&mut self, media: Media) {
        let url = media.download_url();
        let extension = match media.kind {
            MediaKind::Photo => url
                .split("format=")
                .nth(1)
                .and_then(|rest| rest.split('&').next())
                .unwrap_or("jpg")
                .to_owned(),
            MediaKind::Video { .. } | MediaKind::Gif { .. } => "mp4".to_owned(),
        };
        let name = format!("{}.{extension}", media.key);
        let parent = window_identifier();
        spawn_blocking(
            move || {
                Chooser::save(tr!("twitter.media.save").to_string())
                    .parent(parent)
                    .current_name(name)
                    .run()
                    .map_err(|error| error.to_string())
            },
            move |twitter: &mut Twitter, chosen: Result<ChooserResponse, String>| match chosen {
                Ok(ChooserResponse::Files(paths)) => {
                    if let Some(path) = paths.into_iter().next() {
                        twitter.download_to(url.clone(), path);
                    }
                }
                Ok(ChooserResponse::Cancelled) => skip_view(),
                Err(message) => twitter.show_toast(message),
            },
        );
    }

    fn download_to(&mut self, url: String, path: PathBuf) {
        spawn(
            async move {
                rikka_net::Client::new()
                    .download(url, &path)
                    .overwrite(rikka_net::Overwrite::Replace)
                    .start()
                    .await
                    .map(drop)
            },
            |twitter: &mut Twitter, saved: rikka_net::Result<()>| match saved {
                Ok(()) => twitter.show_toast(tr!("twitter.toast.saved").to_string()),
                Err(error) => twitter.show_toast(error.to_string()),
            },
        );
    }
}
