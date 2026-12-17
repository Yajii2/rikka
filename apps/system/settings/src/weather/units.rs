use rikka_app::prelude::*;
use rikka_settings::session::weather::{
    CELSIUS, DISTANCE_UNIT, FAHRENHEIT, HECTOPASCALS, INCHES, INCHES_OF_MERCURY, KILOMETRES,
    KILOMETRES_PER_HOUR, KNOTS, METRES_PER_SECOND, MILES, MILES_PER_HOUR, MILLIMETRES,
    MILLIMETRES_OF_MERCURY, PRECIPITATION_UNIT, PRESSURE_UNIT, SPEED_UNIT, TEMPERATURE_UNIT,
};
use rikka_weather::Units;
use rikka_widgets::column;

use crate::controls::Choices;
use crate::domain::DomainPage;
use crate::picker::default_picker;
use crate::weather::WeatherPage;

const TEMPERATURES: Choices = &[
    (CELSIUS, "settings.weather.unit.celsius"),
    (FAHRENHEIT, "settings.weather.unit.fahrenheit"),
];
const SPEEDS: Choices = &[
    (KILOMETRES_PER_HOUR, "settings.weather.unit.kmh"),
    (METRES_PER_SECOND, "settings.weather.unit.ms"),
    (MILES_PER_HOUR, "settings.weather.unit.mph"),
    (KNOTS, "settings.weather.unit.knots"),
];
const PRECIPITATIONS: Choices = &[
    (MILLIMETRES, "settings.weather.unit.mm"),
    (INCHES, "settings.weather.unit.inch"),
];
const PRESSURES: Choices = &[
    (HECTOPASCALS, "settings.weather.unit.hpa"),
    (MILLIMETRES_OF_MERCURY, "settings.weather.unit.mmhg"),
    (INCHES_OF_MERCURY, "settings.weather.unit.inhg"),
];
const DISTANCES: Choices = &[
    (KILOMETRES, "settings.weather.unit.km"),
    (MILES, "settings.weather.unit.mi"),
];

pub(crate) fn view(page: &WeatherPage) -> impl View {
    let usual = Units::for_locale();
    column! {
        unit(
            page,
            tr!("settings.weather.temperature"),
            TEMPERATURE_UNIT,
            TEMPERATURES,
            usual.temperature.symbol(),
        );
        unit(page, tr!("settings.weather.speed"), SPEED_UNIT, SPEEDS, usual.speed.symbol());
        unit(
            page,
            tr!("settings.weather.precipitation"),
            PRECIPITATION_UNIT,
            PRECIPITATIONS,
            usual.precipitation.symbol(),
        );
        unit(
            page,
            tr!("settings.weather.pressure"),
            PRESSURE_UNIT,
            PRESSURES,
            usual.pressure.symbol(),
        );
        unit(
            page,
            tr!("settings.weather.distance"),
            DISTANCE_UNIT,
            DISTANCES,
            usual.distance.symbol(),
        );
    }
    .gap(Space::SNUG)
}

fn unit(
    page: &WeatherPage,
    label: Label,
    key: &'static str,
    options: Choices,
    usual: &str,
) -> Field {
    let stored = page.domain().non_empty_string(key);
    let selected = stored.and_then(|stored| options.iter().position(|(value, _)| *value == stored));
    field(
        label,
        default_picker(
            tr!("settings.weather.unit.automatic", unit = usual),
            options.iter().map(|(_, name)| Label::translated(name)),
            selected,
            move |page: &mut WeatherPage, at: Option<usize>| match at.and_then(|at| options.get(at))
            {
                Some((value, _)) => page.domain_mut().set(key, *value),
                None => page.domain_mut().reset(key),
            },
        ),
    )
}
