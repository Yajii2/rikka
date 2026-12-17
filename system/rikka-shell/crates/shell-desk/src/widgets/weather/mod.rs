mod air;
mod days;
mod hours;
mod parts;

use desk_layout::{Size, Weather};
use rikka_session::settings_app::{Link, Section};
use rikka_ui::{
    Align, Element, Justify, MaterialSymbol, Space, Styled, Text, TextStyled, View, motion, tr,
};
use rikka_weather::State;
use rikka_widgets::{column, container, row, rule, rule_upright};
use shell_kit::Period;

use crate::widgets::card::padded;
use crate::widgets::kit::{CONTENT, LINE};
use crate::widgets::live::Live;
use crate::widgets::quiet::quiet;
use crate::widgets::sources::Sources;
use crate::widgets::weather::days::days;
use crate::widgets::weather::hours::hours;
use crate::widgets::weather::parts::WeatherView;

const SMALL_DEGREES: f32 = 36.0;
const SMALL_SKY: f32 = 28.0;
const MEDIUM_DEGREES: f32 = 40.0;
const MEDIUM_SKY: f32 = 32.0;
const MEDIUM_DAYS: usize = 4;
const LARGE_DEGREES: f32 = 48.0;
const LARGE_SKY: f32 = 40.0;
const LARGE_HOURS: usize = 6;
const LARGE_DAYS: usize = 5;

#[must_use]
pub(crate) fn view(options: &Weather, size: Size, sources: &Sources) -> Element {
    let state = sources.weather.get();
    let unit = sources.unit.get();
    let Some(report) = state.report.as_deref() else {
        return absent(&state, size);
    };
    sources.feeds.wall.follow(Period::Minute);
    let forecast_view = WeatherView {
        report,
        place: state
            .place
            .as_ref()
            .map_or(report.place.name.as_str(), |place| place.name.as_str()),
        unit,
    };
    motion::swap(
        CONTENT,
        match size {
            Size::Small => small(&forecast_view),
            Size::Medium => medium(&forecast_view),
            Size::Large | Size::ExtraLarge => large(&forecast_view, options.air),
        },
    )
}

fn absent(state: &State, size: Size) -> Element {
    match (&state.place, &state.error) {
        (None, _) => container(
            quiet(
                MaterialSymbol::ADD_LOCATION_ALT,
                tr!("shell.desk.widget.weather.unset"),
            )
            .detail(tr!("shell.desk.widget.weather.unset-where"))
            .sized(size),
        )
        .on_press(|live: &mut Live| {
            live.desk_scene()
                .launch(Link::Section(Section::Weather).argv());
        })
        .fill()
        .build(),
        (Some(_), Some(_)) => quiet(
            MaterialSymbol::CLOUD_OFF,
            tr!("shell.desk.widget.weather.unavailable"),
        )
        .sized(size),
        (Some(_), None) => quiet(
            MaterialSymbol::PARTLY_CLOUDY_DAY,
            tr!("shell.desk.widget.weather.loading"),
        )
        .sized(size),
    }
}

fn small(forecast_view: &WeatherView<'_>) -> Element {
    padded(
        column! {
            forecast_view.hero(SMALL_DEGREES, SMALL_SKY);
            forecast_view.condition();
            forecast_view.range();
            forecast_view.place();
        }
        .gap(LINE)
        .align_items(Align::Center)
        .justify(Justify::Center)
        .fill(),
    )
}

fn medium(forecast_view: &WeatherView<'_>) -> Element {
    padded(
        row! {
            column! {
                forecast_view.hero(MEDIUM_DEGREES, MEDIUM_SKY);
                forecast_view.summary(Text::caption);
                forecast_view.place();
            }
            .gap(LINE)
            .align_items(Align::Center)
            .justify(Justify::Center)
            .grow(1.0)
            .min_width(0.0)
            .fill_height();
            rule_upright();
            column! { days(forecast_view, MEDIUM_DAYS) }
                .justify(Justify::Center)
                .grow(1.0)
                .min_width(0.0)
                .fill_height();
        }
        .gap(Space::NORMAL)
        .fill(),
    )
}

fn large(forecast_view: &WeatherView<'_>, air: bool) -> Element {
    let air = air.then(|| air::air(forecast_view.report)).flatten();
    padded(
        column! {
            column! {
                forecast_view.hero(LARGE_DEGREES, LARGE_SKY);
                forecast_view.summary(Text::label);
                forecast_view.details(air);
                forecast_view.place();
            }
            .gap(LINE)
            .align_items(Align::Center)
            .fill_width();
            rule();
            hours(forecast_view, LARGE_HOURS);
            rule();
            days(forecast_view, LARGE_DAYS);
            forecast_view.credit();
        }
        .gap(Space::SNUG)
        .justify(Justify::Center)
        .fill(),
    )
}
