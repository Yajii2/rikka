use std::rc::Rc;

use rikka_app::prelude::*;
use rikka_ui::{Element, hash_of};
use rikka_widgets::row;

use crate::wine::{Page, Wine};

const SIDEBAR: f32 = 240.0;
const DESTINATION: f32 = 40.0;
const HEADING: u64 = 1 << 32;
const PAGES: [Page; 3] = [Page::Bottles, Page::Runners, Page::System];

enum Entry {
    Page(Page),
    Heading,
    Bottle {
        id: String,
        name: String,
        running: bool,
    },
}

impl Wine {
    fn entries(&self) -> Vec<Entry> {
        let mut entries: Vec<Entry> = PAGES.into_iter().map(Entry::Page).collect();
        if !self.bottles.is_empty() {
            entries.push(Entry::Heading);
            entries.extend(self.bottles.iter().map(|bottle| Entry::Bottle {
                id: bottle.id.clone(),
                name: bottle.config.name.clone(),
                running: !self.runs_of(&bottle.id).is_empty(),
            }));
        }
        entries
    }

    fn pick_entry(&mut self, at: usize) {
        match self.entries().into_iter().nth(at) {
            Some(Entry::Page(page)) => self.go(page),
            Some(Entry::Bottle { id, .. }) => self.open_bottle(id),
            Some(Entry::Heading) | None => {}
        }
    }
}

pub(crate) fn view(wine: &Wine) -> impl View {
    let current = match wine.page {
        Page::Bottle => Page::Bottles,
        page => page,
    };
    let opened = match wine.page {
        Page::Bottle => wine.selected.as_deref(),
        _ => None,
    };
    let entries: Rc<[Entry]> = wine.entries().into();
    let selected = entries
        .iter()
        .position(|entry| matches!(entry, Entry::Bottle { id, .. } if Some(id.as_str()) == opened))
        .or_else(|| {
            entries
                .iter()
                .position(|entry| matches!(entry, Entry::Page(page) if *page == current))
        });
    let named = Rc::clone(&entries);
    let reached = Rc::clone(&entries);
    container(
        lazy_column(entries.len(), move |slot| match &entries[slot.index] {
            Entry::Page(page) => destination(*page, current),
            Entry::Heading => heading(),
            Entry::Bottle { name, running, .. } => bottle_line(name, *running),
        })
        .gap(Space::HAIR)
        .selected(selected)
        .lit(true)
        .named(move |at| match &named[at] {
            Entry::Page(page) => *page as u64,
            Entry::Heading => HEADING,
            Entry::Bottle { id, .. } => hash_of(id),
        })
        .reachable(move |at| !matches!(reached[at], Entry::Heading))
        .activates_on_press(true)
        .on_activate(|wine: &mut Wine, at: usize| wine.pick_entry(at))
        .fill(),
    )
    .padding(Inset::all(Space::NORMAL))
    .width(SIDEBAR)
    .fill_height()
    .background(palette().surface)
}

fn title(page: Page) -> Label {
    match page {
        Page::Bottles | Page::Bottle => tr!("wine.nav.bottles"),
        Page::Runners => tr!("wine.nav.runners"),
        Page::System => tr!("wine.nav.system"),
    }
}

fn symbol(page: Page) -> MaterialSymbol {
    match page {
        Page::Bottles | Page::Bottle => MaterialSymbol::WINE_BAR,
        Page::Runners => MaterialSymbol::DEPLOYED_CODE,
        Page::System => MaterialSymbol::MONITOR_HEART,
    }
}

fn heading() -> Element {
    text(tr!("wine.nav.your-bottles"))
        .caption()
        .muted()
        .semibold()
        .margin(Inset::edges(
            Space::LOOSE,
            Space::SNUG,
            Space::TIGHT,
            Space::SNUG,
        ))
        .any()
}

fn destination(page: Page, current: Page) -> Element {
    let chosen = page == current;
    let tint = match chosen {
        true => palette().accent,
        false => palette().text,
    };
    let glyph = icon(symbol(page)).extent(Length::px(20.0)).color(tint);
    container(
        row! {
            match chosen {
                true => glyph.filled(),
                false => glyph,
            };
            text(title(page)).label().medium().color(tint).no_wrap();
        }
        .gap(Space::NORMAL)
        .align_items(Align::Center),
    )
    .padding(Inset::xy(Space::NORMAL, Space::SNUG))
    .radius(Corner::Panel)
    .height(DESTINATION)
    .fill_width()
    .any()
}

fn bottle_line(name: &str, running: bool) -> Element {
    container(
        row! {
            icon(MaterialSymbol::WINE_BAR).extent(Length::px(18.0)).color(palette().text_muted);
            text(name.to_owned()).label().no_wrap().grow(1.0).min_width(0.0);
            if running {
                container(spacer())
                    .background(palette().success)
                    .radius(4.0)
                    .size(Length::px(8.0), Length::px(8.0));
            }
        }
        .gap(Space::SNUG)
        .align_items(Align::Center),
    )
    .padding(Inset::xy(Space::NORMAL, Space::TIGHT))
    .radius(Corner::Item)
    .fill_width()
    .any()
}
