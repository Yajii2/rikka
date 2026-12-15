use std::cell::RefCell;
use std::rc::Rc;

use rikka_types::{Point, Rect, WindowIdentifier};

use crate::text::Label;

thread_local! {
    static IDENTIFIER: RefCell<Option<Rc<WindowIdentifier>>> = const { RefCell::new(None) };
}

#[must_use]
pub fn window_identifier() -> Option<WindowIdentifier> {
    IDENTIFIER.with_borrow(|identifier| identifier.as_deref().cloned())
}

pub(crate) struct Identified(Option<Rc<WindowIdentifier>>);

pub(crate) fn identified(identifier: Option<Rc<WindowIdentifier>>) -> Identified {
    Identified(IDENTIFIER.with_borrow_mut(|current| std::mem::replace(current, identifier)))
}

impl Drop for Identified {
    fn drop(&mut self) {
        let outer = self.0.take();
        IDENTIFIER.with_borrow_mut(|current| *current = outer);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum WindowRequest {
    Move,
    Minimize,
    ToggleMaximize,
    AskToClose,
    Close,
    ShowMenu(Point),
    Fullscreen(bool),
    ToggleFullscreen,
    Activate(String),
    Raise(WindowRef),
    Claim(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowPart {
    Caption,
    Minimize,
    Maximize,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowRef(u64);

impl WindowRef {
    #[must_use]
    pub fn new(raw: u64) -> WindowRef {
        WindowRef(raw)
    }

    #[must_use]
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupTab {
    pub id: u32,
    pub title: String,
    pub icon: Option<char>,
    pub closable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OfferedTabs {
    pub(crate) tabs: Vec<GroupTab>,
    pub(crate) selected: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GroupOffer {
    pub well: Option<Rect>,
    pub tabs: Vec<GroupTab>,
    pub selected: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupEvent {
    Activate(u32),
    Close(u32),
    Move { id: u32, index: usize },
    Split { id: u32, token: String },
    NewTab,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Grouping {
    #[default]
    Alone,
    Tab,
    Pane {
        carries_buttons: bool,
    },
}

impl Grouping {
    #[must_use]
    pub fn is_grouped(self) -> bool {
        self != Self::Alone
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowChrome {
    pub title: Label,
    pub focused: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    pub resizable: bool,
    pub grouping: Grouping,
}

impl WindowChrome {
    pub fn new(title: impl Into<Label>) -> Self {
        Self {
            title: title.into(),
            focused: true,
            maximized: false,
            fullscreen: false,
            resizable: true,
            grouping: Grouping::Alone,
        }
    }

    pub fn grouping(mut self, grouping: Grouping) -> Self {
        self.grouping = grouping;
        self
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn maximized(mut self, maximized: bool) -> Self {
        self.maximized = maximized;
        self
    }

    pub fn fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }
}

impl Default for WindowChrome {
    fn default() -> Self {
        Self::new("")
    }
}
