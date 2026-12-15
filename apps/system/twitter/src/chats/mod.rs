mod view;

use std::sync::Arc;
use std::time::Duration;

use rikka_app::prelude::*;
use twitter_chat::{Body, Message};
use twitter_client::{Access, ChatConversation, ChatSnapshot};
use twitter_core::{Error, User};

use crate::app::Twitter;

pub(crate) use view::{finder, view};

const PULLING: &str = "twitter-chat-pull";
const PULL_PERIOD: Duration = Duration::from_secs(5);
const FINDING: &str = "twitter-chat-people";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Idle,
    Checking,
    Passcode,
    Unlocking,
    Unavailable,
    Loading,
    Ready,
    Failed(String),
}

#[derive(State)]
pub(crate) struct Chats {
    phase: Tracked<Phase>,
    snapshot: Tracked<Arc<ChatSnapshot>>,
    open: Tracked<Option<String>>,
    #[untracked]
    passcode: TextDocument,
    passcode_error: Tracked<Option<String>>,
    #[untracked]
    draft: TextDocument,
    draft_empty: Tracked<bool>,
    reply: Tracked<Option<String>>,
    sending: Tracked<bool>,
    history: Tracked<Option<String>>,
    finder: Tracked<bool>,
    #[untracked]
    query: TextDocument,
    found: Tracked<Vec<Arc<User>>>,
    starting: Tracked<bool>,
}

impl std::fmt::Debug for Chats {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Chats")
            .field("phase", &*self.phase)
            .finish_non_exhaustive()
    }
}

impl Chats {
    pub(crate) fn new() -> Chats {
        Chats {
            phase: Tracked::new(Phase::Idle),
            snapshot: Tracked::new(Arc::new(ChatSnapshot::default())),
            open: Tracked::new(None),
            passcode: TextDocument::new(""),
            passcode_error: Tracked::new(None),
            draft: TextDocument::new(""),
            draft_empty: Tracked::new(true),
            reply: Tracked::new(None),
            sending: Tracked::new(false),
            history: Tracked::new(None),
            finder: Tracked::new(false),
            query: TextDocument::new(""),
            found: Tracked::new(Vec::new()),
            starting: Tracked::new(false),
        }
    }

    pub(crate) fn unread(&self) -> Option<u64> {
        (*self.phase == Phase::Ready).then(|| {
            self.snapshot
                .conversations
                .iter()
                .filter(|conversation| !conversation.muted && conversation.unread > 0)
                .count() as u64
        })
    }

    pub(crate) fn phase(&self) -> &Phase {
        &self.phase
    }

    pub(crate) fn snapshot(&self) -> &Arc<ChatSnapshot> {
        &self.snapshot
    }

    pub(crate) fn open_id(&self) -> Option<&str> {
        self.open.as_deref()
    }

    pub(crate) fn opened(&self) -> Option<&Arc<ChatConversation>> {
        let open = self.open.as_deref()?;
        self.snapshot
            .conversations
            .iter()
            .find(|conversation| conversation.id == open)
    }

    pub(crate) fn passcode(&self) -> &TextDocument {
        &self.passcode
    }

    pub(crate) fn passcode_error(&self) -> Option<&str> {
        self.passcode_error.as_deref()
    }

    pub(crate) fn draft(&self) -> &TextDocument {
        &self.draft
    }

    pub(crate) fn can_send(&self) -> bool {
        !*self.draft_empty && !*self.sending
    }

    pub(crate) fn is_sending(&self) -> bool {
        *self.sending
    }

    pub(crate) fn reply(&self) -> Option<&Message> {
        let sequence = self.reply.as_deref()?;
        self.opened()?
            .thread
            .messages()
            .iter()
            .find(|message| message.sequence == sequence)
    }

    pub(crate) fn is_loading_history(&self) -> bool {
        self.history.is_some()
    }

    pub(crate) fn is_finding(&self) -> bool {
        *self.finder
    }

    pub(crate) fn query(&self) -> &TextDocument {
        &self.query
    }

    pub(crate) fn found(&self) -> &[Arc<User>] {
        &self.found
    }

    pub(crate) fn is_starting(&self) -> bool {
        *self.starting
    }

    pub(crate) fn typed(&mut self) {
        let empty = self.draft.text().trim().is_empty();
        self.draft_empty.set(empty);
    }

    pub(crate) fn reply_to(&mut self, sequence: String) {
        self.reply.set(Some(sequence));
    }

    pub(crate) fn cancel_reply(&mut self) {
        self.reply.set(None);
    }

    pub(crate) fn close_finder(&mut self) {
        self.finder.set(false);
        self.found.set(Vec::new());
        self.query.set_text("");
    }

    fn adopt(&mut self, snapshot: ChatSnapshot) {
        *self.snapshot = Arc::new(snapshot);
    }
}

fn describe(error: &Error) -> String {
    match error {
        Error::WrongPasscode { guesses_remaining } => tr!(
            "twitter.chats.wrong-passcode",
            count = i64::from(*guesses_remaining)
        )
        .to_string(),
        other => other.to_string(),
    }
}

impl Twitter {
    pub(crate) fn open_chats(&mut self) {
        match self.chats.phase() {
            Phase::Idle | Phase::Failed(_) => self.check_chats(),
            Phase::Ready => self.pull_chats(),
            _ => {}
        }
    }

    pub(crate) fn chats_reset(&mut self) {
        cancel(PULLING);
        cancel(FINDING);
        self.chats = Chats::new();
    }

    fn check_chats(&mut self) {
        let Some(client) = self.client() else {
            return;
        };
        self.chats.phase.set(Phase::Checking);
        let chats = client.chats().clone();
        spawn(
            async move { chats.access().await },
            |twitter: &mut Twitter, access: twitter_core::Result<Access>| match access {
                Ok(Access::Unlocked) => twitter.load_chats(),
                Ok(Access::Passcode) => twitter.chats.phase.set(Phase::Passcode),
                Ok(Access::Unavailable) => twitter.chats.phase.set(Phase::Unavailable),
                Err(error) if error.is_signed_out() => twitter.signed_out(),
                Err(error) => twitter.chats.phase.set(Phase::Failed(describe(&error))),
            },
        );
    }

    pub(crate) fn retry_chats(&mut self) {
        self.check_chats();
    }

    pub(crate) fn unlock_chats(&mut self) {
        let passcode = self.chats.passcode.text();
        if passcode.trim().is_empty() || *self.chats.phase == Phase::Unlocking {
            return;
        }
        let Some(client) = self.client() else {
            return;
        };
        self.chats.phase.set(Phase::Unlocking);
        self.chats.passcode_error.set(None);
        let chats = client.chats().clone();
        spawn(
            async move { chats.unlock(passcode.trim().to_owned()).await },
            |twitter: &mut Twitter, unlocked: twitter_core::Result<()>| {
                twitter.chats.passcode.set_text("");
                match unlocked {
                    Ok(()) => twitter.load_chats(),
                    Err(error) => {
                        twitter.chats.phase.set(Phase::Passcode);
                        twitter.chats.passcode_error.set(Some(describe(&error)));
                    }
                }
            },
        );
    }

    fn load_chats(&mut self) {
        let Some(client) = self.client() else {
            return;
        };
        self.chats.phase.set(Phase::Loading);
        let chats = client.chats().clone();
        spawn(
            async move { chats.refresh().await },
            |twitter: &mut Twitter, loaded: twitter_core::Result<ChatSnapshot>| match loaded {
                Ok(snapshot) => {
                    with_animation(Motion::Standard, || {
                        twitter.chats.adopt(snapshot);
                        twitter.chats.phase.set(Phase::Ready);
                    });
                    every_keyed(PULLING, PULL_PERIOD, Twitter::pull_chats);
                    twitter.read_open_chat();
                }
                Err(error) if error.is_signed_out() => twitter.signed_out(),
                Err(error) => twitter.chats.phase.set(Phase::Failed(describe(&error))),
            },
        );
    }

    fn land_chats(&mut self, outcome: twitter_core::Result<ChatSnapshot>) {
        match outcome {
            Ok(snapshot) => {
                let changed = snapshot.conversations.len()
                    != self.chats.snapshot.conversations.len()
                    || snapshot
                        .conversations
                        .iter()
                        .zip(&self.chats.snapshot.conversations)
                        .any(|(new, old)| !Arc::ptr_eq(new, old));
                if changed {
                    with_animation(Motion::Standard, || self.chats.adopt(snapshot));
                    self.read_open_chat();
                } else {
                    skip_view();
                }
            }
            Err(error) if error.is_signed_out() => self.signed_out(),
            Err(error) => {
                skip_view();
                tracing::debug!("failed to update chats: {error}");
            }
        }
    }

    pub(crate) fn pull_chats(&mut self) {
        skip_view();
        if *self.chats.phase != Phase::Ready {
            return;
        }
        let Some(client) = self.client() else {
            return;
        };
        let chats = client.chats().clone();
        spawn(async move { chats.pull().await }, Twitter::land_chats);
    }

    pub(crate) fn more_chats(&mut self) {
        skip_view();
        if !self.chats.snapshot.more {
            return;
        }
        let Some(client) = self.client() else {
            return;
        };
        let chats = client.chats().clone();
        spawn_keyed(
            "twitter-chat-inbox",
            async move { chats.more_inbox().await },
            Twitter::land_chats,
        );
    }

    pub(crate) fn open_chat(&mut self, conversation: String) {
        if self.chats.open.as_deref() == Some(conversation.as_str()) {
            return;
        }
        with_animation(Motion::Standard, || {
            self.chats.open.set(Some(conversation));
            self.chats.reply.set(None);
        });
        self.chats.draft.set_text("");
        self.chats.draft_empty.set(true);
        self.read_open_chat();
        let thin = self.chats.opened().is_some_and(|conversation| {
            conversation.thread.messages().len() < 2 && conversation.has_more
        });
        if thin {
            self.older_chat();
        }
    }

    pub(crate) fn close_chat(&mut self) {
        with_animation(Motion::Standard, || self.chats.open.set(None));
    }

    fn read_open_chat(&mut self) {
        let Some(conversation) = self.chats.opened() else {
            return;
        };
        if conversation.unread == 0 || self.nav().top() != &crate::navigation::Route::Messages {
            return;
        }
        let id = conversation.id.clone();
        let Some(client) = self.client() else {
            return;
        };
        let chats = client.chats().clone();
        spawn(
            async move { chats.mark_read(id).await },
            Twitter::land_chats,
        );
    }

    pub(crate) fn older_chat(&mut self) {
        let Some(conversation) = self.chats.opened() else {
            skip_view();
            return;
        };
        if !conversation.has_more || self.chats.history.is_some() {
            skip_view();
            return;
        }
        let id = conversation.id.clone();
        let Some(client) = self.client() else {
            return;
        };
        self.chats.history.set(Some(id.clone()));
        let chats = client.chats().clone();
        spawn(
            async move { chats.history(id).await },
            |twitter: &mut Twitter, loaded: twitter_core::Result<ChatSnapshot>| {
                twitter.chats.history.set(None);
                twitter.land_chats(loaded);
            },
        );
    }

    pub(crate) fn send_chat(&mut self) {
        let text = self.chats.draft.text();
        let text = text.trim().to_owned();
        let Some(conversation) = (*self.chats.open).clone() else {
            return;
        };
        if text.is_empty() || *self.chats.sending {
            return;
        }
        let Some(client) = self.client() else {
            return;
        };
        let reply = (*self.chats.reply).clone();
        self.chats.sending.set(true);
        let chats = client.chats().clone();
        spawn(
            async move { chats.send(conversation, text, reply).await },
            |twitter: &mut Twitter, sent: twitter_core::Result<ChatSnapshot>| {
                twitter.chats.sending.set(false);
                match sent {
                    Ok(snapshot) => {
                        twitter.chats.draft.set_text("");
                        twitter.chats.draft_empty.set(true);
                        twitter.chats.reply.set(None);
                        twitter.land_chats(Ok(snapshot));
                    }
                    Err(error) if error.is_signed_out() => twitter.signed_out(),
                    Err(error) => twitter.show_toast(describe(&error)),
                }
            },
        );
    }

    pub(crate) fn react_chat(&mut self, sequence: String, emoji: String) {
        let Some(conversation) = self.chats.opened() else {
            return;
        };
        let me = self.me().map(|me| me.id.to_string()).unwrap_or_default();
        let adding = !conversation
            .thread
            .messages()
            .iter()
            .find(|message| message.sequence == sequence)
            .is_some_and(|message| {
                message
                    .reactions
                    .iter()
                    .any(|reaction| reaction.emoji == emoji && reaction.senders.contains(&me))
            });
        let id = conversation.id.clone();
        let Some(client) = self.client() else {
            return;
        };
        let chats = client.chats().clone();
        spawn(
            async move { chats.react(id, sequence, emoji, adding).await },
            |twitter: &mut Twitter, reacted: twitter_core::Result<ChatSnapshot>| match reacted {
                Err(error) if !error.is_signed_out() => twitter.show_toast(describe(&error)),
                other => twitter.land_chats(other),
            },
        );
    }

    pub(crate) fn copy_chat_text(&mut self, sequence: String) {
        let text = self.chats.opened().and_then(|conversation| {
            conversation
                .thread
                .messages()
                .iter()
                .find(|message| message.sequence == sequence)
                .and_then(|message| match &message.body {
                    Body::Contents(contents) => Some(contents.text.clone()),
                    _ => None,
                })
        });
        if let Some(text) = text {
            rikka_ui::clipboard::set_text(&text);
            self.show_toast(tr!("twitter.toast.copied").to_string());
        }
    }

    pub(crate) fn open_finder(&mut self) {
        self.chats.finder.set(true);
    }

    pub(crate) fn find_people(&mut self) {
        let query = self.chats.query.text();
        let query = query.trim().to_owned();
        if query.is_empty() {
            cancel(FINDING);
            self.chats.found.set(Vec::new());
            return;
        }
        let Some(client) = self.client() else {
            return;
        };
        let chats = client.chats().clone();
        spawn_keyed(
            FINDING,
            async move { chats.people(query).await },
            |twitter: &mut Twitter, found: twitter_core::Result<Vec<Arc<User>>>| match found {
                Ok(found) => twitter.chats.found.set(found),
                Err(error) => {
                    skip_view();
                    tracing::debug!("failed to search chat people: {error}");
                }
            },
        );
    }

    pub(crate) fn start_chat(&mut self, user: Arc<User>) {
        let Some(client) = self.client() else {
            return;
        };
        if *self.chats.starting {
            return;
        }
        self.chats.starting.set(true);
        let chats = client.chats().clone();
        spawn(
            async move { chats.start(user).await },
            |twitter: &mut Twitter, started: twitter_core::Result<(String, ChatSnapshot)>| {
                twitter.chats.starting.set(false);
                match started {
                    Ok((conversation, snapshot)) => {
                        twitter.chats.close_finder();
                        twitter.land_chats(Ok(snapshot));
                        twitter.open_chat(conversation);
                    }
                    Err(error) if error.is_signed_out() => twitter.signed_out(),
                    Err(error) => twitter.show_toast(describe(&error)),
                }
            },
        );
    }

    pub(crate) fn message_user(&mut self, user: Arc<User>) {
        self.go(crate::navigation::Destination::Messages);
        if *self.chats.phase == Phase::Ready {
            self.start_chat(user);
        } else {
            self.show_toast(tr!("twitter.chats.unlock-first").to_string());
        }
    }
}
