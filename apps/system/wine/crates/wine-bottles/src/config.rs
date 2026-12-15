use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Game,
    Application,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Display {
    Wayland,
    X11,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowsVersion {
    Windows11,
    Windows10,
    Windows81,
    Windows7,
}

impl WindowsVersion {
    pub const ALL: [WindowsVersion; 4] = [
        WindowsVersion::Windows11,
        WindowsVersion::Windows10,
        WindowsVersion::Windows81,
        WindowsVersion::Windows7,
    ];

    #[must_use]
    pub fn wine_name(self) -> &'static str {
        match self {
            WindowsVersion::Windows11 => "win11",
            WindowsVersion::Windows10 => "win10",
            WindowsVersion::Windows81 => "win81",
            WindowsVersion::Windows7 => "win7",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Overlay {
    Off,
    Frames,
    Detailed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DllMode {
    Native,
    Builtin,
    NativeThenBuiltin,
    BuiltinThenNative,
    Disabled,
}

impl DllMode {
    pub const ALL: [DllMode; 5] = [
        DllMode::NativeThenBuiltin,
        DllMode::Native,
        DllMode::BuiltinThenNative,
        DllMode::Builtin,
        DllMode::Disabled,
    ];

    #[must_use]
    pub fn wine_value(self) -> &'static str {
        match self {
            DllMode::Native => "native",
            DllMode::Builtin => "builtin",
            DllMode::NativeThenBuiltin => "native,builtin",
            DllMode::BuiltinThenNative => "builtin,native",
            DllMode::Disabled => "",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DllOverride {
    pub name: String,
    pub mode: DllMode,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variable {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Upscalers {
    pub dlss: bool,
    pub fsr4: bool,
    pub xess: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub display: Display,
    pub windows_version: WindowsVersion,
    pub performance_mode: bool,
    pub hdr: bool,
    pub frame_limit: Option<u32>,
    pub overlay: Overlay,
    pub upscalers: Upscalers,
    pub dll_overrides: Vec<DllOverride>,
    pub environment: Vec<Variable>,
    pub detailed_log: bool,
}

impl Settings {
    #[must_use]
    pub fn for_kind(kind: Kind) -> Settings {
        Settings {
            display: Display::Wayland,
            windows_version: WindowsVersion::Windows11,
            performance_mode: kind == Kind::Game,
            hdr: true,
            frame_limit: None,
            overlay: Overlay::Off,
            upscalers: Upscalers::default(),
            dll_overrides: Vec::new(),
            environment: Vec::new(),
            detailed_log: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProgramOrigin {
    Added,
    StartMenu,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Program {
    pub id: String,
    pub name: String,
    pub executable: String,
    pub arguments: String,
    pub working_dir: Option<String>,
    pub origin: ProgramOrigin,
    pub hidden: bool,
    pub in_launcher: bool,
    pub play_seconds: u64,
    pub last_played: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BottleConfig {
    pub name: String,
    pub kind: Kind,
    pub runner: String,
    pub created: i64,
    pub game_id: Option<String>,
    pub settings: Settings,
    pub programs: Vec<Program>,
    pub applied_overrides: Vec<String>,
}

impl BottleConfig {
    #[must_use]
    pub fn program(&self, id: &str) -> Option<&Program> {
        self.programs.iter().find(|program| program.id == id)
    }

    pub fn program_mut(&mut self, id: &str) -> Option<&mut Program> {
        self.programs.iter_mut().find(|program| program.id == id)
    }

    pub(crate) fn unique_program_id(&self, name: &str) -> String {
        unique(&slug(name, "program"), |candidate| {
            self.program(candidate).is_some()
        })
    }
}

pub(crate) fn slug(name: &str, fallback: &str) -> String {
    let mut out = String::new();
    for ch in name.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let trimmed = out.trim_end_matches('-');
    match trimmed.is_empty() {
        true => fallback.to_owned(),
        false => trimmed.chars().take(48).collect(),
    }
}

pub(crate) fn unique(base: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|index| format!("{base}-{index}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| base.to_owned())
}
