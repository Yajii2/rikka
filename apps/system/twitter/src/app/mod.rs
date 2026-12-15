mod accounts;
mod actions;
mod browsing;

use std::sync::Arc;

use rikka_account_book::Accounts;
use rikka_app::WindowShape;
use rikka_app::prelude::*;
use twitter_client::{BadgeCounts, Client, Link};
use twitter_core::{SavedAccount, User};

use crate::chats::Chats;
use crate::composer::Composer;
use crate::feeds::Feeds;
use crate::gallery::Gallery;
use crate::navigation::Navigation;
use crate::signing::Signing;

pub(crate) use actions::Confirm;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Starting,
    SignIn,
    Connecting,
    Desk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Breadth {
    Wide,
    Medium,
    Narrow,
}

const WIDE: f32 = 1280.0;
const MEDIUM: f32 = 1000.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Toast {
    pub(crate) message: String,
    pub(crate) serial: u64,
}

#[derive(State)]
pub(crate) struct Twitter {
    stage: Tracked<Stage>,
    breadth: Tracked<Breadth>,
    error_message: Tracked<Option<String>>,
    #[untracked]
    accounts: Accounts<SavedAccount>,
    saved: Tracked<Vec<SavedAccount>>,
    current: Tracked<Option<String>>,
    #[untracked]
    link: Option<Link>,
    me: Tracked<Option<Arc<User>>>,
    badges: Tracked<BadgeCounts>,
    toast: Tracked<Option<Toast>>,
    confirm: Tracked<Option<Confirm>>,
    #[untracked]
    language: String,
    #[untracked]
    serial: u64,
    #[untracked]
    sender: Sender<Twitter>,
    #[state]
    pub(crate) signing: Signing,
    #[state]
    pub(crate) nav: Navigation,
    #[state]
    pub(crate) feeds: Feeds,
    #[state]
    pub(crate) composer: Composer,
    #[state]
    pub(crate) gallery: Gallery,
    #[state]
    pub(crate) chats: Chats,
    #[state]
    pub(crate) search: Search,
}

#[derive(State)]
pub(crate) struct Search {
    #[untracked]
    pub(crate) draft: TextDocument,
    pub(crate) suggestions: Tracked<Option<twitter_client::Typeahead>>,
}

impl Search {
    fn new() -> Search {
        Search {
            draft: TextDocument::new(""),
            suggestions: Tracked::new(None),
        }
    }
}

impl std::fmt::Debug for Search {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Search").finish_non_exhaustive()
    }
}

impl Twitter {
    pub(crate) fn new(sender: Sender<Twitter>, accounts: Accounts<SavedAccount>) -> Twitter {
        let saved = accounts.all().to_vec();
        let current = accounts.current().map(|saved| saved.key.clone());
        Twitter {
            stage: Tracked::new(Stage::Starting),
            breadth: Tracked::new(Breadth::Wide),
            error_message: Tracked::new(None),
            accounts,
            saved: Tracked::new(saved),
            current: Tracked::new(current),
            link: None,
            me: Tracked::new(None),
            badges: Tracked::new(BadgeCounts::default()),
            toast: Tracked::new(None),
            confirm: Tracked::new(None),
            language: rikka_i18n::current_locale().language().to_owned(),
            serial: 0,
            sender,
            signing: Signing::new(),
            nav: Navigation::new(),
            feeds: Feeds::new(),
            composer: Composer::new(),
            gallery: Gallery::new(),
            chats: Chats::new(),
            search: Search::new(),
        }
    }

    pub(crate) fn stage(&self) -> Stage {
        *self.stage
    }

    pub(crate) fn error_message(&self) -> Option<&str> {
        self.error_message.as_deref()
    }

    pub(crate) fn breadth(&self) -> Breadth {
        *self.breadth
    }

    pub(crate) fn reshaped(&mut self, shape: WindowShape) {
        let width = shape.size.width;
        let breadth = if width >= WIDE {
            Breadth::Wide
        } else if width >= MEDIUM {
            Breadth::Medium
        } else {
            Breadth::Narrow
        };
        if breadth != *self.breadth {
            with_animation(Motion::Standard, || self.breadth.set(breadth));
        } else {
            skip_view();
        }
    }

    pub(crate) fn saved(&self) -> &[SavedAccount] {
        &self.saved
    }

    pub(crate) fn current_key(&self) -> Option<&str> {
        self.current.as_deref()
    }

    pub(crate) fn me(&self) -> Option<&Arc<User>> {
        self.me.as_ref()
    }

    pub(crate) fn badges(&self) -> BadgeCounts {
        *self.badges
    }

    pub(crate) fn toast(&self) -> Option<&Toast> {
        self.toast.as_ref()
    }

    pub(crate) fn confirm(&self) -> Option<&Confirm> {
        self.confirm.as_ref()
    }

    pub(crate) fn signing(&self) -> &Signing {
        &self.signing
    }

    pub(crate) fn nav(&self) -> &Navigation {
        &self.nav
    }

    pub(crate) fn feeds(&self) -> &Feeds {
        &self.feeds
    }

    pub(crate) fn composer(&self) -> &Composer {
        &self.composer
    }

    pub(crate) fn gallery(&self) -> &Gallery {
        &self.gallery
    }

    pub(crate) fn chats(&self) -> &Chats {
        &self.chats
    }

    pub(crate) fn search(&self) -> &Search {
        &self.search
    }

    pub(crate) fn sender(&self) -> Sender<Twitter> {
        self.sender.clone()
    }

    pub(crate) fn has_desk(&self) -> bool {
        self.link.is_some()
    }

    pub(crate) fn client(&self) -> Option<Client> {
        self.link.as_ref().map(|link| link.client.clone())
    }

    pub(crate) fn show_toast(&mut self, message: impl Into<String>) {
        self.serial += 1;
        let serial = self.serial;
        self.toast.set(Some(Toast {
            message: message.into(),
            serial,
        }));
        after_keyed("twitter-toast", TOAST_TIME, move |twitter: &mut Twitter| {
            if twitter
                .toast
                .as_ref()
                .is_some_and(|toast| toast.serial == serial)
            {
                twitter.toast.set(None);
            }
        });
    }

    pub(crate) fn dismiss_toast(&mut self) {
        self.toast.set(None);
    }

    pub(crate) fn failed(&mut self, error: &twitter_core::Error) {
        if error.is_signed_out() {
            self.signed_out();
            return;
        }
        self.show_toast(error.to_string());
    }
}

const TOAST_TIME: std::time::Duration = std::time::Duration::from_secs(4);

impl std::fmt::Debug for Twitter {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Twitter")
            .field("stage", &*self.stage)
            .field("current", &*self.current)
            .finish_non_exhaustive()
    }
}
