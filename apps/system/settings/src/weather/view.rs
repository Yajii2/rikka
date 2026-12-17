use rikka_app::prelude::*;
use rikka_weather::Place;
use rikka_widgets::{column, row};

use crate::domain::DomainPage;
use crate::notice::domain_notice;
use crate::place_search::{self, described, spot_key};
use crate::weather::WeatherPage;
use crate::weather::component::Listed;
use crate::weather::units;

const EMPTY: &str = "settings-weather-empty";

pub(crate) fn view(page: &WeatherPage) -> impl View {
    column! {
        domain_notice(
            page.domain(),
            "settings.weather.unavailable",
            "settings.weather.refused",
        );
        section(tr!("settings.weather.places"), places(page));
        section(tr!("settings.weather.adding"), place_search::view(page));
        section(tr!("settings.weather.units"), units::view(page));
    }
    .gap(Space::ROOMY)
}

fn places(page: &WeatherPage) -> impl View {
    let chosen = page.chosen();
    let listed = page.listed();
    let count = listed.iter().filter(|row| row.saved_at.is_some()).count();
    column! {
        if listed.is_empty() {
            motion::unfold(EMPTY, text(tr!("settings.weather.empty")).muted());
        }
        for row in listed {
            motion::unfold(spot_key(&row.place), listed_row(chosen.as_ref(), row, count));
        }
    }
    .gap(Space::SNUG)
}

fn listed_row(chosen: Option<&Place>, listed: Listed, count: usize) -> impl View {
    let Listed { place, saved_at } = listed;
    let selected = chosen.is_some_and(|chosen| chosen.same_spot(&place));
    let picked = place.clone();
    let removed = place.clone();
    row! {
        container(
            radio(selected)
                .label(described(
                    MaterialSymbol::LOCATION_ON,
                    place.name.as_str(),
                    place.area(),
                ))
                .on_select(move |page: &mut WeatherPage| page.choose(Some(&picked))),
        )
        .grow(1.0)
        .shrink(1.0)
        .min_width(Length::px(0.0));
        match saved_at {
            Some(at) => row! {
                button(icon(MaterialSymbol::ARROW_UPWARD))
                    .ghost()
                    .icon_only()
                    .enabled(at > 0)
                    .on_press(move |page: &mut WeatherPage| page.shift(at, false));
                button(icon(MaterialSymbol::ARROW_DOWNWARD))
                    .ghost()
                    .icon_only()
                    .enabled(at + 1 < count)
                    .on_press(move |page: &mut WeatherPage| page.shift(at, true));
            }
            .gap(Space::SNUG)
            .align_items(Align::Center),
            None => row! {
                button(icon(MaterialSymbol::BOOKMARK_ADD))
                    .ghost()
                    .icon_only()
                    .on_press(move |page: &mut WeatherPage| page.keep(place.clone()));
            }
            .align_items(Align::Center),
        };
        button(icon(MaterialSymbol::DELETE))
            .ghost()
            .icon_only()
            .on_press(move |page: &mut WeatherPage| page.remove(&removed));
    }
    .gap(Space::SNUG)
    .align_items(Align::Center)
    .fill_width()
}
