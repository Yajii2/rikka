use rikka_assist::{Effect, KitTool};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Tool {
    Project,
    Media,
    Shots,
    Listen,
    View,
    Edit,
    Items,
    Effects,
    Animate,
    Transitions,
    Sound,
    Markers,
    Settings,
    History,
    Save,
    Open,
    New,
    Export,
}

macro_rules! kit_tool {
    ($stem:literal, $effect:ident, [$($gist:literal),*]) => {
        KitTool {
            stem: $stem,
            effect: Effect::$effect,
            document: include_str!(concat!("../../../prompts/tools/", $stem, ".md")),
            gist: &[$($gist),*],
        }
    };
}

pub(crate) static TOOLS: [KitTool; 18] = [
    kit_tool!("project", ReadOnly, ["clip"]),
    kit_tool!("media", ReadOnly, ["paths"]),
    kit_tool!("shots", ReadOnly, ["media"]),
    kit_tool!("listen", ReadOnly, ["source"]),
    kit_tool!("view", ReadOnly, ["source", "at"]),
    kit_tool!("edit", Additive, ["name", "steps[].op"]),
    kit_tool!("items", Additive, ["name", "steps[].op"]),
    kit_tool!("effects", Additive, ["name", "steps[].op"]),
    kit_tool!("animate", Additive, ["name", "steps[].op"]),
    kit_tool!("transitions", Additive, ["name", "steps[].kind"]),
    kit_tool!("sound", Additive, ["name", "steps[].op"]),
    kit_tool!("markers", Additive, ["name", "steps[].op"]),
    kit_tool!("settings", Additive, ["name"]),
    kit_tool!("history", Additive, ["action"]),
    kit_tool!("save", Destructive, ["path"]),
    kit_tool!("open", Destructive, ["path"]),
    kit_tool!("new", Destructive, []),
    kit_tool!("export", Destructive, ["target", "path"]),
];

impl Tool {
    pub(crate) const ALL: [Tool; 18] = [
        Tool::Project,
        Tool::Media,
        Tool::Shots,
        Tool::Listen,
        Tool::View,
        Tool::Edit,
        Tool::Items,
        Tool::Effects,
        Tool::Animate,
        Tool::Transitions,
        Tool::Sound,
        Tool::Markers,
        Tool::Settings,
        Tool::History,
        Tool::Save,
        Tool::Open,
        Tool::New,
        Tool::Export,
    ];

    pub(crate) fn stem(self) -> &'static str {
        TOOLS[self as usize].stem
    }
}
