use std::rc::Rc;

use rikka_app::prelude::*;
use rikka_widgets::column;
use social_kit::{Connection, Presence, Service};

use crate::social::{RAIL, Shown, Social};

const ITEM: f32 = 52.0;
const FACE: f32 = 36.0;
const GLYPH: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Inbox,
    Alerts,
    Saved,
}

const PLACES: [Place; 3] = [Place::Inbox, Place::Alerts, Place::Saved];

impl Place {
    fn symbol(self) -> MaterialSymbol {
        match self {
            Place::Inbox => MaterialSymbol::INBOX,
            Place::Alerts => MaterialSymbol::NOTIFICATIONS,
            Place::Saved => MaterialSymbol::BOOKMARKS,
        }
    }

    fn label(self) -> Label {
        match self {
            Place::Inbox => tr!("social.places.inbox"),
            Place::Alerts => tr!("social.places.alerts"),
            Place::Saved => tr!("social.places.saved"),
        }
    }

    fn shown(self) -> Shown {
        match self {
            Place::Inbox => Shown::Inbox(None),
            Place::Alerts => Shown::Alerts,
            Place::Saved => Shown::Saved,
        }
    }

    fn holds(self, shown: &Shown) -> bool {
        matches!(
            (self, shown),
            (Place::Inbox, Shown::Inbox(_))
                | (Place::Alerts, Shown::Alerts)
                | (Place::Saved, Shown::Saved)
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Seat {
    service: &'static Service,
    presence: Presence,
}

fn seats(social: &Social) -> Vec<Seat> {
    social
        .services
        .iter()
        .flat_map(|surface| {
            let service = surface.service();
            surface
                .presences()
                .into_iter()
                .map(move |presence| Seat { service, presence })
        })
        .collect()
}

pub(crate) fn view(social: &Social) -> Element {
    let shown = social.shown(social.focus());
    let counts = [social.unread_threads(), social.unseen_alerts(), 0];
    let places = lazy_column(PLACES.len(), move |slot| {
        let place = PLACES[slot.index];
        tile(
            icon(place.symbol())
                .extent(Length::px(GLYPH))
                .color(palette().text)
                .any(),
            counts[slot.index],
            true,
        )
        .tooltip(Tooltip::new(place.label()).side(TooltipSide::After))
    })
    .uniform(Length::px(ITEM))
    .selected(PLACES.iter().position(|place| place.holds(&shown)))
    .lit(true)
    .on_select(|social: &mut Social, index: usize| {
        if let Some(place) = PLACES.get(index) {
            social.show_place(place.shown());
        }
    })
    .height(ITEM * PLACES.len() as f32)
    .fill_width();
    let seats = Rc::new(seats(social));
    let chosen = seat_shown(social, &seats, &shown);
    let listed = Rc::clone(&seats);
    let accounts = lazy_column(seats.len(), move |slot| seat_tile(&listed[slot.index]))
        .uniform(Length::px(ITEM))
        .selected(chosen)
        .lit(true)
        .named({
            let named = Rc::clone(&seats);
            move |index| {
                named.get(index).map_or(0, |seat| {
                    rikka_ui::hash_of((seat.service.slug, &seat.presence.account))
                })
            }
        })
        .on_select(move |social: &mut Social, index: usize| {
            if let Some(seat) = seats.get(index) {
                social.open_account(seat.service.slug, seat.presence.account.clone(), false);
            }
        })
        .grow(1.0)
        .fill_width();
    column! {
        places;
        divider();
        workspaces(social);
        divider();
        accounts;
        add_account(social);
        quiet(social);
    }
    .gap(Space::TIGHT)
    .align_items(Align::Center)
    .padding(Inset::xy(Space::TIGHT, Space::SNUG))
    .width(RAIL)
    .fill_height()
    .background(palette().background)
    .any()
}

fn seat_shown(social: &Social, seats: &[Seat], shown: &Shown) -> Option<usize> {
    let Shown::Service { service, view } = shown else {
        return None;
    };
    let account = social
        .surface(service)
        .and_then(|surface| surface.address(*view))
        .and_then(|address| address.account);
    seats.iter().position(|seat| {
        seat.service.slug == *service
            && (seat.presence.account == account || seat.presence.account.is_none())
    })
}

fn divider() -> Element {
    container(spacer())
        .background(palette().outline)
        .radius(1.0)
        .size(Length::px(32.0), Length::px(2.0))
        .any()
}

fn tile(face: Element, count: u32, lit: bool) -> Element {
    let marked = match count {
        0 => face,
        count => badged(face, count_badge(count)),
    };
    container(marked)
        .center()
        .opacity(if lit { 1.0 } else { 0.5 })
        .size(Length::FILL, Length::px(ITEM))
        .any()
}

fn seat_tile(seat: &Seat) -> Element {
    let presence = &seat.presence;
    let pictured = social_surface::pictures::marked_face(
        seat.service,
        presence.picture.as_deref(),
        &presence.name,
        FACE,
    );
    let count = match presence.connection {
        Connection::Failed => 0,
        Connection::Linked | Connection::Connecting => match presence.unread.mentions {
            0 => presence.unread.count,
            mentions => mentions,
        },
    };
    let service = seat.service.slug;
    let account = presence.account.clone();
    let beside = account.clone();
    let forgotten = account.clone();
    context_area(
        tile(
            pictured.any(),
            count,
            presence.connection == Connection::Linked,
        ),
        move || {
            let mut items = vec![
                menu_item(tr!("social.rail.open-beside"))
                    .icon(MaterialSymbol::VERTICAL_SPLIT)
                    .on_press({
                        let beside = beside.clone();
                        move |social: &mut Social| {
                            social.open_account(service, beside.clone(), true)
                        }
                    }),
            ];
            if let Some(account) = forgotten.clone() {
                items.push(menu_separator());
                items.push(
                    menu_item(tr!("social.rail.sign-out"))
                        .icon(MaterialSymbol::LOGOUT)
                        .on_press(move |social: &mut Social| {
                            social.forget_account(service, account.clone())
                        }),
                );
            }
            items
        },
    )
    .tooltip(
        Tooltip::new(format!("{} \u{b7} {}", presence.name, seat.service.name))
            .side(TooltipSide::After),
    )
    .any()
}

fn workspaces(social: &Social) -> Element {
    let named: Vec<String> = social.named.to_vec();
    column_of(
        named
            .into_iter()
            .map(|name| {
                let key = rikka_ui::hash_of(("social-layout", &name));
                let restored = name.clone();
                let forgotten = name.clone();
                let initial = name.chars().next().map(String::from).unwrap_or_default();
                context_area(
                    button(text(initial).label().bold())
                        .secondary()
                        .icon_only()
                        .on_press(move |social: &mut Social| social.restore_workspace(&restored)),
                    move || {
                        let forgotten = forgotten.clone();
                        vec![
                            menu_item(tr!("social.rail.forget-layout"))
                                .icon(MaterialSymbol::DELETE)
                                .on_press(move |social: &mut Social| {
                                    social.forget_workspace(&forgotten)
                                }),
                        ]
                    },
                )
                .tooltip(Tooltip::new(name).side(TooltipSide::After))
                .build()
                .keyed(key)
                .transition(pop())
            })
            .chain(std::iter::once(
                button(icon(MaterialSymbol::DASHBOARD_CUSTOMIZE).extent(Length::px(GLYPH)))
                    .ghost()
                    .icon_only()
                    .on_press(Social::ask_name)
                    .tooltip(Tooltip::new(tr!("social.rail.save-layout")).side(TooltipSide::After))
                    .build()
                    .keyed("social-save-layout"),
            ))
            .collect::<Vec<_>>(),
    )
    .gap(Space::TIGHT)
    .align_items(Align::Center)
    .any()
}

fn add_account(social: &Social) -> Element {
    let services: Vec<&'static Service> = social
        .services
        .iter()
        .map(|surface| surface.service())
        .collect();
    menu_button(
        icon(MaterialSymbol::PERSON_ADD).extent(Length::px(GLYPH)),
        move || {
            services
                .iter()
                .map(|service| {
                    let slug = service.slug;
                    menu_item(service.name)
                        .icon(social_surface::mark(service))
                        .on_press(move |social: &mut Social| social.sign_in(slug))
                })
                .collect()
        },
    )
    .ghost()
    .icon_only()
    .indicator(false)
    .tooltip(Tooltip::new(tr!("social.rail.add-account")).side(TooltipSide::After))
    .any()
}

fn quiet(social: &Social) -> Element {
    let quiet = *social.quiet;
    button(
        icon(match quiet {
            true => MaterialSymbol::DO_NOT_DISTURB_ON,
            false => MaterialSymbol::NOTIFICATIONS_ACTIVE,
        })
        .extent(Length::px(GLYPH)),
    )
    .ghost()
    .icon_only()
    .on_press(Social::toggle_quiet)
    .tooltip(
        Tooltip::new(match quiet {
            true => tr!("social.rail.quiet-off"),
            false => tr!("social.rail.quiet-on"),
        })
        .side(TooltipSide::After),
    )
    .any()
}
