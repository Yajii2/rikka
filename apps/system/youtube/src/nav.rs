use youtube_api::{ChannelId, PlaylistId, VideoId};

use crate::feeds::Topic;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Place {
    Home,
    Explore(Topic),
    Shorts,
    Subscriptions,
    History,
    Playlists,
    Downloads,
    Settings,
    Search {
        query: String,
        filter: Option<String>,
    },
    Watch {
        video: VideoId,
        playlist: Option<PlaylistId>,
    },
    Channel {
        id: ChannelId,
        tab: Option<String>,
    },
    Playlist(PlaylistId),
}

impl Place {
    pub(crate) fn root(&self) -> usize {
        match self {
            Place::Home => 0,
            Place::Explore(topic) => 1 + *topic as usize,
            Place::Shorts => 10,
            Place::Subscriptions => 11,
            Place::History => 12,
            Place::Playlists => 13,
            Place::Downloads => 14,
            Place::Settings => 15,
            Place::Search { .. } => 16,
            Place::Watch { .. } | Place::Channel { .. } | Place::Playlist(_) => 17,
        }
    }

    pub(crate) fn is_watch(&self) -> bool {
        matches!(self, Place::Watch { .. })
    }
}

#[derive(Debug)]
pub(crate) struct Nav {
    trail: Vec<Place>,
    ahead: Vec<Place>,
}

impl Nav {
    pub(crate) fn new() -> Nav {
        Nav {
            trail: vec![Place::Home],
            ahead: Vec::new(),
        }
    }

    pub(crate) fn current(&self) -> &Place {
        self.trail.last().unwrap_or(&Place::Home)
    }

    pub(crate) fn origin(&self) -> &Place {
        self.trail.first().unwrap_or(&Place::Home)
    }

    pub(crate) fn position(&self) -> (usize, usize) {
        (self.origin().root(), self.trail.len())
    }

    pub(crate) fn places(&self) -> impl Iterator<Item = &Place> {
        self.trail.iter().chain(&self.ahead)
    }

    pub(crate) fn can_go_back(&self) -> bool {
        self.trail.len() > 1
    }

    pub(crate) fn can_go_forward(&self) -> bool {
        !self.ahead.is_empty()
    }

    pub(crate) fn go(&mut self, place: Place) {
        if self.current() == &place {
            return;
        }
        if let (Some(Place::Watch { .. }), Place::Watch { .. }) = (self.trail.last(), &place) {
            self.trail.pop();
        }
        self.trail.push(place);
        self.ahead.clear();
    }

    pub(crate) fn root(&mut self, place: Place) {
        self.trail = vec![place];
        self.ahead.clear();
    }

    pub(crate) fn back(&mut self) {
        if self.trail.len() > 1
            && let Some(left) = self.trail.pop()
        {
            self.ahead.push(left);
        }
    }

    pub(crate) fn forward(&mut self) {
        if let Some(place) = self.ahead.pop() {
            self.trail.push(place);
        }
    }
}
