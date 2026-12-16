use std::time::SystemTime;

use rikka_ui::{Align, Element, Styled, TextAlign, TextStyled, View, palette, text};
use rikka_widgets::{column, row_of};
use shell_feeds::{NameLength, sky, symbol, weekday};

use crate::widgets::kit::{LINE, rolled};
use crate::widgets::weather::parts::WeatherView;

const SKY: f32 = 18.0;

#[must_use]
pub(crate) fn days(forecast_view: &WeatherView<'_>, shown: usize) -> Element {
    let days = forecast_view
        .report
        .days_from(SystemTime::now())
        .iter()
        .take(shown)
        .enumerate();
    row_of(days.map(|(index, day)| {
        let name = text(weekday(day.date.weekday(), NameLength::Short))
            .caption()
            .semibold()
            .align(TextAlign::Center)
            .no_wrap()
            .fill_width();
        let name = match index {
            0 => name.color(palette().accent),
            _ => name.muted(),
        };
        column! {
            name;
            sky(symbol(day.condition, true), SKY);
            rolled(forecast_view.degrees(day.high), |high| {
                high.label()
                    .medium()
                    .align(TextAlign::Center)
                    .no_wrap()
                    .fill_width()
            });
            rolled(forecast_view.degrees(day.low), |low| {
                low.caption()
                    .muted()
                    .align(TextAlign::Center)
                    .no_wrap()
                    .fill_width()
            });
        }
        .gap(LINE)
        .align_items(Align::Center)
        .grow(1.0)
        .min_width(0.0)
        .build()
    }))
    .fill_width()
    .build()
}
