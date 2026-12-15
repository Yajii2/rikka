use rikka_app::prelude::*;

use crate::app::Twitter;

#[derive(State)]
pub(crate) struct Chats {
    unread: Tracked<u64>,
}

impl Chats {
    pub(crate) fn new() -> Chats {
        Chats {
            unread: Tracked::new(0),
        }
    }

    pub(crate) fn unread(&self) -> u64 {
        *self.unread
    }
}

impl std::fmt::Debug for Chats {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Chats").finish_non_exhaustive()
    }
}

impl Twitter {
    pub(crate) fn open_chats(&mut self) {}

    pub(crate) fn chats_reset(&mut self) {}
}

pub(crate) fn view(_twitter: &Twitter) -> Element {
    spacer().any()
}
