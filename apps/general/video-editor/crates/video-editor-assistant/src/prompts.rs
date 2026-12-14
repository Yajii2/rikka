use rikka_effects::Unit;
use rikka_prompt::{Facts, listed, number};
use video_editor_project::{Rate, TransitionKind};

use crate::parse::{DEFAULT_TILE, LARGEST_TILE, MOST_FRAMES};
use crate::vocabulary::{
    ALIGNMENTS, ANIMATIONS, DIRECTIONS, EASINGS, INTERPOLATIONS, KNOBS, LOOPS, MARKER_COLORS,
    SHAPES, TRANSITIONS,
};

pub(crate) const SYSTEM: &str = include_str!("../../../prompts/system.md");

pub(crate) fn facts(facts: &mut Facts) -> rikka_prompt::Result<()> {
    facts.set("effects", rikka_assist_effects::table());
    facts.set("transitions", transitions());
    facts.set("alignments", ALIGNMENTS.listed());
    facts.set("directions", DIRECTIONS.listed());
    facts.set("animations", ANIMATIONS.listed());
    facts.set("loops", LOOPS.listed());
    facts.set("easings", EASINGS.listed());
    facts.set(
        "interpolations",
        listed(INTERPOLATIONS.names().into_iter().take(7)),
    );
    facts.set("shapes", SHAPES.listed());
    facts.set("marker_colors", MARKER_COLORS.listed());
    facts.set(
        "rates",
        Rate::COMMON
            .iter()
            .map(|rate| number(rate.per_second()))
            .collect::<Vec<String>>()
            .join(", "),
    );
    facts.set("tile", DEFAULT_TILE.to_string());
    facts.set("largest_tile", LARGEST_TILE.to_string());
    facts.set("most_frames", MOST_FRAMES.to_string());
    Ok(())
}

fn transitions() -> String {
    TransitionKind::ALL
        .iter()
        .map(|kind| {
            let mut line = format!("- `{}`", TRANSITIONS.name(*kind));
            let knobs: Vec<String> = kind
                .knobs()
                .iter()
                .map(|knob| {
                    let name = KNOBS.name(*knob);
                    match knob.scale(*kind) {
                        Some(scale) => format!(
                            "{name} {}–{}{}",
                            number(f64::from(*scale.range.start())),
                            number(f64::from(*scale.range.end())),
                            match scale.unit {
                                Unit::Percent => "%",
                                Unit::Pixels => " px",
                                Unit::Degrees => "°",
                                _ => "",
                            }
                        ),
                        None => format!("{name} #rrggbb"),
                    }
                })
                .collect();
            if !knobs.is_empty() {
                line.push_str(&format!(": {}", knobs.join(", ")));
            }
            let directions: Vec<&str> = kind
                .directions()
                .iter()
                .map(|direction| DIRECTIONS.name(*direction))
                .collect();
            if !directions.is_empty() {
                line.push_str(&format!("; directions {}", directions.join("|")));
            }
            line
        })
        .collect::<Vec<String>>()
        .join("\n")
}
