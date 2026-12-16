use std::path::{Path, PathBuf};
use std::time::Duration;

use wine_bottles::{Bottle, Bottles, Display, Kind, Language, Overlay, Variable};
use wine_launch::{
    Error, Host, Launch, Ntsync, Plan, Priorities, Purpose, RunRecord, Runs, Target, Tool,
    split_arguments, supervise,
};
use wine_runners::{Capabilities, Origin, Requirement, Runner};
use wine_runtime::{InstalledRuntime, RuntimeId};

fn variable<'a>(plan: &'a Plan, name: &str) -> Option<&'a str> {
    plan.environment
        .iter()
        .find(|(known, _)| known == name)
        .map(|(_, value)| value.as_str())
}

fn host() -> Host {
    Host {
        kernel: "6.18.2".to_owned(),
        ntsync: Ntsync::Available,
        priorities: Priorities::Full,
        gpus: Vec::new(),
        wayland: true,
        environment: Some(PathBuf::from("/shipped/lib/rikka-wine/host")),
    }
}

fn runner(requirement: Requirement) -> Runner {
    Runner {
        name: "GE-Proton11-19".to_owned(),
        display_name: "GE-Proton11-19".to_owned(),
        path: PathBuf::from("/data/runners/GE-Proton11-19"),
        origin: Origin::Managed,
        source: None,
        published: None,
        commandline: "/proton %verb%".to_owned(),
        requirement,
        capabilities: Capabilities {
            wayland: true,
            winetricks: false,
        },
    }
}

fn runtime() -> InstalledRuntime {
    InstalledRuntime {
        id: RuntimeId::SteamRt4,
        path: PathBuf::from("/data/runtimes/steamrt4"),
        version: Some("4.0.1".to_owned()),
    }
}

fn bottle(root: &Path) -> Bottle {
    let bottles = Bottles::new(root);
    let bottle = bottles
        .create("Game", Kind::Game, "GE-Proton11-19", 1)
        .unwrap();
    bottles
        .update(&bottle.id, |config| {
            config.game_id = Some("umu-397540".to_owned());
            config.settings.frame_limit = Some(141);
            config.settings.overlay = Overlay::Frames;
            config.settings.language = Some(Language::Japanese);
            config.settings.upscalers.fsr4 = true;
            config.settings.environment = vec![Variable {
                name: "DXVK_FRAME_RATE".to_owned(),
                value: "60".to_owned(),
            }];
        })
        .unwrap()
}

fn program(root: &Path) -> Target {
    Target::Program {
        executable: root.join("Game/game.exe"),
        arguments: vec!["-dx12".to_owned()],
        working_dir: None,
    }
}

#[test]
fn plans_the_umu_launch_through_the_runtime() {
    let root = tempfile::tempdir().unwrap();
    let bottle = bottle(root.path());
    let runner = runner(Requirement::Runtime(RuntimeId::SteamRt4));
    let runtime = runtime();
    let host = host();
    let plan = Plan::new(&Launch {
        bottle: &bottle,
        runner: &runner,
        runtime: Some(&runtime),
        host: &host,
        target: program(root.path()),
        joins_running: false,
    })
    .unwrap();

    let executable = root.path().join("Game/game.exe").display().to_string();
    assert_eq!(plan.program, Path::new("/shipped/lib/rikka-wine/host"));
    assert_eq!(
        plan.arguments,
        [
            "/data/runtimes/steamrt4/_v2-entry-point",
            "--verb=waitforexitandrun",
            "--",
            "/data/runners/GE-Proton11-19/proton",
            "waitforexitandrun",
            executable.as_str(),
            "-dx12",
        ]
    );
    assert_eq!(plan.working_dir, root.path().join("Game"));
    let prefix = bottle.prefix().display().to_string();
    for (name, value) in [
        ("WINEPREFIX", prefix.as_str()),
        ("STEAM_COMPAT_DATA_PATH", prefix.as_str()),
        ("STEAM_COMPAT_CLIENT_INSTALL_PATH", ""),
        (
            "STEAM_COMPAT_TOOL_PATHS",
            "/data/runners/GE-Proton11-19:/data/runtimes/steamrt4",
        ),
        ("PROTON_VERB", "waitforexitandrun"),
        ("UMU_ID", "umu-397540"),
        ("GAMEID", "umu-397540"),
        ("SteamAppId", "397540"),
        ("EXE", executable.as_str()),
        ("PROTON_USE_WOW64", "1"),
        ("PROTON_NO_ESYNC", "1"),
        ("PROTON_NO_FSYNC", "1"),
        ("PROTON_USE_NTSYNC", "1"),
        ("PROTON_ENABLE_WAYLAND", "1"),
        ("PROTON_FSR4_UPGRADE", "1"),
        ("VKD3D_FRAME_RATE", "141"),
        ("DXVK_FRAME_RATE", "60"),
        ("MANGOHUD", "1"),
        ("MANGOHUD_CONFIG", "preset=1"),
        ("LANG", "ja_JP.UTF-8"),
        ("LC_ALL", "ja_JP.UTF-8"),
        ("HOST_LC_ALL", "ja_JP.UTF-8"),
    ] {
        assert_eq!(variable(&plan, name), Some(value), "{name}");
    }
    assert_eq!(variable(&plan, "PROTON_DLSS_UPGRADE"), None);
    assert_eq!(variable(&plan, "DXVK_NO_HDR"), None);
    assert_eq!(
        variable(&plan, "STEAM_COMPAT_APP_ID").map(str::len),
        Some(32)
    );
}

#[test]
fn adapts_to_settings_targets_and_running_sessions() {
    let root = tempfile::tempdir().unwrap();
    let bottles = Bottles::new(root.path());
    let plain = bottles
        .create("Plain", Kind::Application, "GE-Proton11-19", 1)
        .unwrap();
    let plain = bottles
        .update(&plain.id, |config| {
            config.settings.display = Display::X11;
            config.settings.hdr = false;
        })
        .unwrap();
    let mut runner = runner(Requirement::Host);
    let mut host = host();
    host.ntsync = Ntsync::NotLoaded;
    let plan = Plan::new(&Launch {
        bottle: &plain,
        runner: &runner,
        runtime: None,
        host: &host,
        target: Target::Tool(Tool::Configuration),
        joins_running: true,
    })
    .unwrap();
    assert_eq!(
        plan.arguments,
        ["/data/runners/GE-Proton11-19/proton", "run", "winecfg"]
    );
    assert_eq!(plan.working_dir, plain.prefix());
    assert_eq!(variable(&plan, "UMU_ID"), Some("umu-default"));
    assert_eq!(variable(&plan, "PROTON_ENABLE_WAYLAND"), None);
    assert_eq!(variable(&plan, "PROTON_NO_NTSYNC"), Some("1"));
    assert_eq!(variable(&plan, "DXVK_NO_HDR"), Some("1"));
    assert_eq!(variable(&plan, "HOST_LC_ALL"), None);

    let winetricks = |runner: &Runner| {
        Plan::new(&Launch {
            bottle: &plain,
            runner,
            runtime: None,
            host: &host,
            target: Target::Winetricks(vec!["vcrun2022".to_owned()]),
            joins_running: false,
        })
    };
    assert!(matches!(winetricks(&runner), Err(Error::NoWinetricks)));
    runner.capabilities.winetricks = true;
    let plan = winetricks(&runner).unwrap();
    assert_eq!(
        &plan.arguments[2..],
        [
            "/data/runners/GE-Proton11-19/protonfixes/winetricks",
            "-q",
            "vcrun2022"
        ]
    );
    assert_eq!(
        plan.working_dir,
        Path::new("/data/runners/GE-Proton11-19/protonfixes")
    );
    assert_eq!(variable(&plan, "WINETRICKS_SUPER_QUIET"), Some("1"));

    let refused = |runner: &Runner, host: &Host| {
        Plan::new(&Launch {
            bottle: &plain,
            runner,
            runtime: None,
            host,
            target: Target::Prepare,
            joins_running: false,
        })
    };
    assert!(matches!(
        refused(
            &self::runner(Requirement::Runtime(RuntimeId::Sniper)),
            &host
        ),
        Err(Error::RuntimeMissing(RuntimeId::Sniper))
    ));
    assert!(matches!(
        refused(
            &self::runner(Requirement::Unsupported("1391110".to_owned())),
            &host
        ),
        Err(Error::UnsupportedRunner(_))
    ));
    host.environment = None;
    assert!(matches!(refused(&runner, &host), Err(Error::HostMissing)));
}

#[test]
fn runs_chromium_programs_through_x11() {
    for (marker, wayland) in [
        (None, Some("1")),
        (Some("icudtl.dat"), None),
        (Some("libcef.dll"), None),
        (Some("resources/app.asar"), None),
    ] {
        let root = tempfile::tempdir().unwrap();
        let bottle = bottle(root.path());
        let folder = root.path().join("Game");
        if let Some(marker) = marker {
            let file = folder.join(marker);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, b"").unwrap();
        }
        let runner = runner(Requirement::Host);
        let host = host();
        let plan = Plan::new(&Launch {
            bottle: &bottle,
            runner: &runner,
            runtime: None,
            host: &host,
            target: program(root.path()),
            joins_running: false,
        })
        .unwrap();
        assert_eq!(
            variable(&plan, "PROTON_ENABLE_WAYLAND"),
            wayland,
            "{marker:?}"
        );
    }
}

#[test]
fn splits_program_arguments() {
    assert_eq!(
        split_arguments(r#"-windowed "C:\Program Files\x" -name=\"quoted\"  """#),
        ["-windowed", "C:\\Program Files\\x", "-name=\"quoted\"", ""]
    );
    assert!(split_arguments("   ").is_empty());
}

#[test]
fn records_live_runs_and_drops_stale_ones() {
    let root = tempfile::tempdir().unwrap();
    let runs = Runs::new(root.path().join("runs"));
    let record = RunRecord {
        bottle: "game".to_owned(),
        purpose: Purpose::Program("racer".to_owned()),
        title: "Racer".to_owned(),
        pid: std::process::id(),
        started: 5,
        log: root.path().join("x.log"),
    };
    let registration = runs.register(&record).unwrap();
    assert_eq!(runs.of_bottle("game"), std::slice::from_ref(&record));
    assert!(runs.of_bottle("other").is_empty());
    drop(registration);
    assert!(runs.list().is_empty());

    std::fs::write(
        root.path().join("runs/42.json"),
        std::fs::read_to_string(root.path().join("x.log")).unwrap_or_default(),
    )
    .unwrap();
    assert!(runs.list().is_empty());
    assert!(!root.path().join("runs/42.json").exists());
}

#[test]
fn supervision_waits_for_orphaned_descendants() {
    let root = tempfile::tempdir().unwrap();
    let log = root.path().join("logs/run.log");
    let plan = Plan {
        program: PathBuf::from("sh"),
        arguments: vec![
            "-c".to_owned(),
            "echo started; (sleep 0.3; echo orphan) & exit 3".to_owned(),
        ],
        environment: vec![("RIKKA_WINE_TEST".to_owned(), "1".to_owned())],
        working_dir: root.path().to_path_buf(),
    };
    let exit = supervise(&plan, &log, None).unwrap();
    assert_eq!(exit.code, Some(3));
    assert_eq!(exit.signal, None);
    assert!(exit.elapsed >= Duration::from_millis(300));
    let written = std::fs::read_to_string(&log).unwrap();
    assert!(
        written.contains("started") && written.contains("orphan"),
        "{written}"
    );
}
