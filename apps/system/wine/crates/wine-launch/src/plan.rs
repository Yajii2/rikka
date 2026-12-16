use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use md5::{Digest, Md5};
use wine_bottles::{Bottle, Display, Overlay};
use wine_runners::{Requirement, Runner};
use wine_runtime::InstalledRuntime;

use crate::error::{Error, Result};
use crate::host::{Host, Ntsync};

const DEFAULT_GAME: &str = "umu-default";
const WAIT_AND_RUN: &str = "waitforexitandrun";
const RUN: &str = "run";
const SHADER_CACHE_SIZE: &str = "10G";
const CHROMIUM_MARKERS: [&str; 3] = ["icudtl.dat", "libcef.dll", "resources/app.asar"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Configuration,
    RegistryEditor,
    TaskManager,
    CommandPrompt,
    Explorer,
    ControlPanel,
    Uninstaller,
}

impl Tool {
    pub const ALL: [Tool; 7] = [
        Tool::Configuration,
        Tool::RegistryEditor,
        Tool::TaskManager,
        Tool::CommandPrompt,
        Tool::Explorer,
        Tool::ControlPanel,
        Tool::Uninstaller,
    ];

    fn command(self) -> &'static [&'static str] {
        match self {
            Tool::Configuration => &["winecfg"],
            Tool::RegistryEditor => &["regedit"],
            Tool::TaskManager => &["taskmgr"],
            Tool::CommandPrompt => &["wineconsole", "cmd"],
            Tool::Explorer => &["explorer"],
            Tool::ControlPanel => &["control"],
            Tool::Uninstaller => &["uninstaller"],
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Tool::Configuration => "configuration",
            Tool::RegistryEditor => "registry-editor",
            Tool::TaskManager => "task-manager",
            Tool::CommandPrompt => "command-prompt",
            Tool::Explorer => "explorer",
            Tool::ControlPanel => "control-panel",
            Tool::Uninstaller => "uninstaller",
        }
    }

    #[must_use]
    pub fn named(name: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|tool| tool.name() == name)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Program {
        executable: PathBuf,
        arguments: Vec<String>,
        working_dir: Option<PathBuf>,
    },
    Tool(Tool),
    Winetricks(Vec<String>),
    Prepare,
}

impl Target {
    fn embeds_chromium(&self) -> bool {
        let Target::Program { executable, .. } = self else {
            return false;
        };
        executable.parent().is_some_and(|folder| {
            CHROMIUM_MARKERS
                .iter()
                .any(|marker| folder.join(marker).is_file())
        })
    }
}

#[derive(Debug)]
pub struct Launch<'a> {
    pub bottle: &'a Bottle,
    pub runner: &'a Runner,
    pub runtime: Option<&'a InstalledRuntime>,
    pub host: &'a Host,
    pub target: Target,
    pub joins_running: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub environment: Vec<(String, String)>,
    pub working_dir: PathBuf,
}

impl Plan {
    pub fn new(launch: &Launch<'_>) -> Result<Plan> {
        let bottle = launch.bottle;
        let runner = launch.runner;
        let environment = launch.host.environment.clone().ok_or(Error::HostMissing)?;
        let verb = match launch.joins_running {
            true => RUN,
            false => WAIT_AND_RUN,
        };
        let mut arguments = Vec::new();
        let runtime = match &runner.requirement {
            Requirement::Unsupported(app_id) => {
                return Err(Error::UnsupportedRunner(app_id.clone()));
            }
            Requirement::Host => None,
            Requirement::Runtime(id) => {
                let runtime = launch.runtime.filter(|runtime| runtime.id == *id);
                let runtime = runtime.ok_or(Error::RuntimeMissing(*id))?;
                arguments.push(runtime.entry_point().display().to_string());
                arguments.push(format!("--verb={verb}"));
                arguments.push("--".to_owned());
                Some(runtime)
            }
        };
        arguments.extend(runner.command(verb));
        let prefix = bottle.prefix();
        let (exe, rest, working_dir, install_path) = match &launch.target {
            Target::Program {
                executable,
                arguments,
                working_dir,
            } => {
                let folder = executable
                    .parent()
                    .filter(|_| executable.is_absolute())
                    .map(Path::to_path_buf);
                (
                    executable.display().to_string(),
                    arguments.clone(),
                    working_dir
                        .clone()
                        .or_else(|| folder.clone())
                        .unwrap_or_else(|| prefix.clone()),
                    folder,
                )
            }
            Target::Tool(tool) => {
                let mut words = tool.command().iter().map(|word| (*word).to_owned());
                let exe = words.next().unwrap_or_default();
                (exe, words.collect(), prefix.clone(), None)
            }
            Target::Winetricks(verbs) => {
                let winetricks = runner.winetricks().ok_or(Error::NoWinetricks)?;
                let folder = winetricks
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| prefix.clone());
                let mut rest = vec!["-q".to_owned()];
                rest.extend(verbs.iter().cloned());
                (winetricks.display().to_string(), rest, folder, None)
            }
            Target::Prepare => (
                "wineboot".to_owned(),
                vec!["-u".to_owned()],
                prefix.clone(),
                None,
            ),
        };
        arguments.push(exe.clone());
        arguments.extend(rest);

        let game = bottle
            .config
            .game_id
            .clone()
            .filter(|id| id.starts_with("umu-"))
            .unwrap_or_else(|| DEFAULT_GAME.to_owned());
        let app_id = game.trim_start_matches("umu-").to_owned();
        let prefix_text = prefix.display().to_string();
        let tool_paths = match runtime {
            Some(runtime) => format!("{}:{}", runner.path.display(), runtime.path.display()),
            None => runner.path.display().to_string(),
        };
        let shaders = bottle.shader_cache();
        let mut env = Variables::default();
        env.set("WINEPREFIX", &prefix_text);
        env.set("STEAM_COMPAT_DATA_PATH", &prefix_text);
        env.set("STEAM_COMPAT_CLIENT_INSTALL_PATH", "");
        env.set(
            "STEAM_COMPAT_SHADER_PATH",
            &prefix.join("shadercache").display().to_string(),
        );
        env.set(
            "STEAM_COMPAT_APP_ID",
            &rikka_types::hex::encode(Md5::digest(prefix_text.as_bytes())),
        );
        env.set("STEAM_COMPAT_TOOL_PATHS", &tool_paths);
        env.set("STEAM_COMPAT_MOUNTS", &tool_paths);
        env.set(
            "STEAM_COMPAT_INSTALL_PATH",
            &install_path
                .as_deref()
                .map(|path| path.display().to_string())
                .unwrap_or_default(),
        );
        if let Some(library) = install_path.as_deref().and_then(mount_root) {
            env.set("STEAM_COMPAT_LIBRARY_PATHS", &library.display().to_string());
        }
        env.set("PROTONPATH", &runner.path.display().to_string());
        env.set("PROTON_VERB", verb);
        env.set("EXE", &exe);
        env.set("GAMEID", &game);
        env.set("UMU_ID", &game);
        env.set("SteamAppId", &app_id);
        env.set("SteamGameId", &app_id);
        env.set(
            "PROTON_CRASH_REPORT_DIR",
            &bottle.logs().join("crashes").display().to_string(),
        );
        if matches!(launch.target, Target::Winetricks(_)) {
            env.set("WINETRICKS_SUPER_QUIET", "1");
        }

        let settings = &bottle.config.settings;
        env.set("PROTON_USE_WOW64", "1");
        env.set("PROTON_NO_ESYNC", "1");
        env.set("PROTON_NO_FSYNC", "1");
        if launch.host.ntsync == Ntsync::Available {
            env.set("PROTON_USE_NTSYNC", "1");
        } else {
            env.set("PROTON_NO_NTSYNC", "1");
        }
        if settings.display == Display::Wayland
            && runner.capabilities.wayland
            && launch.host.wayland
            && !launch.target.embeds_chromium()
        {
            env.set("PROTON_ENABLE_WAYLAND", "1");
        }
        if let Some(language) = settings.language {
            let locale = language.locale();
            env.set("LANG", locale);
            env.set("LC_ALL", locale);
            env.set("HOST_LC_ALL", locale);
        }
        if !settings.hdr {
            env.set("PROTON_ENABLE_HDR", "0");
            env.set("DXVK_NO_HDR", "1");
        }
        if let Some(limit) = settings.frame_limit.filter(|limit| *limit > 0) {
            env.set("DXVK_FRAME_RATE", &limit.to_string());
            env.set("VKD3D_FRAME_RATE", &limit.to_string());
        }
        match settings.overlay {
            Overlay::Off => {}
            Overlay::Frames => {
                env.set("MANGOHUD", "1");
                env.set("MANGOHUD_CONFIG", "preset=1");
            }
            Overlay::Detailed => {
                env.set("MANGOHUD", "1");
                env.set("MANGOHUD_CONFIG", "preset=3");
            }
        }
        for (enabled, name) in [
            (settings.upscalers.dlss, "PROTON_DLSS_UPGRADE"),
            (settings.upscalers.fsr4, "PROTON_FSR4_UPGRADE"),
            (settings.upscalers.xess, "PROTON_XESS_UPGRADE"),
        ] {
            if enabled {
                env.set(name, "1");
            }
        }
        if settings.detailed_log {
            env.set("PROTON_LOG", "1");
            env.set("PROTON_LOG_DIR", &bottle.logs().display().to_string());
        }
        env.set(
            "MESA_SHADER_CACHE_DIR",
            &shaders.join("mesa").display().to_string(),
        );
        env.set("MESA_SHADER_CACHE_MAX_SIZE", SHADER_CACHE_SIZE);
        env.set("__GL_SHADER_DISK_CACHE", "1");
        env.set(
            "__GL_SHADER_DISK_CACHE_PATH",
            &shaders.join("nvidia").display().to_string(),
        );
        env.set("__GL_SHADER_DISK_CACHE_SKIP_CLEANUP", "1");
        for variable in &settings.environment {
            let name = variable.name.trim();
            if !name.is_empty() && !name.contains(['=', '\0']) {
                env.set(name, &variable.value);
            }
        }
        Ok(Plan {
            program: environment,
            arguments,
            environment: env.0,
            working_dir,
        })
    }

    #[must_use]
    pub fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command
            .args(&self.arguments)
            .current_dir(&self.working_dir)
            .env_remove("WINEARCH")
            .env_remove("WINELOADER")
            .env_remove("WINESERVER")
            .envs(self.environment.iter().map(|(name, value)| (name, value)));
        command
    }
}

#[derive(Default)]
struct Variables(Vec<(String, String)>);

impl Variables {
    fn set(&mut self, name: &str, value: &str) {
        self.0.retain(|(known, _)| known != name);
        self.0.push((name.to_owned(), value.to_owned()));
    }
}

fn mount_root(path: &Path) -> Option<PathBuf> {
    let device = std::fs::metadata(path).ok()?.dev();
    let mut root = path.to_path_buf();
    for ancestor in path.ancestors().skip(1) {
        match std::fs::metadata(ancestor) {
            Ok(metadata) if metadata.dev() == device => root = ancestor.to_path_buf(),
            _ => break,
        }
    }
    (root.parent().is_some()).then_some(root)
}

#[must_use]
pub fn split_arguments(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            '\\' if chars.peek() == Some(&'"') => {
                word.push('"');
                chars.next();
                started = true;
            }
            ch if ch.is_whitespace() && !quoted => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            ch => {
                word.push(ch);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}
