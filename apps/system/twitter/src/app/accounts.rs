use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rikka_account_book::PendingAccount;
use rikka_app::prelude::*;
use rikka_web::{CloseReason, Cookie, Event};
use twitter_client::{COOKIE_SITE, Feed, Link, SIGN_IN_URL};
use twitter_core::{Cookies, Error, SavedAccount};

use super::{Stage, Twitter};
use crate::navigation::Route;

const PORTAL: &str = "twitter-sign-in-portal";
const SIGN_IN: &str = "twitter-sign-in";
const RESUME: &str = "twitter-resume";
const BADGES: &str = "twitter-badges";
const BADGE_PERIOD: Duration = Duration::from_secs(60);

impl Twitter {
    pub(crate) fn start(&mut self) {
        match self.accounts.current().cloned() {
            Some(saved) => self.resume(saved),
            None => {
                self.stage.set(Stage::SignIn);
                self.signing.show();
            }
        }
    }

    fn resume(&mut self, saved: SavedAccount) {
        self.stage.set(Stage::Connecting);
        self.error_message.set(None);
        let folder = self.accounts.folder(&saved.key);
        let language = self.language.clone();
        let key = saved.key.clone();
        spawn_keyed(
            RESUME,
            async move { twitter_client::resume(&folder, &language).await },
            move |twitter: &mut Twitter, resumed: twitter_core::Result<Option<Link>>| {
                twitter.resumed(&key, resumed);
            },
        );
    }

    fn resumed(&mut self, key: &str, resumed: twitter_core::Result<Option<Link>>) {
        match resumed {
            Ok(Some(link)) => self.install(key.to_owned(), link),
            Ok(None) => {
                let name = self
                    .accounts
                    .find(key)
                    .map(|saved| saved.account.handle.clone())
                    .unwrap_or_default();
                self.stage.set(Stage::SignIn);
                self.signing.show();
                self.error_message.set(Some(
                    tr!("twitter.accounts.expired", name = name.as_str()).to_string(),
                ));
            }
            Err(error) => self.error_message.set(Some(error.to_string())),
        }
    }

    pub(crate) fn retry(&mut self) {
        if let Some(saved) = self.accounts.current().cloned() {
            self.resume(saved);
        }
    }

    pub(crate) fn sign_in(&mut self) {
        self.close_overlays();
        cancel(SIGN_IN);
        cancel(PORTAL);
        match self.signing.begin(SIGN_IN_URL) {
            Ok(attempt) => {
                if let Some(events) = self.signing.session().and_then(rikka_web::Session::events) {
                    stream_keyed(
                        PORTAL,
                        events,
                        move |twitter: &mut Twitter, event: Event| {
                            twitter.portal_event(attempt, event);
                        },
                    );
                }
            }
            Err(message) => self.signing.fail(message),
        }
    }

    pub(crate) fn leave_sign_in(&mut self) {
        cancel(PORTAL);
        cancel(SIGN_IN);
        self.signing.close();
        if self.link.is_some() {
            self.stage.set(Stage::Desk);
        }
    }

    fn portal_event(&mut self, attempt: u64, event: Event) {
        skip_view();
        if !self.signing.is_attempt(attempt) {
            return;
        }
        match event {
            Event::NewSession(opening) => {
                if let Some(portal) = self.signing.portal() {
                    portal.follow(opening);
                }
            }
            Event::PageStopped { .. } | Event::Changed => self.check_cookies(attempt),
            Event::Closed(CloseReason::EngineExited) => {
                cancel(PORTAL);
                self.signing
                    .fail(tr!("twitter.signing.page-closed").to_string());
            }
            _ => {}
        }
    }

    fn check_cookies(&mut self, attempt: u64) {
        let Some(portal) = self.signing.portal() else {
            return;
        };
        let address = portal.session().page().uri.clone();
        if !(address.starts_with("https://x.com/") || address.starts_with("https://twitter.com/")) {
            return;
        }
        let cookies = portal.cookies(COOKIE_SITE);
        if !self.signing.try_check() {
            return;
        }
        spawn(
            cookies,
            move |twitter: &mut Twitter, found: rikka_web::Result<Vec<Cookie>>| {
                twitter.signing.checked();
                match found {
                    Ok(found) => twitter.cookies_found(attempt, found),
                    Err(error) => tracing::warn!("failed to read sign-in cookies: {error}"),
                }
            },
        );
    }

    fn cookies_found(&mut self, attempt: u64, found: Vec<Cookie>) {
        if !self.signing.is_attempt(attempt) {
            return;
        }
        let mut cookies = Cookies::new();
        for cookie in found {
            if cookie.host.trim_start_matches('.').ends_with("x.com") {
                cookies.set(cookie.name, cookie.value);
            }
        }
        if !cookies.is_signed_in() {
            return;
        }
        cancel(PORTAL);
        self.signing.verifying();
        let pending = match self.accounts.reserve() {
            Ok(pending) => pending,
            Err(error) => {
                self.signing.fail(error.to_string());
                return;
            }
        };
        let folder: PathBuf = pending.folder().to_owned();
        let language = self.language.clone();
        spawn_keyed(
            SIGN_IN,
            async move {
                let linked = twitter_client::adopt(&folder, cookies, &language).await;
                (pending, linked)
            },
            move |twitter: &mut Twitter,
                  (pending, linked): (PendingAccount, twitter_core::Result<Link>)| {
                twitter.signed(attempt, pending, linked);
            },
        );
    }

    fn signed(
        &mut self,
        attempt: u64,
        pending: PendingAccount,
        linked: twitter_core::Result<Link>,
    ) {
        if !self.signing.is_attempt(attempt) {
            return;
        }
        let link = match linked {
            Ok(link) => link,
            Err(Error::Cancelled) => return,
            Err(error) => {
                self.signing.fail(error.to_string());
                return;
            }
        };
        let account = link.account.clone();
        match self
            .accounts
            .commit(pending, |key| SavedAccount { key, account })
        {
            Ok(committed) => {
                if let Some(removal) = committed.replaced {
                    spawn_blocking(
                        move || removal.wait(),
                        |result: rikka_account_book::Result<()>| {
                            if let Err(error) = result {
                                tracing::warn!("failed to remove a replaced account: {error}");
                            }
                        },
                    );
                }
                self.signing.close();
                self.saved.set(self.accounts.all().to_vec());
                self.install(committed.saved.key, link);
            }
            Err(error) => self.signing.fail(error.to_string()),
        }
    }

    fn install(&mut self, key: String, link: Link) {
        let account = link.account.clone();
        if let Err(error) = self.accounts.update(&key, |saved| saved.account = account) {
            tracing::warn!("failed to update the saved account: {error}");
        }
        if let Err(error) = self.accounts.choose(&key) {
            tracing::warn!("failed to choose the account: {error}");
        }
        self.saved.set(self.accounts.all().to_vec());
        self.current.set(Some(key));
        self.me.set(Some(Arc::clone(&link.user)));
        self.link = Some(link);
        self.feeds.clear();
        self.chats_reset();
        self.composer_reset();
        self.nav.root(Route::Home(Feed::ForYou));
        self.stage.set(Stage::Desk);
        self.error_message.set(None);
        self.open_top();
        self.load(crate::feeds::FeedKey::Trends, crate::feeds::Loading::First);
        self.poll_badges();
        every_keyed(BADGES, BADGE_PERIOD, |twitter: &mut Twitter| {
            twitter.poll_badges()
        });
    }

    fn poll_badges(&mut self) {
        skip_view();
        let Some(client) = self.client() else {
            return;
        };
        spawn(
            async move { client.badge_counts().await },
            |twitter: &mut Twitter, counts: twitter_core::Result<twitter_client::BadgeCounts>| {
                match counts {
                    Ok(counts) if counts != *twitter.badges => twitter.badges.set(counts),
                    Ok(_) => skip_view(),
                    Err(error) if error.is_signed_out() => twitter.signed_out(),
                    Err(error) => tracing::debug!("failed to read badge counts: {error}"),
                }
            },
        );
    }

    pub(crate) fn clear_notification_badge(&mut self) {
        if self.badges.notifications != 0 {
            let mut counts = *self.badges;
            counts.notifications = 0;
            self.badges.set(counts);
        }
    }

    pub(crate) fn switch_account(&mut self, key: String) {
        self.close_overlays();
        if self.current.as_deref() == Some(key.as_str()) {
            return;
        }
        let Some(saved) = self.accounts.find(&key).cloned() else {
            return;
        };
        if let Err(error) = self.accounts.choose(&key) {
            self.show_toast(error.to_string());
            return;
        }
        self.current.set(Some(key));
        self.detach();
        self.resume(saved);
    }

    pub(crate) fn sign_out(&mut self) {
        self.close_overlays();
        let Some(key) = self.current.as_ref().cloned() else {
            return;
        };
        self.detach();
        match self.accounts.forget(&key) {
            Ok(Some(removal)) => {
                spawn_blocking(
                    move || removal.wait(),
                    |result: rikka_account_book::Result<()>| {
                        if let Err(error) = result {
                            tracing::warn!("failed to remove the account: {error}");
                        }
                    },
                );
            }
            Ok(None) => {}
            Err(error) => self.show_toast(error.to_string()),
        }
        self.saved.set(self.accounts.all().to_vec());
        let next = self.accounts.current().cloned();
        self.current
            .set(next.as_ref().map(|saved| saved.key.clone()));
        match next {
            Some(saved) => self.resume(saved),
            None => {
                self.stage.set(Stage::SignIn);
                self.signing.show();
            }
        }
    }

    pub(crate) fn signed_out(&mut self) {
        if self.link.is_none() {
            return;
        }
        let handle = self
            .me
            .as_ref()
            .map(|me| me.handle.clone())
            .unwrap_or_default();
        self.detach();
        self.stage.set(Stage::SignIn);
        self.signing.show();
        self.error_message.set(Some(
            tr!("twitter.accounts.expired", name = handle.as_str()).to_string(),
        ));
    }

    fn detach(&mut self) {
        cancel(BADGES);
        cancel(RESUME);
        self.link = None;
        self.me.set(None);
        self.badges.set(twitter_client::BadgeCounts::default());
        self.feeds.clear();
        self.chats_reset();
        self.composer_reset();
    }
}
