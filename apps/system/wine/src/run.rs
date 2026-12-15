use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::SystemTime;

use rikka_notify::{Icon, Notification, Notifications, Urgency};
use wine_bottles::{Bottle, Kind};
use wine_launch::{
    Host, Launch, Plan, Purpose, RunRecord, Target, Tool, prune_logs, split_arguments, supervise,
};
use wine_runners::{GameDatabase, Requirement};

use crate::services::{Services, installed_program, own_program};

const KEPT_LOGS: usize = 10;
const PERFORMANCE_REASON: &str = "Running a Windows game";
const DESKTOP_ENTRY: &str = "rikka-wine";
const INSTALLER: &str = "msiexec";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Invocation {
    Program(String),
    Executable {
        path: PathBuf,
        arguments: Vec<String>,
    },
    Tool(Tool),
    Winetricks(Vec<String>),
    Prepare,
}

impl Invocation {
    fn arguments(&self) -> Vec<String> {
        match self {
            Invocation::Program(id) => vec!["--program".to_owned(), id.clone()],
            Invocation::Executable { path, arguments } => {
                let mut words = vec![
                    "--exe".to_owned(),
                    path.display().to_string(),
                    "--".to_owned(),
                ];
                words.extend(arguments.iter().cloned());
                words
            }
            Invocation::Tool(tool) => vec!["--tool".to_owned(), tool.name().to_owned()],
            Invocation::Winetricks(verbs) => {
                let mut words = vec!["--winetricks".to_owned()];
                words.extend(verbs.iter().cloned());
                words
            }
            Invocation::Prepare => vec!["--prepare".to_owned()],
        }
    }

    fn parse(words: &[String]) -> Option<Invocation> {
        let (flag, rest) = words.split_first()?;
        match flag.as_str() {
            "--program" => Some(Invocation::Program(rest.first()?.clone())),
            "--tool" => Some(Invocation::Tool(Tool::named(rest.first()?)?)),
            "--winetricks" if !rest.is_empty() => Some(Invocation::Winetricks(rest.to_vec())),
            "--prepare" => Some(Invocation::Prepare),
            "--exe" => {
                let (path, rest) = rest.split_first()?;
                let arguments = match rest.split_first() {
                    Some((separator, arguments)) if separator == "--" => arguments.to_vec(),
                    _ => rest.to_vec(),
                };
                Some(Invocation::Executable {
                    path: PathBuf::from(path),
                    arguments,
                })
            }
            _ => None,
        }
    }
}

fn command(program: &Path, bottle: &str, invocation: &Invocation) -> Vec<String> {
    let mut words = vec![
        program.display().to_string(),
        "run".to_owned(),
        bottle.to_owned(),
    ];
    words.extend(invocation.arguments());
    words
}

pub(crate) fn start(bottle: &str, invocation: &Invocation) -> Result<u32, String> {
    let words = command(&own_program(), bottle, invocation);
    let mut process = Command::new(&words[0]);
    process.args(&words[1..]);
    rikka_open::spawn_detached(&mut process).map_err(|error| error.to_string())
}

pub(crate) fn main(words: &[String]) -> ExitCode {
    let Some((bottle, rest)) = words.split_first() else {
        eprintln!(
            "usage: rikka-wine run <bottle> (--program <id> | --exe <path> [-- args] | --tool <name> | --winetricks <verb>... | --prepare)"
        );
        return ExitCode::from(2);
    };
    let Some(invocation) = Invocation::parse(rest) else {
        eprintln!("rikka-wine: unknown run request");
        return ExitCode::from(2);
    };
    match launch(bottle, &invocation) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("rikka-wine: {message}");
            warn(&message);
            ExitCode::FAILURE
        }
    }
}

fn launch(id: &str, invocation: &Invocation) -> Result<ExitCode, String> {
    let services = Services::open()?;
    let bottle = services
        .bottles
        .get(id)
        .map_err(|error| error.to_string())?;
    let runner = services
        .runners
        .find(&bottle.config.runner)
        .ok_or_else(|| format!("the runner {} is not installed", bottle.config.runner))?;
    let runtime = match &runner.requirement {
        Requirement::Runtime(runtime) => services.runtimes.installed(*runtime),
        Requirement::Host | Requirement::Unsupported(_) => None,
    };
    let host = Host::probe();
    let (target, title, purpose) = target(&bottle, invocation)?;
    let program = match &purpose {
        Purpose::Program(id) => Some(id.clone()),
        Purpose::Executable | Purpose::Tool | Purpose::Winetricks(_) | Purpose::Prepare => None,
    };
    let joins_running = !services.runs.of_bottle(id).is_empty();
    bottle
        .prepare_prefix(&std::env::var("USER").unwrap_or_default())
        .map_err(|error| format!("failed to prepare the prefix: {error}"))?;
    if !joins_running {
        sync_registry(&services, &bottle)?;
    }
    let plan = Plan::new(&Launch {
        bottle: &bottle,
        runner: &runner,
        runtime: runtime.as_ref(),
        host: &host,
        target,
        joins_running,
    })
    .map_err(|error| error.to_string())?;
    let started = jiff::Timestamp::now();
    let log = bottle.logs().join(format!(
        "{}-{}.log",
        started.strftime("%Y%m%d-%H%M%S"),
        program.as_deref().unwrap_or("session")
    ));
    prune_logs(&bottle.logs(), KEPT_LOGS);
    let registration = services
        .runs
        .register(&RunRecord {
            bottle: id.to_owned(),
            purpose,
            title,
            pid: std::process::id(),
            started: started.as_second(),
            log: log.clone(),
        })
        .map_err(|error| error.to_string())?;
    let performance = (bottle.config.settings.performance_mode && program.is_some())
        .then_some(PERFORMANCE_REASON);
    let exit = supervise(&plan, &log, performance).map_err(|error| error.to_string())?;
    drop(registration);
    let ended = jiff::Timestamp::now().as_second();
    if let Some(program) = &program {
        let seconds = exit.elapsed.as_secs();
        let program = program.clone();
        services
            .bottles
            .update(id, |config| {
                if let Some(played) = config.program_mut(&program) {
                    played.play_seconds += seconds;
                    played.last_played = Some(ended);
                }
            })
            .map_err(|error| error.to_string())?;
    }
    if services.runs.of_bottle(id).is_empty() {
        let bottle = services
            .bottles
            .get(id)
            .map_err(|error| error.to_string())?;
        if *invocation == Invocation::Prepare {
            sync_registry(&services, &bottle)?;
        }
        refresh_programs(&services, &bottle);
    }
    Ok(match exit.code {
        Some(0) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    })
}

type Resolved = (Target, String, Purpose);

fn file_title(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn program_target(
    bottle: &Bottle,
    executable: PathBuf,
    arguments: Vec<String>,
    working_dir: Option<PathBuf>,
) -> Target {
    let installer = executable
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("msi"));
    if !installer {
        return Target::Program {
            executable,
            arguments,
            working_dir,
        };
    }
    let mut words = vec!["/i".to_owned(), bottle.windows_path(&executable)];
    words.extend(arguments);
    Target::Program {
        working_dir: working_dir.or_else(|| executable.parent().map(Path::to_path_buf)),
        executable: PathBuf::from(INSTALLER),
        arguments: words,
    }
}

fn target(bottle: &Bottle, invocation: &Invocation) -> Result<Resolved, String> {
    Ok(match invocation {
        Invocation::Program(id) => {
            let program = bottle
                .config
                .program(id)
                .ok_or_else(|| format!("{} has no program {id}", bottle.config.name))?;
            let executable = bottle
                .unix_path(&program.executable)
                .filter(|path| path.is_file())
                .ok_or_else(|| format!("{} is missing", program.executable))?;
            let working_dir = program
                .working_dir
                .as_deref()
                .and_then(|folder| bottle.unix_path(folder))
                .filter(|folder| folder.is_dir());
            (
                program_target(
                    bottle,
                    executable,
                    split_arguments(&program.arguments),
                    working_dir,
                ),
                program.name.clone(),
                Purpose::Program(program.id.clone()),
            )
        }
        Invocation::Executable { path, arguments } => (
            program_target(bottle, path.clone(), arguments.clone(), None),
            file_title(path),
            Purpose::Executable,
        ),
        Invocation::Tool(tool) => (Target::Tool(*tool), tool.name().to_owned(), Purpose::Tool),
        Invocation::Winetricks(verbs) => (
            Target::Winetricks(verbs.clone()),
            verbs.join(" "),
            Purpose::Winetricks(verbs.clone()),
        ),
        Invocation::Prepare => (Target::Prepare, "wineboot".to_owned(), Purpose::Prepare),
    })
}

fn sync_registry(services: &Services, bottle: &Bottle) -> Result<(), String> {
    let applied = bottle
        .sync_registry(SystemTime::now())
        .map_err(|error| error.to_string())?;
    if let Some(applied) = applied
        && applied != bottle.config.applied_overrides
    {
        services
            .bottles
            .update(&bottle.id, |config| config.applied_overrides = applied)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub(crate) fn refresh_programs(services: &Services, bottle: &Bottle) {
    let discovered = bottle.discover();
    let games = match bottle.config.game_id {
        Some(_) => GameDatabase::default(),
        None => services
            .runners
            .find(&bottle.config.runner)
            .map(|runner| GameDatabase::open(&runner.path))
            .unwrap_or_default(),
    };
    let recognised = discovered.iter().find_map(|found| {
        let name = found.executable.rsplit('\\').next()?;
        games.by_executable(name).map(|game| game.umu_id.clone())
    });
    let mut added = Vec::new();
    let updated = services.bottles.update(&bottle.id, |config| {
        added = config.merge_discovered(&discovered);
        if config.game_id.is_none() {
            config.game_id = recognised;
        }
    });
    let bottle = match updated {
        Ok(bottle) => bottle,
        Err(error) => {
            tracing::warn!("failed to record discovered programs: {error}");
            return;
        }
    };
    for program in bottle
        .config
        .programs
        .iter()
        .filter(|program| added.contains(&program.id))
    {
        let Some(found) = discovered
            .iter()
            .find(|found| found.executable.eq_ignore_ascii_case(&program.executable))
        else {
            continue;
        };
        let (source, choice) = &found.icon;
        if let Err(error) = bottle.save_icon(&program.id, source, *choice) {
            tracing::debug!("{error}");
        }
    }
    for program in bottle
        .config
        .programs
        .iter()
        .filter(|program| program.in_launcher)
    {
        write_entry(services, &bottle, &program.id);
    }
}

pub(crate) fn write_entry(services: &Services, bottle: &Bottle, program: &str) {
    let Some(found) = bottle.config.program(program) else {
        return;
    };
    let category = match bottle.config.kind {
        Kind::Game => "Game",
        Kind::Application => "Utility",
    };
    let words = command(
        &installed_program(),
        &bottle.id,
        &Invocation::Program(program.to_owned()),
    );
    if let Err(error) = services.entries.write(bottle, found, &words, category) {
        tracing::warn!("failed to write the launcher entry: {error}");
    }
}

fn warn(message: &str) {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    let notification = Notification::new("Wine")
        .body(message)
        .icon(Icon::named(DESKTOP_ENTRY))
        .desktop_entry(DESKTOP_ENTRY)
        .urgency(Urgency::Normal);
    if let Err(error) = runtime.block_on(Notifications::new().notify(&notification)) {
        tracing::debug!("failed to show a notification: {error}");
    }
}
