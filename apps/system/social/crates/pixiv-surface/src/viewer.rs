use std::sync::Arc;

use pixiv_api::{Illust, IllustId};
use pixiv_client::{Animation, Pages};
use rikka_app::prelude::*;
use rikka_widgets::row;

use crate::hub::Pixiv;
use crate::pictures;

const FRAME: &str = "pixiv-ugoira-frame";
const BACKDROP: Color = Color::rgba(0.0, 0.0, 0.0, 0.92);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Viewing {
    pub(crate) illust: Arc<Illust>,
    pub(crate) index: usize,
}

#[derive(State)]
pub(crate) struct Viewer {
    viewing: Tracked<Option<Viewing>>,
    playing: Tracked<Option<IllustId>>,
    frame: Tracked<usize>,
    paused: Tracked<bool>,
    #[untracked]
    animation: Option<Arc<Animation>>,
}

impl Viewer {
    pub(crate) fn new() -> Viewer {
        Viewer {
            viewing: Tracked::new(None),
            playing: Tracked::new(None),
            frame: Tracked::new(0),
            paused: Tracked::new(false),
            animation: None,
        }
    }

    pub(crate) fn viewing(&self) -> Option<&Viewing> {
        self.viewing.as_ref()
    }

    pub(crate) fn show(&mut self, illust: Arc<Illust>, index: usize) {
        self.viewing.set(Some(Viewing { illust, index }));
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
        let count = viewing.illust.pages.len().max(1) as isize;
        let index = (viewing.index as isize + by).rem_euclid(count) as usize;
        let illust = Arc::clone(&viewing.illust);
        self.viewing.set(Some(Viewing { illust, index }));
    }

    pub(crate) fn frame_of(&self, id: IllustId) -> Option<usize> {
        (*self.playing == Some(id)).then_some(*self.frame)
    }

    pub(crate) fn is_paused(&self) -> bool {
        *self.paused
    }

    pub(crate) fn play(&mut self, id: IllustId, animation: Arc<Animation>) {
        if *self.playing == Some(id) {
            return;
        }
        self.animation = Some(animation);
        self.playing.set(Some(id));
        self.frame.set(0);
        self.paused.set(false);
        self.schedule();
    }

    pub(crate) fn toggle_pause(&mut self) {
        let paused = !*self.paused;
        self.paused.set(paused);
        match paused {
            true => cancel(FRAME),
            false => self.schedule(),
        }
    }

    pub(crate) fn stop(&mut self) {
        cancel(FRAME);
        self.animation = None;
        if self.playing.is_some() {
            self.playing.set(None);
        }
    }

    fn schedule(&mut self) {
        let Some(animation) = &self.animation else {
            return;
        };
        let Some(still) = animation.frames.get(*self.frame) else {
            return;
        };
        after_keyed(FRAME, still.delay, |viewer: &mut Viewer| viewer.advance());
    }

    fn advance(&mut self) {
        let Some(count) = self
            .animation
            .as_ref()
            .map(|animation| animation.frames.len())
        else {
            return;
        };
        if count == 0 || *self.paused {
            return;
        }
        self.frame.set((*self.frame + 1) % count);
        self.schedule();
    }
}

impl std::fmt::Debug for Viewer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Viewer")
            .field("playing", &*self.playing)
            .finish_non_exhaustive()
    }
}

pub(crate) fn lightbox(pixiv: &Pixiv) -> Element {
    let Some(viewing) = pixiv.here().viewer.viewing() else {
        return spacer().any();
    };
    let illust = Arc::clone(&viewing.illust);
    let index = viewing.index;
    let count = illust.pages.len();
    let page = illust.pages.get(index);
    let picture = page
        .and_then(|page| page.original.as_deref().and_then(pictures::fetched))
        .or_else(|| {
            page.and_then(|page| page.shown())
                .and_then(pictures::fetched)
        });
    let shown = match picture {
        Some(bytes) => image(bytes).fit(ImageFit::Contain).fill().any(),
        None => container(spinner()).center().fill().any(),
    };
    let arrow = |symbol: MaterialSymbol, by: isize, label: Label| {
        button(icon(symbol).extent(Length::px(28.0)).color(Color::WHITE))
            .icon_only()
            .ghost()
            .large()
            .on_press(move |viewer: &mut Viewer| viewer.step(by))
            .tooltip(label)
    };
    let saved = Arc::clone(&illust);
    let top = row! {
        button(icon(MaterialSymbol::CLOSE).extent(Length::px(22.0)).color(Color::WHITE))
            .icon_only()
            .ghost()
            .on_press(|viewer: &mut Viewer| viewer.close())
            .tooltip(tr!("pixiv.close"));
        text(illust.title.clone()).label().semibold().color(Color::WHITE).no_wrap().grow(1.0).min_width(0.0);
        if count > 1 {
            motion::roll(index, text(format!("{} / {count}", index + 1)).label().color(Color::WHITE).tabular());
        }
        button(icon(MaterialSymbol::DOWNLOAD).extent(Length::px(22.0)).color(Color::WHITE))
            .icon_only()
            .ghost()
            .on_press(move |pixiv: &mut Pixiv| pixiv.save(Arc::clone(&saved), Pages::One(index)))
            .tooltip(tr!("pixiv.save.page"));
    }
    .gap(Space::SNUG)
    .align_items(Align::Center)
    .padding(Inset::all(Space::NORMAL))
    .fill_width();
    let middle = row! {
        if count > 1 {
            arrow(MaterialSymbol::CHEVRON_LEFT, -1, tr!("pixiv.viewer.previous"));
        }
        motion::through(index, container(shown).grow(1.0).fill_height()).grow(1.0);
        if count > 1 {
            arrow(MaterialSymbol::CHEVRON_RIGHT, 1, tr!("pixiv.viewer.next"));
        }
    }
    .gap(Space::NORMAL)
    .align_items(Align::Center)
    .padding(Inset::xy(Space::NORMAL, Space::NONE))
    .grow(1.0)
    .fill_width();
    container(
        rikka_widgets::column! {
            top;
            middle;
            spacer().height(Space::NORMAL.px());
        }
        .fill(),
    )
    .background(BACKDROP)
    .on_chord(Key::ArrowLeft, Modifiers::NONE, |viewer: &mut Viewer| {
        viewer.step(-1)
    })
    .on_chord(Key::ArrowRight, Modifiers::NONE, |viewer: &mut Viewer| {
        viewer.step(1)
    })
    .fill()
    .any()
}
