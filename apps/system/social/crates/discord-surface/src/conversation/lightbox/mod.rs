use std::sync::Arc;

use discord_core::Picture;
use rikka_app::prelude::*;
use rikka_ui::{Action, Element, Handler};
use social_lightbox::{PictureActions, copy_picture, lightbox};

use crate::chat::Chat;
use crate::conversation::media::notice_bar;
use crate::conversation::widgets::context_row;
use crate::conversation::{Media, Overlay, time};
use crate::pictures;

const LOADED_AT: f32 = 2048.0;
const PREVIEW_AT: f32 = 400.0;
const THUMB_AT: f32 = 52.0;
const FACE: f32 = 36.0;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shot {
    pub(crate) url: String,
    pub(crate) name: String,
    pub(crate) full: Picture,
    pub(crate) preview: Option<Picture>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) animated: bool,
    pub(crate) description: Option<String>,
}

impl Shot {
    pub(crate) fn actions(&self) -> PictureActions {
        let copied = self.full.clone();
        PictureActions {
            copy: Some(Handler::new(move || {
                let picture = copied.clone();
                copy_picture(
                    move || pictures::load(&picture, LOADED_AT).map_err(|error| error.to_string()),
                    Action::new(Media::show_notice),
                );
                skip_view();
            })),
            save: Some(self.saving()),
            link: Some(self.url.clone()),
        }
    }

    fn saving(&self) -> Handler<()> {
        let (url, name) = (self.url.clone(), self.name.clone());
        Handler::new(move |chat: &mut Chat| chat.save_as(&url, &name))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sender {
    pub(crate) name: String,
    pub(crate) avatar: Option<Picture>,
    pub(crate) at: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Album {
    sender: Arc<Sender>,
    shots: Arc<[Shot]>,
}

impl Album {
    pub(crate) fn new(sender: Sender, shots: Vec<Shot>) -> Album {
        Album {
            sender: Arc::new(sender),
            shots: shots.into(),
        }
    }

    fn opened_at(&self, url: &str) -> Gallery {
        Gallery {
            album: self.clone(),
            at: self
                .shots
                .iter()
                .position(|shot| shot.url == url)
                .unwrap_or_default(),
        }
    }

    pub(crate) fn framed(&self, url: &str, face: Container) -> Element {
        let gallery = self.opened_at(url);
        let pressable = face
            .focusless()
            .on_press(move |overlay: &mut Overlay| overlay.open_gallery(gallery.clone()));
        let Some(shot) = self.shots.iter().find(|shot| shot.url == url).cloned() else {
            return pressable.any();
        };
        context_row(
            Handler::new(move |overlay: &mut Overlay, _: Modifiers| {
                overlay.set_menu_picture(shot.clone())
            }),
            pressable,
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Gallery {
    album: Album,
    at: usize,
}

impl Gallery {
    pub(crate) fn showing(&self, at: usize) -> Option<Gallery> {
        (at < self.album.shots.len()).then(|| Gallery {
            album: self.album.clone(),
            at,
        })
    }

    fn shot(&self) -> &Shot {
        &self.album.shots[self.at]
    }
}

pub(crate) fn view(chat: &Chat) -> Element {
    let conversation = chat.conversation();
    let Some(gallery) = conversation.overlay().gallery() else {
        return Element::empty();
    };
    let shot = gallery.shot();
    let sender = &gallery.album.sender;
    let preview = shot
        .preview
        .as_ref()
        .filter(|preview| **preview != shot.full)
        .and_then(|preview| pictures::fetched(preview, PREVIEW_AT));
    let picture =
        social_lightbox::Picture::new(shot.full.url(), pictures::fetching(&shot.full, LOADED_AT))
            .preview(preview)
            .stated(shot.width, shot.height)
            .animated(shot.animated);
    let shots = Arc::clone(&gallery.album.shots);
    lightbox(picture)
        .album(gallery.at, shots.len())
        .thumbnails(move |at| {
            let shot = &shots[at];
            pictures::fetched(shot.preview.as_ref().unwrap_or(&shot.full), THUMB_AT)
                .map(ImageSource::from)
        })
        .header(
            pictures::face(sender.avatar.as_ref(), &sender.name, FACE),
            sender.name.clone(),
            time::sent_at(sender.at),
        )
        .caption(shot.description.clone())
        .link(shot.url.clone())
        .notice(conversation.media().notice().map(notice_bar))
        .on_show(|overlay: &mut Overlay, at: usize| overlay.show_shot(at))
        .on_save(shot.saving())
        .on_close(|overlay: &mut Overlay| overlay.close())
        .on_failure(Media::show_notice)
        .build()
}
