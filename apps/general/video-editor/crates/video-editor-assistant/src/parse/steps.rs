use rikka_effects::Kind;
use serde_json::Value as Json;
use video_editor_project::{Placing, Streams};

use super::fields::{Fields, color, point};
use super::tables::Ops;
use crate::order::{
    AnimateStep, BandLook, CameraLook, Caption, Ducking, EditStep, EffectStep, Excerpt,
    FootageLook, ItemStep, KeyOrder, KeyValue, MarkerLook, MarkerStep, Place, PresetChoice,
    RegionLook, Retune, ShadowLook, ShapeLook, Shift, SoundStep, Step, Stroke, TextLook, Timing,
    TransitionStep, TransitionTuning, Way,
};
use crate::time::{Length, Parsed, Span, Time};
use crate::vocabulary::{
    ALIGNMENTS, ALIGNS, ANIMATIONS, DIRECTIONS, EASINGS, EDGES, FADE_SHAPES, INTERPOLATIONS, LOOPS,
    MARKER_COLORS, PLACINGS, SHAPES, STREAMS, TRANSITIONS,
};

const DEFAULT_DUCK: f32 = -12.0;
const DEFAULT_LUFS: f32 = -14.0;
const DEFAULT_RAMP: f64 = 0.3;

pub(crate) type StepParser = fn(&str, &mut Fields) -> Parsed<Step>;

pub(crate) fn step(
    index: usize,
    value: Json,
    ops: &'static Ops,
    parse: StepParser,
) -> Parsed<Step> {
    let number = index + 1;
    let op = value
        .get("op")
        .and_then(Json::as_str)
        .map(str::to_owned)
        .ok_or_else(|| {
            format!(
                "step {number} needs `op`: {}",
                rikka_prompt::listed(super::tables::names(ops))
            )
        })?;
    let known = super::tables::known(ops, &op).ok_or_else(|| {
        format!(
            "step {number}: \"{op}\" is no op here; use {}",
            rikka_prompt::listed(super::tables::names(ops))
        )
    })?;
    let mut value = value;
    if let Json::Object(map) = &mut value {
        map.remove("op");
    }
    let what = format!("`{op}`");
    let within = |reason: String| format!("step {number} ({op}): {reason}");
    let mut fields = Fields::of(value, known, &what).map_err(within)?;
    let step = parse(&op, &mut fields).map_err(within)?;
    fields.finish().map_err(within)?;
    Ok(step)
}

fn shift(fields: &mut Fields) -> Parsed<Option<Shift>> {
    match (fields.length("by")?, fields.time("to")?) {
        (Some(_), Some(_)) => Err("give `by` or `to`, not both".to_owned()),
        (Some(by), None) => Ok(Some(Shift::By(by))),
        (None, Some(to)) => Ok(Some(Shift::To(to))),
        (None, None) => Ok(None),
    }
}

fn needed_shift(fields: &mut Fields) -> Parsed<Shift> {
    shift(fields)?.ok_or_else(|| "give `by` or `to`".to_owned())
}

pub(crate) fn edit(op: &str, fields: &mut Fields) -> Parsed<Step> {
    let step = match op {
        "lay" => EditStep::Lay {
            excerpts: fields
                .array("excerpts")?
                .ok_or("give `excerpts`")?
                .into_iter()
                .enumerate()
                .map(|(index, excerpt)| {
                    self::excerpt(excerpt)
                        .map_err(|reason| format!("excerpt {}: {reason}", index + 1))
                })
                .collect::<Parsed<Vec<_>>>()?,
            at: fields.time("at")?.unwrap_or(Time::End),
            layer: fields.layer("layer")?.unwrap_or(0),
            placing: fields
                .choice("placing", &PLACINGS)?
                .unwrap_or(Placing::Overwrite),
        },
        "move" => EditStep::Move {
            targets: fields.targets()?,
            shift: shift(fields)?,
            layers: i32::try_from(fields.integer("layers")?.unwrap_or(0))
                .map_err(|_| "`layers` is far beyond any layer".to_owned())?,
        },
        "trim" => EditStep::Trim {
            targets: fields.targets()?,
            edge: fields.needed_choice("edge", &EDGES)?,
            shift: needed_shift(fields)?,
            ripple: fields.flag("ripple")?.unwrap_or(false),
        },
        "roll" => EditStep::Roll {
            targets: fields.targets()?,
            edge: fields.needed_choice("edge", &EDGES)?,
            shift: needed_shift(fields)?,
        },
        "slip" => EditStep::Slip {
            targets: fields.targets()?,
            by: fields.needed_length("by")?,
        },
        "slide" => EditStep::Slide {
            targets: fields.targets()?,
            by: fields.needed_length("by")?,
        },
        "split" => EditStep::Split {
            targets: match fields.has("clips") {
                true => Some(fields.targets()?),
                false => None,
            },
            at: fields.time("at")?.unwrap_or(Time::Playhead),
        },
        "delete" => EditStep::Delete {
            targets: fields.targets()?,
            ripple: fields.flag("ripple")?.unwrap_or(false),
        },
        "extract" => EditStep::Extract {
            spans: fields
                .array("spans")?
                .ok_or("give `spans`")?
                .into_iter()
                .map(span)
                .collect::<Parsed<Vec<_>>>()?,
        },
        "speed" => EditStep::Speed {
            targets: fields.targets()?,
            percent: fields.needed_number("percent")?,
        },
        "detach" => EditStep::Detach {
            clips: fields.needed_clips("clips")?,
        },
        "link" => EditStep::Link {
            clips: fields.needed_clips("clips")?,
        },
        "unlink" => EditStep::Unlink {
            clips: fields.needed_clips("clips")?,
        },
        _ => EditStep::Layer {
            layer: fields.layer("layer")?.ok_or("give `layer`")?,
            shown: fields.flag("shown")?,
            locked: fields.flag("locked")?,
        },
    };
    Ok(Step::Edit(step))
}

fn excerpt(value: Json) -> Parsed<Excerpt> {
    let mut fields = Fields::of(value, &["media", "from", "to", "streams"], "an excerpt")?;
    let excerpt = Excerpt {
        media: fields.media("media")?,
        from: fields.time("from")?.unwrap_or(Time::Start),
        to: fields.time("to")?.unwrap_or(Time::End),
        streams: fields.choice("streams", &STREAMS)?.unwrap_or(Streams::Both),
    };
    fields.finish()?;
    Ok(excerpt)
}

fn span(value: Json) -> Parsed<Span> {
    let mut fields = Fields::of(value, &["from", "to"], "a span")?;
    let span = Span {
        from: fields.needed_time("from")?,
        to: fields.needed_time("to")?,
    };
    fields.finish()?;
    Ok(span)
}

fn timing(fields: &mut Fields) -> Parsed<Timing> {
    let timing = Timing {
        at: fields.time("at")?.unwrap_or(Time::Playhead),
        until: fields.time("until")?,
        length: fields.length("length")?,
        layer: fields.layer("layer")?,
    };
    match (&timing.until, &timing.length) {
        (Some(_), Some(_)) => Err("give `until` or `length`, not both".to_owned()),
        _ => Ok(timing),
    }
}

fn percent(fields: &mut Fields, name: &str) -> Parsed<Option<f32>> {
    Ok(fields.number(name)?.map(|value| value / 100.0))
}

fn place(fields: &mut Fields) -> Parsed<Place> {
    Ok(Place {
        position: fields.point("position")?,
        anchor: fields.point("anchor")?,
        zoom: percent(fields, "zoom")?,
        aspect: percent(fields, "aspect")?,
        rotation: fields.number("rotation")?,
        opacity: percent(fields, "opacity")?,
        three_d: fields.flag("three_d")?,
        depth: fields.number("depth")?,
        tilt_x: fields.number("tilt_x")?,
        tilt_y: fields.number("tilt_y")?,
    })
}

fn stroke(value: Json) -> Parsed<Stroke> {
    let mut fields = Fields::of(value, &["color", "width"], "a stroke")?;
    let stroke = Stroke {
        color: fields.color("color")?.ok_or("a stroke needs `color`")?,
        width: fields.number("width")?.ok_or("a stroke needs `width`")?,
    };
    fields.finish()?;
    match stroke.width > 0.0 {
        true => Ok(stroke),
        false => Err("a stroke needs a positive `width`".to_owned()),
    }
}

fn text_look(fields: &mut Fields) -> Parsed<TextLook> {
    Ok(TextLook {
        text: fields.text("text")?,
        font: fields.text("font")?,
        size: fields.number("size")?,
        weight: fields
            .whole("weight")?
            .map(|weight| {
                u16::try_from(weight).map_err(|_| format!("weight {weight} is too heavy"))
            })
            .transpose()?,
        italic: fields.flag("italic")?,
        color: fields.color("color")?,
        align: fields.choice("align", &ALIGNS)?,
        wrap: match fields.take_raw("wrap") {
            None => None,
            Some(Json::Null) => Some(None),
            Some(Json::Number(width)) => Some(Some(
                width
                    .as_u64()
                    .and_then(|width| u32::try_from(width).ok())
                    .filter(|width| *width > 0)
                    .ok_or_else(|| format!("`wrap` takes a width in px or null, not {width}"))?,
            )),
            Some(other) => return Err(format!("`wrap` takes a width in px or null, not {other}")),
        },
        letter_spacing: fields.number("letter_spacing")?,
        line_spacing: fields.number("line_spacing")?,
        outlines: fields
            .array("outlines")?
            .map(|outlines| outlines.into_iter().map(stroke).collect::<Parsed<Vec<_>>>())
            .transpose()?,
        shadow: match fields.take_raw("shadow") {
            None => None,
            Some(Json::Null) => Some(None),
            Some(value) => Some(Some(shadow(value)?)),
        },
        band: match fields.take_raw("band") {
            None => None,
            Some(Json::Null) => Some(None),
            Some(value) => Some(Some(band(value)?)),
        },
    })
}

fn shadow(value: Json) -> Parsed<ShadowLook> {
    let mut fields = Fields::of(value, &["color", "offset", "blur"], "a shadow")?;
    let shadow = ShadowLook {
        color: fields.color("color")?.ok_or("a shadow needs `color`")?,
        offset: fields.point("offset")?.unwrap_or_default(),
        blur: fields.number("blur")?.unwrap_or(0.0).max(0.0),
    };
    fields.finish()?;
    Ok(shadow)
}

fn band(value: Json) -> Parsed<BandLook> {
    let mut fields = Fields::of(value, &["color", "padding", "radius"], "a band")?;
    let band = BandLook {
        color: fields.color("color")?.ok_or("a band needs `color`")?,
        padding: fields.number("padding")?.unwrap_or(0.0).max(0.0),
        radius: fields.number("radius")?.unwrap_or(0.0).max(0.0),
    };
    fields.finish()?;
    Ok(band)
}

fn shape_look(fields: &mut Fields, with_kind: bool) -> Parsed<ShapeLook> {
    Ok(ShapeLook {
        shape: match with_kind {
            true => fields.choice("shape", &SHAPES)?,
            false => None,
        },
        width: fields.number("width")?,
        height: fields.number("height")?,
        corner: fields.number("corner")?,
        sides: fields
            .whole("sides")?
            .map(|sides| u32::try_from(sides).map_err(|_| "too many sides".to_owned()))
            .transpose()?,
        points: fields
            .whole("points")?
            .map(|points| u32::try_from(points).map_err(|_| "too many points".to_owned()))
            .transpose()?,
        fill: fields.optional_color("fill")?,
        stroke: match fields.take_raw("stroke") {
            None => None,
            Some(Json::Null) => Some(None),
            Some(Json::String(none)) if none == "none" => Some(None),
            Some(value) => Some(Some(stroke(value)?)),
        },
    })
}

fn region_look(fields: &mut Fields, sized: Option<&ShapeLook>) -> Parsed<RegionLook> {
    let area = fields.text("area")?;
    let (whole, kind) = match area.as_deref() {
        None => (None, None),
        Some("whole") => (Some(true), None),
        Some(shape) => (Some(false), Some(SHAPES.find(shape)?)),
    };
    let shape = match sized {
        Some(sized) => ShapeLook {
            shape: kind,
            width: sized.width,
            height: sized.height,
            corner: sized.corner,
            ..ShapeLook::default()
        },
        None => ShapeLook {
            shape: kind,
            width: fields.number("width")?,
            height: fields.number("height")?,
            corner: fields.number("corner")?,
            ..ShapeLook::default()
        },
    };
    Ok(RegionLook {
        whole,
        shape,
        feather: fields.number("feather")?,
        invert: fields.flag("invert")?,
    })
}

fn camera_look(fields: &mut Fields, zoom: bool) -> Parsed<CameraLook> {
    Ok(CameraLook {
        interest: fields.point("interest")?,
        dolly: fields.number("dolly")?,
        zoom: match zoom {
            true => percent(fields, "zoom")?,
            false => None,
        },
        roll: fields.number("roll")?,
        pan: fields.number("pan")?,
        tilt: fields.number("tilt")?,
        angle: fields.number("angle")?,
    })
}

pub(crate) fn item(op: &str, fields: &mut Fields) -> Parsed<Step> {
    let step = match op {
        "text" => ItemStep::Text {
            timing: timing(fields)?,
            look: text_look(fields)?,
            place: place(fields)?,
        },
        "shape" => ItemStep::Shape {
            timing: timing(fields)?,
            look: shape_look(fields, true)?,
            place: place(fields)?,
        },
        "line" => ItemStep::Line {
            timing: timing(fields)?,
            from: fields.point("from")?.ok_or("give `from`")?,
            to: fields.point("to")?.ok_or("give `to`")?,
            stroke: Stroke {
                color: fields.color("color")?.unwrap_or(rikka_types::Color::WHITE),
                width: fields.number("width")?.unwrap_or(6.0).max(0.5),
            },
            arrow: fields.flag("arrow")?.unwrap_or(false),
        },
        "range" => ItemStep::Range {
            timing: timing(fields)?,
            look: region_look(fields, None)?,
            effect: match fields.text("effect")? {
                None => None,
                Some(name) => Some(rikka_assist_effects::named(
                    &name,
                    fields.object("params")?.unwrap_or_default(),
                )?),
            },
            place: place(fields)?,
        },
        "camera" => ItemStep::Camera {
            timing: timing(fields)?,
            look: camera_look(fields, true)?,
        },
        "set" => {
            let clip = fields.needed_clip("clip")?;
            let text = text_look(fields)?;
            let shape = shape_look(fields, true)?;
            let region = region_look(fields, Some(&shape))?;
            ItemStep::Set {
                clip,
                place: place(fields)?,
                text,
                shape,
                footage: FootageLook {
                    radius: fields.number("radius")?,
                    flip_horizontal: fields.flag("flip_horizontal")?,
                    flip_vertical: fields.flag("flip_vertical")?,
                },
                region,
                camera: camera_look(fields, false)?,
            }
        }
        _ => ItemStep::Captions {
            captions: fields
                .array("lines")?
                .ok_or("give `lines`")?
                .into_iter()
                .enumerate()
                .map(|(index, line)| {
                    caption(line).map_err(|reason| format!("line {}: {reason}", index + 1))
                })
                .collect::<Parsed<Vec<_>>>()?,
            layer: fields.layer("layer")?,
            look: text_look(fields)?,
            place: place(fields)?,
        },
    };
    Ok(Step::Item(Box::new(step)))
}

fn caption(value: Json) -> Parsed<Caption> {
    let mut fields = Fields::of(value, &["text", "from", "to"], "a caption line")?;
    let caption = Caption {
        text: fields.needed_text("text")?,
        from: fields.needed_time("from")?,
        to: fields.needed_time("to")?,
    };
    fields.finish()?;
    Ok(caption)
}

fn slot(fields: &mut Fields, name: &str) -> Parsed<usize> {
    match fields.whole(name)? {
        Some(slot) if slot >= 1 => Ok(slot as usize - 1),
        Some(_) => Err(format!("`{name}` counts from 1")),
        None => Err(format!("give `{name}`, counting from 1")),
    }
}

pub(crate) fn effect(op: &str, fields: &mut Fields) -> Parsed<Step> {
    let step = match op {
        "add" => EffectStep::Add {
            clips: fields.needed_clips("clips")?,
            effect: rikka_assist_effects::named(
                &fields.needed_text("effect")?,
                fields.object("params")?.unwrap_or_default(),
            )?,
        },
        "set" => {
            let clip = fields.needed_clip("clip")?;
            let slot = slot(fields, "slot")?;
            let params = fields.object("params")?.ok_or("give `params`")?;
            let retune = match params.contains_key(rikka_assist_effects::TABLE) {
                true => Retune::Lookup(rikka_assist_effects::effect(Kind::ColorLookup, params)?),
                false => Retune::Settings(params),
            };
            EffectStep::Set { clip, slot, retune }
        }
        "remove" => EffectStep::Remove {
            clip: fields.needed_clip("clip")?,
            slot: slot(fields, "slot")?,
        },
        "move" => EffectStep::Move {
            clip: fields.needed_clip("clip")?,
            slot: slot(fields, "slot")?,
            to: slot(fields, "to")?,
        },
        "enable" => EffectStep::Enable {
            clip: fields.needed_clip("clip")?,
            slot: slot(fields, "slot")?,
            on: fields.flag("on")?.ok_or("give `on`")?,
        },
        _ => EffectStep::Clear {
            clips: fields.needed_clips("clips")?,
        },
    };
    Ok(Step::Effect(step))
}

fn key(value: Json) -> Parsed<KeyOrder> {
    let mut fields = Fields::of(value, &["at", "value", "ease"], "a key")?;
    let key = KeyOrder {
        at: fields.needed_time("at")?,
        value: match fields.take_raw("value") {
            None | Some(Json::Null) => None,
            Some(Json::Number(number)) => Some(KeyValue::Number(
                number
                    .as_f64()
                    .filter(|value| value.is_finite())
                    .ok_or("`value` is no finite number")? as f32,
            )),
            Some(value @ Json::Array(_)) => Some(KeyValue::Point(point(&value)?)),
            Some(value @ Json::String(_)) => Some(KeyValue::Color(color(&value)?)),
            Some(other) => {
                return Err(format!(
                    "`value` takes a number, [x, y] or #rrggbb, not {other}"
                ));
            }
        },
        ease: fields.choice("ease", &INTERPOLATIONS)?,
    };
    fields.finish()?;
    Ok(key)
}

pub(crate) fn animate(op: &str, fields: &mut Fields) -> Parsed<Step> {
    let step = match op {
        "key" => AnimateStep::Key {
            clip: fields.needed_clip("clip")?,
            property: fields.needed_text("property")?,
            keys: fields
                .array("keys")?
                .ok_or("give `keys`")?
                .into_iter()
                .enumerate()
                .map(|(index, value)| {
                    key(value).map_err(|reason| format!("key {}: {reason}", index + 1))
                })
                .collect::<Parsed<Vec<_>>>()?,
        },
        "unkey" => AnimateStep::Unkey {
            clip: fields.needed_clip("clip")?,
            property: fields.needed_text("property")?,
            at: fields.time("at")?,
        },
        "tween" => AnimateStep::Tween {
            clip: fields.needed_clip("clip")?,
            on: fields.flag("on")?,
            ease: fields.choice("ease", &EASINGS)?,
            reverse: fields.flag("reverse")?.unwrap_or(false),
        },
        _ => {
            let clip = fields.needed_clip("clip")?;
            let way = match fields.needed_text("way")?.as_str() {
                "in" => Way::In,
                "out" => Way::Out,
                "loop" => Way::Loop,
                other => return Err(format!("\"{other}\" is no way; use `in`, `out` or `loop`")),
            };
            let kind = fields.needed_text("kind")?;
            let choice = match (way, kind.as_str()) {
                (_, "none") => PresetChoice::None,
                (Way::Loop, kind) => PresetChoice::Repeat(LOOPS.find(kind)?),
                (Way::In | Way::Out, kind) => PresetChoice::Enter(ANIMATIONS.find(kind)?),
            };
            AnimateStep::Preset {
                clip,
                way,
                choice,
                length: fields.length("length")?,
                ease: fields.choice("ease", &EASINGS)?,
                strength: percent(fields, "strength")?,
                direction: fields.choice("direction", &DIRECTIONS)?,
                letters: match fields.take_raw("letters") {
                    None => None,
                    Some(Json::Bool(false) | Json::Null) => Some(None),
                    Some(Json::Bool(true)) => Some(Some(video_editor_project::Letters::DELAY)),
                    Some(Json::Number(delay)) => Some(Some(
                        delay
                            .as_f64()
                            .filter(|delay| *delay >= 0.0)
                            .ok_or("`letters` takes a delay in frames")?
                            as f32,
                    )),
                    Some(other) => {
                        return Err(format!(
                            "`letters` takes true, false or a delay in frames, not {other}"
                        ));
                    }
                },
            }
        }
    };
    Ok(Step::Animate(step))
}

pub(crate) fn transition(op: &str, fields: &mut Fields) -> Parsed<Step> {
    let step = match op {
        "set" => TransitionStep::Set {
            clip: fields.needed_clip("clip")?,
            edge: fields.needed_choice("edge", &crate::vocabulary::EDGES)?,
            kind: fields.needed_choice("kind", &TRANSITIONS)?,
            length: fields.length("length")?,
            align: fields.choice("align", &ALIGNMENTS)?,
            direction: fields.choice("direction", &DIRECTIONS)?,
            ease: fields.choice("ease", &EASINGS)?,
            tuning: TransitionTuning {
                amount: fields.number("amount")?,
                softness: fields.number("softness")?,
                blur: fields.number("blur")?,
                size: fields.number("size")?,
                shutter: fields.number("shutter")?,
                tint: fields.color("tint")?,
            },
            sound: fields.flag("sound")?,
        },
        _ => TransitionStep::Remove {
            clip: fields.needed_clip("clip")?,
            edge: fields.needed_choice("edge", &EDGES)?,
        },
    };
    Ok(Step::Transition(step))
}

pub(crate) fn sound(op: &str, fields: &mut Fields) -> Parsed<Step> {
    let step = match op {
        "level" => SoundStep::Level {
            targets: fields.targets()?,
            volume: percent(fields, "volume")?,
            pan: percent(fields, "pan")?,
            mute: fields.flag("mute")?,
            fade_in: fields.length("fade_in")?,
            fade_out: fields.length("fade_out")?,
            shape: fields.choice("shape", &FADE_SHAPES)?,
        },
        "normalize" => SoundStep::Normalize {
            clips: fields.needed_clips("clips")?,
            lufs: fields.number("lufs")?.unwrap_or(DEFAULT_LUFS),
        },
        _ => SoundStep::Duck {
            clips: fields.needed_clips("clips")?,
            under: match (fields.clips("under")?, fields.array("under_layers")?) {
                (Some(clips), None) => Ducking::Clips(clips),
                (None, Some(layers)) => Ducking::Layers(
                    layers
                        .iter()
                        .map(|layer| {
                            layer
                                .as_u64()
                                .map(|layer| layer as usize)
                                .ok_or_else(|| format!("{layer} is no layer number"))
                        })
                        .collect::<Parsed<Vec<_>>>()?,
                ),
                _ => return Err("give `under` clips or `under_layers`, one of them".to_owned()),
            },
            by: fields.number("by")?.unwrap_or(DEFAULT_DUCK),
            ramp: fields
                .length("ramp")?
                .unwrap_or(Length::Seconds(DEFAULT_RAMP)),
        },
    };
    Ok(Step::Sound(step))
}

fn marker_look(fields: &mut Fields) -> Parsed<MarkerLook> {
    Ok(MarkerLook {
        length: fields.length("length")?,
        name: fields.text("name")?,
        note: fields.text("note")?,
        color: fields.choice("color", &MARKER_COLORS)?,
    })
}

pub(crate) fn marker(op: &str, fields: &mut Fields) -> Parsed<Step> {
    let step = match op {
        "add" => MarkerStep::Add {
            clip: fields.clip("clip")?,
            at: fields.time("at")?.unwrap_or(Time::Playhead),
            look: marker_look(fields)?,
        },
        "set" => MarkerStep::Set {
            clip: fields.clip("clip")?,
            marker: fields.whole("marker")?.ok_or("give `marker`")?,
            at: fields.time("at")?,
            look: marker_look(fields)?,
        },
        "remove" => MarkerStep::Remove {
            clip: fields.clip("clip")?,
            marker: fields.whole("marker")?.ok_or("give `marker`")?,
        },
        "clear" => MarkerStep::Clear {
            clip: fields.clip("clip")?,
        },
        "mark_in" => MarkerStep::MarkIn(fields.time("at")?.unwrap_or(Time::Playhead)),
        "mark_out" => MarkerStep::MarkOut(fields.time("at")?.unwrap_or(Time::Playhead)),
        _ => MarkerStep::ClearMarks,
    };
    Ok(Step::Marker(step))
}
