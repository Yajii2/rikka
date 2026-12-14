use std::ops::RangeInclusive;

use rikka_app::prelude::*;
use rikka_settings::session::appearance;
use rikka_widgets::column;

use crate::amount::dimmed_amount;
use crate::appearance::component::Appearance;
use crate::controls::flag_or;
use crate::domain::DomainPage;

#[derive(Clone, Copy)]
enum Unit {
    Pixels,
    Percent,
}

impl Unit {
    fn reading(self, value: f32) -> String {
        match self {
            Unit::Pixels => format!("{value:.0} px"),
            Unit::Percent => format!("{:.0}%", value * 100.0),
        }
    }
}

struct Measure {
    label: &'static str,
    key: &'static str,
    absent: f64,
    range: RangeInclusive<f32>,
    step: f32,
    unit: Unit,
}

const PIXEL_STEP: f32 = 1.0;

const OPACITY_STEP: f32 = 0.05;

const MEASURES: [Measure; 6] = [
    Measure {
        label: "settings.appearance.shadows.softness",
        key: appearance::SHADOW_SOFTNESS,
        absent: appearance::SHADOW_SOFTNESS_DEFAULT,
        range: 0.0..=appearance::SHADOW_SOFTNESS_MAX as f32,
        step: PIXEL_STEP,
        unit: Unit::Pixels,
    },
    Measure {
        label: "settings.appearance.shadows.spread",
        key: appearance::SHADOW_SPREAD,
        absent: appearance::SHADOW_SPREAD_DEFAULT,
        range: appearance::SHADOW_SPREAD_MIN as f32..=appearance::SHADOW_SPREAD_MAX as f32,
        step: PIXEL_STEP,
        unit: Unit::Pixels,
    },
    Measure {
        label: "settings.appearance.shadows.offset-x",
        key: appearance::SHADOW_OFFSET_X,
        absent: appearance::SHADOW_OFFSET_X_DEFAULT,
        range: -appearance::SHADOW_OFFSET_MAX as f32..=appearance::SHADOW_OFFSET_MAX as f32,
        step: PIXEL_STEP,
        unit: Unit::Pixels,
    },
    Measure {
        label: "settings.appearance.shadows.offset-y",
        key: appearance::SHADOW_OFFSET_Y,
        absent: appearance::SHADOW_OFFSET_Y_DEFAULT,
        range: -appearance::SHADOW_OFFSET_MAX as f32..=appearance::SHADOW_OFFSET_MAX as f32,
        step: PIXEL_STEP,
        unit: Unit::Pixels,
    },
    Measure {
        label: "settings.appearance.shadows.opacity",
        key: appearance::SHADOW_OPACITY,
        absent: appearance::SHADOW_OPACITY_DEFAULT,
        range: 0.0..=1.0,
        step: OPACITY_STEP,
        unit: Unit::Percent,
    },
    Measure {
        label: "settings.appearance.shadows.unfocused-opacity",
        key: appearance::SHADOW_UNFOCUSED_OPACITY,
        absent: appearance::SHADOW_UNFOCUSED_OPACITY_DEFAULT,
        range: 0.0..=1.0,
        step: OPACITY_STEP,
        unit: Unit::Percent,
    },
];

pub(crate) fn shadows(appearance: &Appearance) -> impl View {
    let dimmed = !casts(appearance);
    section(
        tr!("settings.appearance.shadows.title"),
        column! {
            flag_or(
                appearance,
                tr!("settings.appearance.shadows.cast"),
                appearance::SHADOWS,
                appearance::SHADOWS_DEFAULT,
            );
            column_of(MEASURES.iter().map(|measure| measure_row(appearance, measure, dimmed)))
                .gap(Space::SNUG)
                .fill_width();
            color_row(appearance, dimmed);
        }
        .gap(Space::SNUG)
        .fill_width(),
    )
}

fn measure_row(appearance: &Appearance, measure: &Measure, dimmed: bool) -> impl View + use<> {
    let key = measure.key;
    let value = appearance.number(key, measure.absent);
    field(
        Label::translated(measure.label),
        dimmed_amount(
            value,
            measure.range.clone(),
            measure.step,
            measure.unit.reading(value),
            move |appearance: &mut Appearance, value: f32| {
                appearance.domain_mut().set(key, f64::from(value));
            },
            dimmed,
        ),
    )
    .dimmed(dimmed)
}

fn color_row(appearance: &Appearance, dimmed: bool) -> impl View + use<> {
    let color = appearance
        .domain()
        .get::<String>(appearance::SHADOW_COLOR)
        .as_deref()
        .and_then(Color::parse_hex)
        .unwrap_or(Color::BLACK);
    field(
        tr!("settings.appearance.shadows.color"),
        color_well(color)
            .alpha(false)
            .enabled(!dimmed)
            .on_change(|_: Color| {})
            .on_commit(|appearance: &mut Appearance, color: Color| {
                appearance
                    .domain_mut()
                    .set(appearance::SHADOW_COLOR, color.to_hex());
            }),
    )
    .dimmed(dimmed)
}

fn casts(appearance: &Appearance) -> bool {
    appearance
        .domain()
        .get(appearance::SHADOWS)
        .unwrap_or(appearance::SHADOWS_DEFAULT)
}
