pub(crate) type Ops = [(&'static str, &'static [&'static str])];

const TIMING: [&str; 4] = ["at", "until", "length", "layer"];
const PLACE: [&str; 10] = [
    "position", "anchor", "zoom", "aspect", "rotation", "opacity", "three_d", "depth", "tilt_x",
    "tilt_y",
];
const TEXT: [&str; 13] = [
    "text",
    "font",
    "size",
    "weight",
    "italic",
    "color",
    "align",
    "wrap",
    "letter_spacing",
    "line_spacing",
    "outlines",
    "shadow",
    "band",
];
const SHAPE: [&str; 8] = [
    "shape", "width", "height", "corner", "sides", "points", "fill", "stroke",
];
const CAMERA: [&str; 7] = ["interest", "dolly", "zoom", "roll", "pan", "tilt", "angle"];

macro_rules! joined {
    ($($part:expr),+ $(,)?) => {{
        const LENGTH: usize = 0 $(+ $part.len())+;
        const JOINED: [&str; LENGTH] = {
            let mut joined = [""; LENGTH];
            let mut at = 0;
            $(
                let part = $part;
                let mut index = 0;
                while index < part.len() {
                    joined[at] = part[index];
                    at += 1;
                    index += 1;
                }
            )+
            joined
        };
        &JOINED
    }};
}

pub(crate) static EDITS: &Ops = &[
    ("lay", &["excerpts", "at", "layer", "placing"]),
    ("move", &["clips", "by", "to", "layers", "alone"]),
    ("trim", &["clips", "edge", "by", "to", "ripple", "alone"]),
    ("roll", &["clips", "edge", "by", "to", "alone"]),
    ("slip", &["clips", "by", "alone"]),
    ("slide", &["clips", "by", "alone"]),
    ("split", &["clips", "at", "alone"]),
    ("delete", &["clips", "ripple", "alone"]),
    ("extract", &["spans"]),
    ("speed", &["clips", "percent", "alone"]),
    ("detach", &["clips"]),
    ("link", &["clips"]),
    ("unlink", &["clips"]),
    ("layer", &["layer", "shown", "locked"]),
];

pub(crate) static ITEMS: &Ops = &[
    ("text", joined!(TIMING, TEXT, PLACE)),
    ("shape", joined!(TIMING, SHAPE, PLACE)),
    (
        "line",
        joined!(TIMING, ["from", "to", "color", "width", "arrow"]),
    ),
    (
        "range",
        joined!(
            TIMING,
            [
                "area", "width", "height", "corner", "feather", "invert", "effect", "params"
            ],
            PLACE
        ),
    ),
    ("camera", joined!(TIMING, CAMERA)),
    (
        "set",
        joined!(
            ["clip"],
            TEXT,
            SHAPE,
            PLACE,
            [
                "radius",
                "flip_horizontal",
                "flip_vertical",
                "area",
                "feather",
                "invert"
            ],
            ["interest", "dolly", "roll", "pan", "tilt", "angle"]
        ),
    ),
    ("captions", joined!(["lines", "layer"], TEXT, PLACE)),
];

pub(crate) static EFFECTS: &Ops = &[
    ("add", &["clips", "effect", "params"]),
    ("set", &["clip", "slot", "params"]),
    ("remove", &["clip", "slot"]),
    ("move", &["clip", "slot", "to"]),
    ("enable", &["clip", "slot", "on"]),
    ("clear", &["clips"]),
];

pub(crate) static ANIMATIONS: &Ops = &[
    ("key", &["clip", "property", "keys"]),
    ("unkey", &["clip", "property", "at"]),
    ("tween", &["clip", "on", "ease", "reverse"]),
    (
        "preset",
        &[
            "clip",
            "way",
            "kind",
            "length",
            "ease",
            "strength",
            "direction",
            "letters",
        ],
    ),
];

pub(crate) static TRANSITIONS: &Ops = &[
    (
        "set",
        &[
            "clip",
            "edge",
            "kind",
            "length",
            "align",
            "direction",
            "ease",
            "amount",
            "softness",
            "blur",
            "size",
            "shutter",
            "tint",
            "sound",
        ],
    ),
    ("remove", &["clip", "edge"]),
];

pub(crate) static SOUNDS: &Ops = &[
    (
        "level",
        &[
            "clips", "volume", "pan", "mute", "fade_in", "fade_out", "shape", "alone",
        ],
    ),
    ("normalize", &["clips", "lufs"]),
    ("duck", &["clips", "under", "under_layers", "by", "ramp"]),
];

pub(crate) static MARKERS: &Ops = &[
    ("add", &["clip", "at", "length", "name", "note", "color"]),
    (
        "set",
        &["clip", "marker", "at", "length", "name", "note", "color"],
    ),
    ("remove", &["clip", "marker"]),
    ("clear", &["clip"]),
    ("mark_in", &["at"]),
    ("mark_out", &["at"]),
    ("clear_marks", &[]),
];

pub(crate) fn names(ops: &Ops) -> Vec<&'static str> {
    ops.iter().map(|(name, _)| *name).collect()
}

pub(crate) fn fields(ops: &Ops) -> Vec<&'static str> {
    let mut all: Vec<&'static str> = ops
        .iter()
        .flat_map(|(_, fields)| fields.iter().copied())
        .collect();
    all.sort_unstable();
    all.dedup();
    all
}

pub(crate) fn known(ops: &Ops, op: &str) -> Option<&'static [&'static str]> {
    ops.iter()
        .find(|(name, _)| *name == op)
        .map(|(_, fields)| *fields)
}
