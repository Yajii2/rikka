use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rikka_app::WindowShape;
use rikka_app::prelude::*;
use rikka_innertube::{Innertube, Locale};
use youtube_api::{
    ChannelId, Continuation, Form, OwnedChannel, PlaylistId, Rating, Target, Video, VideoId, Watch,
    YouTube,
};
use youtube_library::Library;
use youtube_preferences::Preferences;
use youtube_sponsorblock::SponsorBlock;

use crate::account::{Account, Session};
use crate::comments::Discussion;
use crate::downloads::Downloads;
use crate::feeds::{FeedKey, Feeds, Head, Loaded, Topic};
use crate::nav::{Nav, Place};
use crate::player::Player;
use crate::search::Search;
use crate::shorts::Shorts;

const PER_CHANNEL: usize = 3;
const SAVE_PAUSE: Duration = Duration::from_secs(2);

#[derive(Clone, Debug)]
pub(crate) struct Folders {
    pub(crate) state: PathBuf,
}

#[derive(Clone, Debug)]
pub(crate) enum Details {
    Loading,
    Ready(Arc<Watch>),
    Failed(String),
}

#[derive(State)]
pub(crate) struct Tube {
    pub(crate) sender: Sender<Tube>,
    pub(crate) folders: Folders,
    pub(crate) youtube: YouTube,
    pub(crate) sponsorblock: SponsorBlock,
    pub(crate) session: Session,
    pub(crate) nav: Nav,
    pub(crate) feeds: Feeds,
    pub(crate) search: Search,
    pub(crate) player: Option<Player>,
    pub(crate) details: HashMap<VideoId, Details>,
    pub(crate) ratings: HashMap<VideoId, Rating>,
    pub(crate) subscribed: HashMap<ChannelId, bool>,
    pub(crate) discussion: Option<Discussion>,
    pub(crate) shorts: Shorts,
    pub(crate) downloads: Downloads,
    pub(crate) library: Library,
    pub(crate) preferences: Preferences,
    pub(crate) sidebar_open: bool,
    pub(crate) drawer_open: bool,
    pub(crate) description_open: bool,
    pub(crate) fullscreen: bool,
    pub(crate) controls: bool,
    pub(crate) notice: Option<String>,
    pub(crate) size: Size,
}

impl Tube {
    pub(crate) fn new(
        sender: Sender<Tube>,
        folders: Folders,
        library: Library,
        preferences: Preferences,
    ) -> Tube {
        Tube {
            youtube: guest(),
            sponsorblock: SponsorBlock::new(),
            session: Session::Connecting,
            nav: Nav::new(),
            feeds: Feeds::default(),
            search: Search::new(),
            player: None,
            details: HashMap::new(),
            ratings: HashMap::new(),
            subscribed: HashMap::new(),
            discussion: None,
            shorts: Shorts::default(),
            downloads: Downloads::default(),
            library,
            preferences,
            sidebar_open: true,
            drawer_open: false,
            description_open: false,
            fullscreen: false,
            controls: true,
            notice: None,
            size: Size::new(crate::WIDTH, crate::HEIGHT),
            sender,
            folders,
        }
    }

    pub(crate) fn start(&mut self) {
        self.resume_account();
    }

    pub(crate) fn open_request(&mut self, request: &LaunchRequest) {
        for uri in request.uris() {
            self.open_link(&uri.to_string());
        }
    }

    pub(crate) fn shaped(&mut self, shape: WindowShape) {
        let changed = self.size != shape.size || self.fullscreen != shape.fullscreen;
        self.size = shape.size;
        self.fullscreen = shape.fullscreen;
        if !changed {
            skip_view();
        }
    }

    pub(crate) fn closing(&mut self) {
        self.remember_position();
        if let Some(mut player) = self.player.take() {
            player.finish();
        }
        self.write_library();
        request_window(WindowRequest::Close);
    }

    pub(crate) fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    pub(crate) fn locale() -> Locale {
        let system = Locale::system();
        let interface = rikka_i18n::current_locale();
        let language = match (interface.language(), interface.script()) {
            ("" | "und", _) => system.language,
            ("zh", Some("Hant")) => "zh-TW".to_owned(),
            ("zh", _) => "zh-CN".to_owned(),
            (language, _) => language.to_owned(),
        };
        Locale {
            language,
            region: system.region,
        }
    }

    pub(crate) fn signed_in(
        &mut self,
        tube: Arc<Innertube>,
        account: Account,
        roster: Vec<OwnedChannel>,
    ) {
        self.youtube = YouTube::new(tube);
        self.session = Session::SignedIn {
            account,
            subscriptions: Vec::new(),
            roster,
            switching: false,
        };
        self.feeds.forget_signed();
        self.ratings.clear();
        self.subscribed.clear();
        self.details.clear();
        self.arrive();
    }

    pub(crate) fn signed_out(&mut self) {
        self.youtube = guest();
        self.session = Session::Guest;
        self.feeds.forget_signed();
        self.details.clear();
        if matches!(
            self.nav.current(),
            Place::Subscriptions | Place::Playlists | Place::History
        ) {
            self.nav.root(Place::Home);
        }
        self.arrive();
    }

    pub(crate) fn is_signed_in(&self) -> bool {
        matches!(self.session, Session::SignedIn { .. })
    }

    pub(crate) fn go(&mut self, place: Place) {
        self.leave_shorts_for(&place);
        self.nav.go(place);
        self.arrive();
    }

    pub(crate) fn root(&mut self, place: Place) {
        self.leave_shorts_for(&place);
        if self.nav.current() == &place {
            self.drawer_open = false;
            self.refresh();
            return;
        }
        self.nav.root(place);
        self.arrive();
    }

    pub(crate) fn back(&mut self) {
        self.nav.back();
        self.leave_shorts_for(&self.nav.current().clone());
        self.arrive();
    }

    pub(crate) fn forward(&mut self) {
        self.nav.forward();
        self.leave_shorts_for(&self.nav.current().clone());
        self.arrive();
    }

    fn leave_shorts_for(&mut self, place: &Place) {
        if place != &Place::Shorts
            && self
                .player
                .as_ref()
                .is_some_and(|player| player.video.is_short())
        {
            self.stop_player();
        }
        if place != &Place::Shorts {
            self.shorts.leave();
        }
    }

    pub(crate) fn refresh(&mut self) {
        if let Some(key) = self.feed_key(self.nav.current()) {
            self.feeds.forget(&key);
        }
        self.arrive();
    }

    pub(crate) fn feed_key(&self, place: &Place) -> Option<FeedKey> {
        Some(match place {
            Place::Home if self.is_signed_in() => FeedKey::Home,
            Place::Home if !self.library.seeds().is_empty() && self.preferences.history() => {
                FeedKey::ForYou
            }
            Place::Home => FeedKey::Explore(Topic::Music),
            Place::Explore(topic) => FeedKey::Explore(*topic),
            Place::Subscriptions if self.is_signed_in() => FeedKey::Subscriptions,
            Place::History if self.is_signed_in() => FeedKey::History,
            Place::Playlists if self.is_signed_in() => FeedKey::Playlists,
            Place::Search { query, filter } => FeedKey::Search {
                query: query.clone(),
                filter: filter.clone(),
            },
            Place::Channel { id, tab } => FeedKey::Channel {
                id: id.clone(),
                tab: tab.clone(),
            },
            Place::Playlist(id) => FeedKey::Playlist(id.clone()),
            Place::Watch { video, .. } => FeedKey::Related(video.clone()),
            Place::Subscriptions
            | Place::History
            | Place::Playlists
            | Place::Shorts
            | Place::Downloads
            | Place::Settings => return None,
        })
    }

    pub(crate) fn arrive(&mut self) {
        self.description_open = false;
        self.drawer_open = false;
        self.prune();
        let place = self.nav.current().clone();
        if let Some(key) = self.feed_key(&place) {
            self.open_feed(key);
        }
        match place {
            Place::Shorts => self.open_shorts(),
            Place::Watch { video, playlist } => self.open_watch(video, playlist),
            _ => {}
        }
    }

    pub(crate) fn open_feed(&mut self, key: FeedKey) {
        if !self.feeds.begin(&key) {
            return;
        }
        let youtube = self.youtube.clone();
        let seeds = self.library.seeds();
        let landing = key.clone();
        spawn_keyed(
            ("youtube-feed", key.clone()),
            crate::feeds::load(youtube, key, seeds),
            move |tube: &mut Tube, loaded: youtube_api::Result<Loaded>| {
                tube.feed_landed(&landing, loaded)
            },
        );
    }

    fn feed_landed(&mut self, key: &FeedKey, loaded: youtube_api::Result<Loaded>) {
        match loaded {
            Ok(Loaded::Page(head, page)) => self.feeds.landed(key, *head, page),
            Ok(Loaded::Related(lists)) => {
                let videos = youtube_library::interleave(lists, &self.library, PER_CHANNEL);
                let page = youtube_api::Page {
                    entries: videos
                        .into_iter()
                        .map(|video| youtube_api::Entry::Item(youtube_api::Item::Video(video)))
                        .collect(),
                    continuation: None,
                };
                self.feeds.landed(key, Head::Plain, page);
            }
            Err(error) => {
                tracing::warn!("failed to load {key:?}: {error}");
                self.feeds.failed(key, error.to_string());
            }
        }
    }

    pub(crate) fn grow(&mut self, key: &FeedKey) {
        if !self.start_growing(key) {
            skip_view();
        }
    }

    pub(crate) fn approach_watch_end(&mut self, related: &FeedKey) {
        let comments = self.start_more_comments();
        let grown = self.start_growing(related);
        if !comments && !grown {
            skip_view();
        }
    }

    fn start_growing(&mut self, key: &FeedKey) -> bool {
        let Some(continuation) = self.feeds.grow(key) else {
            return false;
        };
        let youtube = self.youtube.clone();
        let landing = key.clone();
        spawn_keyed(
            ("youtube-feed-more", key.clone()),
            async move { youtube.more(&continuation).await },
            move |tube: &mut Tube, page: youtube_api::Result<youtube_api::Page>| match page {
                Ok(page) => tube.feeds.grew(&landing, page),
                Err(error) => {
                    tracing::warn!("failed to load more of {landing:?}: {error}");
                    tube.feeds.failed(&landing, error.to_string());
                }
            },
        );
        true
    }

    pub(crate) fn watch(&mut self, video: &Video, playlist: Option<PlaylistId>) {
        if video.is_short() {
            self.shorts.seed(video.clone());
            self.go(Place::Shorts);
            return;
        }
        self.details
            .entry(video.id.clone())
            .or_insert(Details::Loading);
        self.start_player(video.clone());
        self.go(Place::Watch {
            video: video.id.clone(),
            playlist,
        });
    }

    pub(crate) fn watch_id(&mut self, id: VideoId, at: Option<Duration>) {
        if self
            .player
            .as_ref()
            .is_some_and(|player| player.video.id == id)
        {
            if let (Some(at), Some(player)) = (at, self.player.as_mut()) {
                player.seek(at);
            }
            self.go(Place::Watch {
                video: id,
                playlist: None,
            });
            return;
        }
        let video = Video::bare(id, Form::Regular);
        self.watch(&video, None);
        if let (Some(at), Some(player)) = (at, self.player.as_mut()) {
            player.seek(at);
        }
    }

    fn open_watch(&mut self, video: VideoId, playlist: Option<PlaylistId>) {
        if self
            .player
            .as_ref()
            .is_none_or(|player| player.video.id != video)
        {
            let bare = Video::bare(video.clone(), Form::Regular);
            self.start_player(bare);
        }
        self.load_details(&video, playlist);
        self.open_discussion(&video);
    }

    pub(crate) fn load_details(&mut self, video: &VideoId, playlist: Option<PlaylistId>) {
        if matches!(self.details.get(video), Some(Details::Ready(_))) {
            return;
        }
        self.details.insert(video.clone(), Details::Loading);
        let youtube = self.youtube.clone();
        let id = video.clone();
        spawn_keyed(
            ("youtube-details", video.clone()),
            async move { youtube.watch(&id, playlist.as_ref()).await },
            {
                let video = video.clone();
                move |tube: &mut Tube, watch: youtube_api::Result<Watch>| {
                    tube.details_landed(&video, watch)
                }
            },
        );
    }

    fn details_landed(&mut self, video: &VideoId, watch: youtube_api::Result<Watch>) {
        match watch {
            Ok(watch) => {
                if let Some(player) = self
                    .player
                    .as_mut()
                    .filter(|player| &player.video.id == video)
                {
                    player.adopt(&watch);
                }
                let key = FeedKey::Related(video.clone());
                if self
                    .feeds
                    .get(&key)
                    .is_none_or(|listing| listing.entries.is_empty())
                {
                    self.feeds.landed(&key, Head::Plain, watch.related.clone());
                }
                if let Some(discussion) = self
                    .discussion
                    .as_mut()
                    .filter(|discussion| &discussion.video == video)
                    && discussion.needs_start()
                    && let Some(start) = watch.comments.clone()
                {
                    discussion.begin(watch.comment_count.clone());
                    self.load_comments(video.clone(), start, None);
                }
                self.details
                    .insert(video.clone(), Details::Ready(Arc::new(watch)));
            }
            Err(error) => {
                tracing::warn!("failed to load details of {video}: {error}");
                self.details
                    .insert(video.clone(), Details::Failed(error.to_string()));
            }
        }
    }

    pub(crate) fn watch_of(&self, video: &VideoId) -> Option<&Arc<Watch>> {
        match self.details.get(video) {
            Some(Details::Ready(watch)) => Some(watch),
            _ => None,
        }
    }

    pub(crate) fn start_player(&mut self, video: Video) {
        if self
            .player
            .as_ref()
            .is_some_and(|player| player.video.id == video.id)
        {
            return;
        }
        self.stop_player();
        let resume = match video.is_short() || !self.preferences.history() {
            true => None,
            false => self.library.resume_at(&video.id),
        };
        let mut player = Player::new(video, resume, &self.preferences);
        player.resolve(&self.youtube);
        if self.preferences.sponsorblock() && !player.video.is_short() {
            player.fetch_segments(&self.sponsorblock);
        }
        if self.is_signed_in() {
            player.track(&self.youtube);
        }
        self.player = Some(player);
        Player::start_ticking();
    }

    pub(crate) fn stop_player(&mut self) {
        self.remember_position();
        if let Some(mut player) = self.player.take() {
            player.finish();
        }
        Player::stop_ticking();
        self.save_library();
    }

    fn remember_position(&mut self) {
        let Some(player) = &self.player else {
            return;
        };
        if !self.preferences.history() || player.video.is_short() {
            return;
        }
        let mut video = player.video.clone();
        if let Some(watch) = self.watch_of(&video.id) {
            if video.title.is_empty() {
                video.title = watch.title.clone();
            }
            if video.channel.is_none() {
                video.channel = watch.owner.as_ref().map(|owner| owner.channel.clone());
            }
        }
        if video.length.is_none() {
            video.length = player.duration();
        }
        if video.title.is_empty() {
            return;
        }
        self.library.watched(&video, player.position());
    }

    pub(crate) fn save_library(&mut self) {
        after_keyed("youtube-save-library", SAVE_PAUSE, |tube: &mut Tube| {
            tube.write_library();
            skip_view();
        });
    }

    fn write_library(&self) {
        if let Err(error) = self.library.save() {
            tracing::warn!("failed to save the YouTube library: {error}");
        }
    }

    pub(crate) fn prune(&mut self) {
        let places: Vec<&Place> = self.nav.places().collect();
        let feeds: HashSet<FeedKey> = places
            .iter()
            .filter_map(|place| self.feed_key(place))
            .collect();
        let mut videos: HashSet<VideoId> = places
            .iter()
            .filter_map(|place| match place {
                Place::Watch { video, .. } => Some(video.clone()),
                _ => None,
            })
            .collect();
        videos.extend(self.player.as_ref().map(|player| player.video.id.clone()));
        videos.extend(self.shorts.nearby());
        self.feeds.keep(|key| match key {
            FeedKey::Related(video) => videos.contains(video) || feeds.contains(key),
            FeedKey::Search { .. } | FeedKey::Channel { .. } | FeedKey::Playlist(_) => {
                feeds.contains(key)
            }
            _ => true,
        });
        self.details.retain(|video, _| videos.contains(video));
    }

    pub(crate) fn tick(&mut self) {
        let Some(player) = self.player.as_mut() else {
            skip_view();
            return;
        };
        let changed = player.tick(&self.preferences, &self.sponsorblock);
        if player.should_remember() {
            self.remember_position();
        }
        if !changed {
            skip_view();
        }
    }

    pub(crate) fn ended(&mut self) {
        let Some(player) = &self.player else {
            return;
        };
        if player.video.is_short() {
            return;
        }
        self.remember_position();
        if !self.preferences.autoplay() {
            return;
        }
        if let Some(next) = self.up_next() {
            self.watch(&next, self.queue_id());
        }
    }

    pub(crate) fn queue_id(&self) -> Option<PlaylistId> {
        match self.nav.current() {
            Place::Watch { playlist, .. } => playlist.clone(),
            _ => None,
        }
    }

    pub(crate) fn up_next(&self) -> Option<Video> {
        let player = self.player.as_ref()?;
        let watch = self.watch_of(&player.video.id)?;
        if let Some(queue) = &watch.queue {
            let at = queue
                .videos
                .iter()
                .position(|video| video.id == player.video.id)
                .or(queue.current)?;
            return queue.videos.get(at + 1).cloned();
        }
        let seen: HashSet<&VideoId> = self
            .library
            .history()
            .iter()
            .take(50)
            .map(|watched| &watched.video.id)
            .collect();
        let related: Vec<&Video> = watch
            .related
            .videos()
            .filter(|video| !video.is_short() && video.form != Form::Live)
            .collect();
        related
            .iter()
            .find(|video| !seen.contains(&video.id))
            .or(related.first())
            .map(|video| (*video).clone())
    }

    pub(crate) fn rating_of(&self, video: &VideoId) -> Rating {
        self.ratings
            .get(video)
            .copied()
            .or_else(|| self.watch_of(video).map(|watch| watch.rating))
            .unwrap_or_default()
    }

    pub(crate) fn rate(&mut self, video: VideoId, wanted: Rating) {
        if !self.is_signed_in() {
            self.ask_sign_in();
            return;
        }
        let rating = match self.rating_of(&video) == wanted {
            true => Rating::Indifferent,
            false => wanted,
        };
        let previous = self.rating_of(&video);
        self.ratings.insert(video.clone(), rating);
        let youtube = self.youtube.clone();
        let id = video.clone();
        spawn(
            async move { youtube.rate(&id, rating).await },
            move |tube: &mut Tube, rated: youtube_api::Result<()>| {
                if let Err(error) = rated {
                    tube.ratings.insert(video.clone(), previous);
                    tube.notify(
                        tr!(
                            "youtube.notice.rating-failed",
                            reason = error.to_string().as_str()
                        )
                        .to_string(),
                    );
                }
            },
        );
    }

    pub(crate) fn subscribed_to(&self, channel: &ChannelId, known: Option<bool>) -> bool {
        self.subscribed
            .get(channel)
            .copied()
            .or(known)
            .unwrap_or(false)
    }

    pub(crate) fn subscribe(&mut self, channel: ChannelId, subscribed: bool) {
        if !self.is_signed_in() {
            self.ask_sign_in();
            return;
        }
        self.subscribed.insert(channel.clone(), subscribed);
        self.feeds.forget(&FeedKey::Subscriptions);
        let youtube = self.youtube.clone();
        let id = channel.clone();
        spawn(
            async move { youtube.subscribe(&id, subscribed).await },
            move |tube: &mut Tube, done: youtube_api::Result<()>| {
                if let Err(error) = done {
                    tube.subscribed.insert(channel.clone(), !subscribed);
                    tube.notify(
                        tr!(
                            "youtube.notice.subscribe-failed",
                            reason = error.to_string().as_str()
                        )
                        .to_string(),
                    );
                    return;
                }
                tube.reload_subscriptions();
            },
        );
    }

    pub(crate) fn notify(&mut self, notice: String) {
        self.notice = Some(notice);
        after_keyed(
            "youtube-notice",
            Duration::from_secs(5),
            |tube: &mut Tube| {
                tube.notice = None;
            },
        );
    }

    pub(crate) fn dismiss_notice(&mut self) {
        self.notice = None;
    }

    pub(crate) fn ask_sign_in(&mut self) {
        self.notify(tr!("youtube.notice.sign-in").to_string());
    }

    pub(crate) fn copy_link(&mut self, url: String) {
        rikka_ui::clipboard::set_text(&url);
        self.notify(tr!("youtube.notice.copied").to_string());
    }

    pub(crate) fn follow(&mut self, target: &Target) {
        match target {
            Target::Url(url) => match youtube_link(url) {
                Some(place) => self.follow_place(place),
                None => {
                    if let Err(error) = rikka_open::open(url) {
                        tracing::warn!("failed to open {url}: {error}");
                    }
                    skip_view();
                }
            },
            Target::Video { id, at } => self.watch_id(id.clone(), *at),
            Target::Channel(id) => self.go(Place::Channel {
                id: id.clone(),
                tab: None,
            }),
            Target::Playlist(id) => self.go(Place::Playlist(id.clone())),
            Target::Search(query) => self.search_for(query.clone(), None),
        }
    }

    fn follow_place(&mut self, link: Link) {
        match link {
            Link::Video(id, at) => self.watch_id(id, at),
            Link::Short(id) => {
                self.shorts.seed(Video::bare(id, Form::Short));
                self.go(Place::Shorts);
            }
            Link::Channel(id) => self.go(Place::Channel { id, tab: None }),
            Link::Playlist(id) => self.go(Place::Playlist(id)),
        }
    }

    pub(crate) fn open_link(&mut self, url: &str) {
        match youtube_link(url) {
            Some(link) => self.follow_place(link),
            None => tracing::warn!("not a YouTube link: {url}"),
        }
    }

    pub(crate) fn search_for(&mut self, query: String, filter: Option<String>) {
        let query = query.trim().to_owned();
        if query.is_empty() {
            return;
        }
        if self.preferences.history() {
            self.library.searched(&query);
            self.save_library();
        }
        self.search.settle(&query);
        self.go(Place::Search { query, filter });
    }

    pub(crate) fn comments_more(&mut self) {
        if !self.start_more_comments() {
            skip_view();
        }
    }

    fn start_more_comments(&mut self) -> bool {
        let Some(discussion) = self.discussion.as_mut() else {
            return false;
        };
        let Some(continuation) = discussion.grow() else {
            return false;
        };
        let video = discussion.video.clone();
        self.load_comments(video, continuation, None);
        true
    }

    pub(crate) fn load_comments(
        &mut self,
        video: VideoId,
        continuation: Continuation,
        thread: Option<String>,
    ) {
        let youtube = self.youtube.clone();
        spawn_keyed(
            ("youtube-comments", video.clone(), thread.clone()),
            async move { youtube.comments(&continuation).await },
            move |tube: &mut Tube, comments: youtube_api::Result<youtube_api::Comments>| {
                if let Some(discussion) = tube
                    .discussion
                    .as_mut()
                    .filter(|discussion| discussion.video == video)
                {
                    discussion.landed(thread.as_deref(), comments);
                }
            },
        );
    }

    pub(crate) fn open_discussion(&mut self, video: &VideoId) {
        if self
            .discussion
            .as_ref()
            .is_some_and(|discussion| &discussion.video == video)
        {
            return;
        }
        let mut discussion = Discussion::new(video.clone());
        let start = self
            .watch_of(video)
            .and_then(|watch| Some((watch.comments.clone()?, watch.comment_count.clone())));
        if let Some((start, count)) = start {
            discussion.begin(count);
            self.discussion = Some(discussion);
            self.load_comments(video.clone(), start, None);
            return;
        }
        self.discussion = Some(discussion);
    }

    pub(crate) fn sort_comments(&mut self, index: usize) {
        let Some(discussion) = self.discussion.as_mut() else {
            return;
        };
        let Some(start) = discussion.sort(index) else {
            return;
        };
        let video = discussion.video.clone();
        self.load_comments(video, start, None);
    }

    pub(crate) fn toggle_replies(&mut self, thread: String) {
        let Some(discussion) = self.discussion.as_mut() else {
            return;
        };
        if let Some(continuation) = discussion.toggle(&thread) {
            let video = discussion.video.clone();
            self.load_comments(video, continuation, Some(thread));
        }
    }

    pub(crate) fn more_replies(&mut self, thread: String) {
        let Some(discussion) = self.discussion.as_mut() else {
            return;
        };
        if let Some(continuation) = discussion.grow_replies(&thread) {
            let video = discussion.video.clone();
            self.load_comments(video, continuation, Some(thread));
        }
    }
}

fn guest() -> YouTube {
    YouTube::new(Arc::new(Innertube::new(Tube::locale(), None)))
}

pub(crate) enum Link {
    Video(VideoId, Option<Duration>),
    Short(VideoId),
    Channel(ChannelId),
    Playlist(PlaylistId),
}

pub(crate) fn youtube_link(text: &str) -> Option<Link> {
    let url = rikka_net::Url::parse(text.trim()).ok()?;
    let host = url
        .host_str()?
        .trim_start_matches("www.")
        .trim_start_matches("m.");
    let query = |key: &str| {
        url.query_pairs()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.into_owned())
    };
    let at = query("t")
        .and_then(|time| time.trim_end_matches('s').parse::<u64>().ok())
        .map(Duration::from_secs);
    let mut path = url.path_segments()?.filter(|segment| !segment.is_empty());
    match host {
        "youtu.be" => Some(Link::Video(VideoId::new(path.next()?), at)),
        "youtube.com" | "music.youtube.com" => match path.next()? {
            "watch" => Some(Link::Video(VideoId::new(query("v")?), at)),
            "shorts" => Some(Link::Short(VideoId::new(path.next()?))),
            "live" | "embed" => Some(Link::Video(VideoId::new(path.next()?), at)),
            "playlist" => Some(Link::Playlist(PlaylistId::new(query("list")?))),
            "channel" => Some(Link::Channel(ChannelId::new(path.next()?))),
            _ => None,
        },
        _ => None,
    }
}
