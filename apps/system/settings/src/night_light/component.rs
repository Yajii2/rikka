use jiff::Timestamp;
use jiff::tz::TimeZone;
use rikka_app::prelude::*;
use rikka_session::night_light::{self as status_seam, Status, SunPlace};
use rikka_settings::session::night_light::{
    ClockTime, DOMAIN, FROM, FROM_DEFAULT, PLACE, SCHEDULE, Schedule, TEMPERATURE,
    TEMPERATURE_DEFAULT, TEMPERATURE_STEP, TEMPERATURES, TO, TO_DEFAULT,
};
use rikka_types::Choice;
use rikka_weather::Place;
use rikka_widgets::{column, row};

use crate::controls::{Count, span};
use crate::domain::{Domain, domain_page};
use crate::notice::{domain_notice, notice};
use crate::page::Page;
use crate::pending::Pending;
use crate::picker::choose;
use crate::place_search::{self, PlacePicking, PlaceSearch, Wording, described};
use crate::session::Session;

const FOLLOWING: &str = "settings.night-light.following";
const SEARCH: &str = "settings-night-light-search";
const TIMES: &str = "settings-night-light-times";
const WARMTH: &str = "settings-night-light-warmth";
const TONIGHT: &str = "settings-night-light-tonight";
const SUN: &str = "settings-night-light-sun";
const SUN_SEARCH: &str = "settings-night-light-sun-search";
const UNPLACED: &str = "settings-night-light-unplaced";
const WORDING: Wording = Wording {
    pick: "settings.night-light.pick",
    held: "settings.night-light.held",
};
const CLOCK_PART: f32 = 56.0;
const CLOCK_FORMAT: &str = "%H:%M";

const SCHEDULES: &[(Schedule, &str)] = &[
    (Schedule::Off, "settings.night-light.off"),
    (
        Schedule::SunsetToSunrise,
        "settings.night-light.sunset-to-sunrise",
    ),
    (Schedule::Custom, "settings.night-light.custom"),
    (Schedule::Always, "settings.night-light.always"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Hour,
    Minute,
}

pub(crate) struct NightLight {
    domain: Domain,
    status: Option<Status>,
    search: PlaceSearch,
    choosing: bool,
}

impl Page for NightLight {
    fn opened(&mut self, _: &Pending, session: &Session) {
        self.domain.open::<Self>(session);
        self.search.opened::<Self>();
        let Ok(seam) = session.seam(status_seam::CAPABILITY) else {
            return;
        };
        stream_keyed(
            FOLLOWING,
            status_seam::statuses(&seam),
            |page: &mut NightLight, status: Status| page.heard(status),
        );
    }

    fn closed(&mut self) {
        cancel(FOLLOWING);
        self.search.closed();
        self.choosing = false;
    }
}

domain_page!(NightLight);

impl PlacePicking for NightLight {
    fn place_search(&self) -> &PlaceSearch {
        &self.search
    }

    fn place_search_mut(&mut self) -> &mut PlaceSearch {
        &mut self.search
    }

    fn holds(&self, place: &Place) -> bool {
        self.chosen().is_some_and(|chosen| chosen.same_spot(place))
    }

    fn pick(&mut self, place: Place) {
        self.domain.set(PLACE, &place);
        self.search.clear();
        self.choosing = false;
    }
}

impl NightLight {
    pub(crate) fn new() -> Self {
        Self {
            domain: Domain::new(DOMAIN),
            status: None,
            search: PlaceSearch::new(SEARCH, WORDING),
            choosing: false,
        }
    }

    fn chosen(&self) -> Option<Place> {
        self.domain
            .get::<serde_json::Value>(PLACE)
            .and_then(Place::from_setting)
    }

    fn choose(&mut self) {
        motion::reshape();
        self.choosing = !self.choosing;
        if !self.choosing {
            self.search.clear();
        }
    }

    fn use_zone(&mut self) {
        self.domain.reset(PLACE);
        self.search.clear();
        self.choosing = false;
    }

    fn heard(&mut self, status: Status) {
        if self.status.as_ref() == Some(&status) {
            return skip_view();
        }
        motion::reshape();
        self.status = Some(status);
    }

    fn schedule(&self) -> Schedule {
        self.domain
            .get::<String>(SCHEDULE)
            .map_or_else(Schedule::default, |slug| Schedule::of_slug(&slug))
    }

    fn clock(&self, key: &'static str, fallback: ClockTime) -> ClockTime {
        self.domain
            .get::<String>(key)
            .and_then(|text| ClockTime::parse(&text))
            .unwrap_or(fallback)
    }

    fn sun(&self) -> SunPlace {
        self.status
            .as_ref()
            .map_or(SunPlace::Unknown, |status| status.sun.clone())
    }

    fn set_clock(&mut self, key: &'static str, fallback: ClockTime, part: Part, value: f32) {
        let mut clock = self.clock(key, fallback);
        let value = value.round().max(0.0) as u8;
        match part {
            Part::Hour => clock.hour = value.min(23),
            Part::Minute => clock.minute = value.min(59),
        }
        self.domain.set(key, clock.to_string());
    }
}

pub(crate) fn view(page: &NightLight) -> impl View {
    let schedule = page.schedule();
    column! {
        domain_notice(
            &page.domain,
            "settings.night-light.unavailable",
            "settings.night-light.refused",
        );
        untinted(page, schedule);
        section(tr!("settings.night-light.when"), when(page, schedule));
        if schedule != Schedule::Off {
            motion::unfold(WARMTH, section(tr!("settings.night-light.warmth"), warmth(page)));
        }
    }
    .gap(Space::ROOMY)
    .fill_width()
}

fn untinted(page: &NightLight, schedule: Schedule) -> Option<Element> {
    let status = page.status.as_ref()?;
    if schedule == Schedule::Off || status.untinted.is_empty() {
        return None;
    }
    Some(notice(
        MaterialSymbol::WARNING,
        palette().warning,
        tr!(
            "settings.night-light.untinted",
            displays = &status.untinted.join(", ")
        ),
    ))
}

fn when(page: &NightLight, schedule: Schedule) -> impl View {
    let custom = schedule == Schedule::Custom;
    let sunlit = schedule == Schedule::SunsetToSunrise;
    let chosen = page.chosen();
    let fallback = sunlit && chosen.is_none() && page.sun() == SunPlace::Unknown;
    column! {
        field(
            tr!("settings.night-light.schedule"),
            choose(SCHEDULES, schedule, |page: &mut NightLight, chosen: Schedule| {
                page.domain.set(SCHEDULE, chosen.slug());
            }),
        );
        if sunlit {
            motion::unfold(SUN, sun(page, chosen.as_ref()));
        }
        if sunlit && page.choosing {
            motion::unfold(SUN_SEARCH, place_search::view(page));
        }
        if fallback {
            motion::unfold(
                UNPLACED,
                text(tr!("settings.night-light.unplaced")).caption().muted(),
            );
        }
        if custom || fallback {
            motion::unfold(TIMES, times(page));
        }
        if schedule != Schedule::Off && schedule != Schedule::Always {
            tonight(page);
        }
    }
    .gap(Space::SNUG)
    .fill_width()
}

fn sun(page: &NightLight, chosen: Option<&Place>) -> impl View {
    let (symbol, name, area) = match (chosen, page.sun()) {
        (Some(place), _) => (
            MaterialSymbol::LOCATION_ON,
            Label::from(place.name.as_str()),
            place.area(),
        ),
        (None, SunPlace::Zone(zone)) => (
            MaterialSymbol::PUBLIC,
            tr!("settings.night-light.zone", zone = zone.as_str()),
            None,
        ),
        (None, SunPlace::Chosen | SunPlace::Unknown) => (
            MaterialSymbol::LOCATION_OFF,
            tr!("settings.night-light.no-place"),
            None,
        ),
    };
    let shown_key = format!("{name}\n{}", area.as_deref().unwrap_or_default());
    let shown = described(symbol, name, area);
    let toggle = match page.choosing {
        true => tr!("settings.night-light.cancel-choosing"),
        false => tr!("settings.night-light.choose-place"),
    };
    field(
        tr!("settings.night-light.place"),
        row! {
            container(motion::swap((SUN, shown_key), shown))
                .grow(1.0)
                .shrink(1.0)
                .min_width(Length::px(0.0));
            button(text(toggle))
                .secondary()
                .small()
                .on_press(NightLight::choose);
            if chosen.is_some() {
                button(text(tr!("settings.night-light.use-zone")))
                    .ghost()
                    .small()
                    .on_press(NightLight::use_zone);
            }
        }
        .gap(Space::SNUG)
        .align_items(Align::Center),
    )
}

fn times(page: &NightLight) -> impl View {
    column! {
        clock_field(page, tr!("settings.night-light.from"), FROM, FROM_DEFAULT);
        clock_field(page, tr!("settings.night-light.to"), TO, TO_DEFAULT);
    }
    .gap(Space::SNUG)
    .fill_width()
}

fn clock_field(page: &NightLight, label: Label, key: &'static str, fallback: ClockTime) -> Field {
    let clock = page.clock(key, fallback);
    let part = move |part: Part, value: u8, range: std::ops::RangeInclusive<f32>| {
        number_field(f32::from(value))
            .range(range)
            .step(1.0)
            .control_size(ControlSize::Small)
            .on_commit(move |page: &mut NightLight, moved: f32| {
                page.set_clock(key, fallback, part, moved);
            })
            .width(CLOCK_PART)
    };
    field(
        label,
        row! {
            part(Part::Hour, clock.hour, 0.0..=23.0);
            text(":").label().muted();
            part(Part::Minute, clock.minute, 0.0..=59.0);
        }
        .gap(Space::TIGHT)
        .align_items(Align::Center),
    )
}

fn tonight(page: &NightLight) -> Option<Element> {
    let night = page.status.as_ref()?.night?;
    let (starts, ends) = (local(night.starts)?, local(night.ends)?);
    Some(motion::swap(
        TONIGHT,
        text(tr!(
            "settings.night-light.tonight",
            starts = &starts,
            ends = &ends
        ))
        .caption()
        .muted(),
    ))
}

fn warmth(page: &NightLight) -> impl View {
    Count {
        key: TEMPERATURE,
        absent: TEMPERATURE_DEFAULT,
        range: span(&TEMPERATURES),
    }
    .field_in_steps(
        page,
        tr!("settings.night-light.temperature"),
        TEMPERATURE_STEP,
        |kelvin| tr!("settings.night-light.kelvin", kelvin = kelvin).to_string(),
    )
}

fn local(seconds: i64) -> Option<String> {
    let at = Timestamp::from_second(seconds).ok()?;
    Some(
        at.to_zoned_datetime(TimeZone::system())
            .strftime(CLOCK_FORMAT)
            .to_string(),
    )
}

impl std::fmt::Debug for NightLight {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NightLight")
            .field("schedule", &self.schedule())
            .field("status", &self.status)
            .field("choosing", &self.choosing)
            .finish_non_exhaustive()
    }
}
