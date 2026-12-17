pub(crate) mod alerts;
mod calls;
mod configure;
mod linking;
mod manage;
mod me;
mod menus;
mod nav;
mod people;
mod screens;
mod signing;
mod spaces;

pub(crate) use manage::now_ms;

use std::collections::HashMap;
use std::sync::Arc;

use discord_client::Discord;
use discord_core::{ChannelId, SavedAccount, SpaceId, UserId};
use discord_preferences::{Appearance, Preferences};
use discord_voice::{Krisp, KrispState};
use rikka_account_book::Accounts;
use rikka_app::prelude::*;
use social_kit::{Alerts, ViewId};
use social_surface::{Opener, Translations};

use crate::account::{LinkedAccount, Location, Navigation, Scope};
use crate::channel_admin::ChannelAdmin;
use crate::conversation::Conversation;
use crate::friends::Friends;
use crate::manage::Manage;
use crate::member_menu::{MemberMenu, MemberTarget};
use crate::menus::Menus;
use crate::notices::Notices;
use crate::profile::Profiles;
use crate::screen::Screens;
use crate::settings::Settings;
use crate::sidebar::Sidebar;
use crate::signing::Signing;
use crate::space_admin::SpaceAdmin;
use crate::space_sheet::SpaceSheet;
use crate::voice::Calls;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    SignIn,
    Connecting,
    Desk,
}

const OUTSIDE: &str = "a Discord view handler runs inside its view's scope";
const CONVERSATION_LEAST: f32 = 360.0;
const ALERTS_KEPT: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Breadth {
    Narrow,
    Medium,
    Wide,
}

impl Breadth {
    fn of(width: f32) -> Breadth {
        let medium = CONVERSATION_LEAST + crate::members::WIDTH;
        if width >= crate::rail::WIDTH + crate::sidebar::WIDTH + medium {
            Breadth::Wide
        } else if width >= medium {
            Breadth::Medium
        } else {
            Breadth::Narrow
        }
    }
}

#[derive(State)]
pub(crate) struct DiscordView {
    pub(crate) current: Tracked<Option<String>>,
    pub(crate) pending_account: Tracked<Option<String>>,
    error_message: Tracked<Option<String>>,
    pub(crate) thread: Tracked<bool>,
    breadth: Tracked<Breadth>,
    #[untracked]
    pub(crate) places: HashMap<String, Navigation>,
    moved: Revision,
    #[untracked]
    rail_place: Place,
    #[untracked]
    members_place: Place,
    #[state]
    signing: Signing,
    #[state]
    sidebar: Sidebar,
    #[state]
    conversation: Conversation,
    #[state]
    profiles: Profiles,
    #[state]
    member_menu: MemberMenu,
    #[state]
    friends: Friends,
    #[state]
    pub(crate) space_sheet: SpaceSheet,
    #[state]
    pub(crate) settings: Settings,
    #[state]
    menus: Menus,
    #[state]
    manage: Manage,
    #[state]
    space_admin: SpaceAdmin,
    #[state]
    channel_admin: ChannelAdmin,
}

impl DiscordView {
    pub(crate) fn new(current: Option<String>) -> DiscordView {
        DiscordView {
            current: Tracked::new(current),
            pending_account: Tracked::new(None),
            error_message: Tracked::new(None),
            thread: Tracked::new(false),
            breadth: Tracked::new(Breadth::Wide),
            places: HashMap::new(),
            moved: Revision::new(),
            rail_place: Place::new(),
            members_place: Place::new(),
            signing: Signing::new(),
            sidebar: Sidebar::new(),
            conversation: Conversation::new(),
            profiles: Profiles::new(),
            member_menu: MemberMenu::new(),
            friends: Friends::new(),
            space_sheet: SpaceSheet::new(),
            settings: Settings::new(),
            menus: Menus::new(),
            manage: Manage::new(),
            space_admin: SpaceAdmin::new(),
            channel_admin: ChannelAdmin::new(),
        }
    }

    pub(crate) fn resized(&mut self, width: f32) {
        let breadth = Breadth::of(width);
        if breadth != *self.breadth {
            self.breadth.set(breadth);
        }
    }

    pub(crate) fn fits_members(&self) -> bool {
        let least = match *self.thread {
            true => Breadth::Medium,
            false => Breadth::Wide,
        };
        *self.breadth >= least
    }

    fn navigation(&self) -> Option<&Navigation> {
        self.moved.read();
        self.places.get(self.current.as_deref()?)
    }

    pub(crate) fn forget(&mut self, key: &str, gone: &discord_core::Update) {
        let Some(navigation) = self.places.get_mut(key) else {
            return;
        };
        let moved = match gone {
            discord_core::Update::ChannelGone(channel) => navigation.forget_channel(channel),
            discord_core::Update::SpaceGone(space) => navigation.forget_space(space),
            _ => false,
        };
        if moved {
            self.moved.changed();
        }
    }
}

impl std::fmt::Debug for DiscordView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DiscordView")
            .field("current", &*self.current)
            .finish_non_exhaustive()
    }
}

#[derive(State)]
pub struct Chat {
    #[untracked]
    pub(crate) opener: Opener,
    #[untracked]
    pub(crate) views: HashMap<ViewId, DiscordView>,
    pub(crate) shown: Revision,
    #[untracked]
    pub(crate) alerts: Alerts,
    pub(crate) alerted: Revision,
    #[untracked]
    discord: Arc<Discord>,
    #[untracked]
    krisp: Krisp,
    krisp_state: Tracked<KrispState>,
    pub(crate) accounts: Tracked<Accounts<SavedAccount>>,
    preferences: Tracked<Preferences>,
    appearance: Tracked<Appearance>,
    #[untracked]
    links: Vec<LinkedAccount>,
    joined: Revision,
    connection_error: Tracked<HashMap<String, String>>,
    pub(crate) trouble: Tracked<Option<String>>,
    #[untracked]
    notices: Notices,
    #[untracked]
    focused: bool,
    #[untracked]
    pub(crate) quiet: bool,
    #[untracked]
    pub(crate) translations: Translations,
    #[state]
    calls: Calls,
    #[state]
    screens: Screens,
}

impl Chat {
    pub(crate) fn new(
        opener: Opener,
        discord: Arc<Discord>,
        krisp: Krisp,
        accounts: Accounts<SavedAccount>,
        preferences: Preferences,
        translations: Translations,
    ) -> Chat {
        Chat {
            opener,
            views: HashMap::new(),
            shown: Revision::new(),
            alerts: Alerts::new(ALERTS_KEPT),
            alerted: Revision::new(),
            discord,
            krisp_state: Tracked::new(krisp.state()),
            krisp,
            accounts: Tracked::new(accounts),
            appearance: Tracked::new(preferences.appearance()),
            preferences: Tracked::new(preferences),
            links: Vec::new(),
            joined: Revision::new(),
            connection_error: Tracked::new(HashMap::new()),
            trouble: Tracked::new(None),
            notices: Notices::default(),
            focused: true,
            quiet: false,
            translations,
            calls: Calls::new(),
            screens: Screens::new(),
        }
    }

    pub(crate) fn view_mut(chat: &mut Chat, id: ViewId) -> Option<&mut DiscordView> {
        chat.views.get_mut(&id)
    }

    pub(crate) fn here_id() -> ViewId {
        scope_key::<ViewId>().expect(OUTSIDE)
    }

    pub(crate) fn here(&self) -> &DiscordView {
        self.views.get(&Chat::here_id()).expect(OUTSIDE)
    }

    pub(crate) fn here_mut(&mut self) -> &mut DiscordView {
        self.views.get_mut(&Chat::here_id()).expect(OUTSIDE)
    }

    pub(crate) fn views_of(&self, key: &str) -> Vec<ViewId> {
        self.views
            .iter()
            .filter(|(_, view)| view.current.as_deref() == Some(key))
            .map(|(id, _)| *id)
            .collect()
    }

    pub(crate) fn location(&self) -> Location {
        self.here()
            .navigation()
            .map_or_else(Location::home, |navigation| navigation.location().clone())
    }

    pub(crate) fn last_in(&self, scope: &Scope) -> Option<ChannelId> {
        self.here().navigation()?.last_in(scope).copied()
    }

    pub(crate) fn is_unfolded(&self, folder: &str) -> bool {
        self.here()
            .navigation()
            .is_some_and(|navigation| navigation.is_unfolded(folder))
    }

    pub(crate) fn go_to(&mut self, location: Location) -> bool {
        let view = self.here_mut();
        let Some(key) = view.current.as_ref().cloned() else {
            return false;
        };
        let moved = view.places.entry(key).or_default().go(location);
        if moved {
            view.moved.changed();
        }
        moved
    }

    pub(crate) fn toggle_folder_here(&mut self, folder: &str) {
        let view = self.here_mut();
        let Some(key) = view.current.as_ref().cloned() else {
            return;
        };
        view.places.entry(key).or_default().toggle_folder(folder);
        view.moved.changed();
    }

    pub(crate) fn links(&self) -> &[LinkedAccount] {
        self.joined.read();
        &self.links
    }

    pub(crate) fn member_menu(&self) -> &MemberMenu {
        &self.here().member_menu
    }

    pub(crate) fn open_member_menu(
        &mut self,
        user: &UserId,
        space: Option<&SpaceId>,
        anchor: Anchor,
    ) {
        let Some(key) = self.current_key().map(str::to_owned) else {
            return;
        };
        self.close_profiles();
        self.here_mut().member_menu.show(MemberTarget {
            key,
            user: *user,
            space: space.cloned(),
            anchor,
            over_profile: false,
        });
    }

    pub(crate) fn close_member_menu(&mut self) {
        self.here_mut().member_menu.close();
    }

    pub(crate) fn friends(&self) -> &Friends {
        &self.here().friends
    }

    pub(crate) fn close_overlays(&mut self) {
        self.close_profiles();
        self.here_mut().member_menu.close();
        self.here_mut().sidebar.close_menu();
        self.here_mut().space_sheet.close();
        self.here_mut().menus.close();
    }

    pub(crate) fn space_admin(&self) -> &SpaceAdmin {
        &self.here().space_admin
    }

    pub(crate) fn space_admin_mut(&mut self) -> &mut SpaceAdmin {
        &mut self.here_mut().space_admin
    }

    pub(crate) fn channel_admin(&self) -> &ChannelAdmin {
        &self.here().channel_admin
    }

    pub(crate) fn channel_admin_mut(&mut self) -> &mut ChannelAdmin {
        &mut self.here_mut().channel_admin
    }

    pub(crate) fn escape(&mut self) {
        if self.here_mut().manage.mfa().is_some() {
            self.cancel_mfa();
            return;
        }
        if self.here_mut().manage.prompt().is_some() {
            self.answer_prompt(false);
            return;
        }
        if self.here_mut().manage.alert().is_some() {
            self.here_mut().manage.dismiss_alert();
            return;
        }
        if self.here_mut().manage.dialog().is_some() {
            self.here_mut().manage.close();
            return;
        }
        if self.here_mut().menus.shown().is_some() {
            self.here_mut().menus.close();
            return;
        }
        if self.here_mut().member_menu.shown().is_some() {
            self.here_mut().member_menu.close();
            return;
        }
        if self.here_mut().channel_admin.is_open() {
            self.close_channel_admin();
            return;
        }
        if self.here_mut().space_admin.is_open() {
            self.close_space_admin();
            return;
        }
        if self.here_mut().settings.is_open() {
            self.close_settings();
            return;
        }
        if self.here_mut().space_sheet.is_open() {
            self.here_mut().space_sheet.close();
            return;
        }
        self.close_overlays();
    }

    pub(crate) fn stage(&self) -> Stage {
        if self.here().signing.is_open() {
            return Stage::SignIn;
        }
        if self.current().is_some() {
            return Stage::Desk;
        }
        match self.here().pending_account.is_some() {
            true => Stage::Connecting,
            false => Stage::SignIn,
        }
    }

    pub(crate) fn accounts(&self) -> &Accounts<SavedAccount> {
        &self.accounts
    }

    pub(crate) fn error_message(&self) -> Option<&str> {
        self.here()
            .error_message
            .as_deref()
            .or(self.trouble.as_deref())
    }

    pub(crate) fn connection_error(&self, key: &str) -> Option<&str> {
        self.connection_error.get(key).map(String::as_str)
    }

    pub(crate) fn pending_account(&self) -> Option<&SavedAccount> {
        self.here()
            .pending_account
            .as_deref()
            .and_then(|key| self.accounts.find(key))
    }

    pub(crate) fn current_key(&self) -> Option<&str> {
        self.here().current.as_deref()
    }

    pub(crate) fn current(&self) -> Option<&LinkedAccount> {
        let key = self.here().current.as_deref()?;
        self.linked(key)
    }

    pub(crate) fn linked(&self, key: &str) -> Option<&LinkedAccount> {
        self.joined.read();
        self.links.iter().find(|linked| linked.key() == key)
    }

    pub(crate) fn linked_mut(&mut self, key: &str) -> Option<&mut LinkedAccount> {
        self.links.iter_mut().find(|linked| linked.key() == key)
    }

    pub(crate) fn is_linked(&self, key: &str) -> bool {
        self.linked(key).is_some()
    }

    pub(crate) fn has_links(&self) -> bool {
        self.joined.read();
        !self.links.is_empty()
    }

    pub(crate) fn has_desk(&self) -> bool {
        self.has_links() || self.here().pending_account.is_some()
    }

    pub(crate) fn signing(&self) -> &Signing {
        &self.here().signing
    }

    pub(crate) fn sidebar(&self) -> &Sidebar {
        &self.here().sidebar
    }

    pub(crate) fn rail_place(&self) -> &Place {
        &self.here().rail_place
    }

    pub(crate) fn members_place(&self) -> &Place {
        &self.here().members_place
    }

    pub(crate) fn conversation(&self) -> &Conversation {
        &self.here().conversation
    }

    pub(crate) fn conversation_mut(&mut self) -> &mut Conversation {
        &mut self.here_mut().conversation
    }

    pub(crate) fn dismiss_trouble(&mut self) {
        self.here_mut().error_message.set(None);
        self.trouble.set(None);
    }
}

impl std::fmt::Debug for Chat {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Chat")
            .field("views", &self.views.len())
            .field("links", &self.links)
            .finish_non_exhaustive()
    }
}
