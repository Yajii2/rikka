use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rikka_xdg::{DesktopEntry, Exec};
use wine_bottles::{
    Bottle, Bottles, DllMode, DllOverride, Kind, LauncherEntries, ProgramOrigin, WindowsVersion,
};

const USER_REG: &str = "WINE REGISTRY Version 2\n;; All keys relative to \\\\User\\\\S-1-5-21-0-0-0-1000\n\n#arch=win64\n\n[Software\\\\Wine] 1765800000\n#time=1dc6d5b8f2a1c40\n\"Version\"=\"win10\"\n";

fn write(path: &Path, bytes: impl AsRef<[u8]>) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn prepared(bottles: &Bottles, name: &str) -> Bottle {
    let bottle = bottles
        .create(name, Kind::Game, "GE-Proton11-19", 1)
        .unwrap();
    let prefix = bottle.prefix();
    std::fs::create_dir_all(prefix.join("dosdevices")).unwrap();
    std::fs::create_dir_all(prefix.join("drive_c/users/steamuser")).unwrap();
    std::os::unix::fs::symlink("../drive_c", prefix.join("dosdevices/c:")).unwrap();
    std::os::unix::fs::symlink("/", prefix.join("dosdevices/z:")).unwrap();
    std::os::unix::fs::symlink(".", prefix.join("pfx")).unwrap();
    write(&prefix.join("user.reg"), USER_REG);
    bottle
}

fn link(target: &str, arguments: &str) -> Vec<u8> {
    let mut out = vec![0; 0x4c];
    out[0..4].copy_from_slice(&0x4c_u32.to_le_bytes());
    out[4..20].copy_from_slice(&[
        0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x46,
    ]);
    out[0x14..0x18].copy_from_slice(&(0x2_u32 | 0x20 | 0x80).to_le_bytes());
    let base = target.bytes().chain([0, 0]).collect::<Vec<u8>>();
    let size = 0x1c + u32::try_from(base.len()).unwrap();
    for value in [
        size,
        0x1c,
        1,
        0,
        0x1c,
        0,
        0x1c + u32::try_from(base.len()).unwrap() - 1,
    ] {
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend(base);
    let units: Vec<u16> = arguments.encode_utf16().collect();
    out.extend_from_slice(&u16::try_from(units.len()).unwrap().to_le_bytes());
    out.extend(units.into_iter().flat_map(u16::to_le_bytes));
    out.extend_from_slice(&0_u32.to_le_bytes());
    out
}

#[test]
fn creates_updates_duplicates_and_deletes_bottles() {
    let root = tempfile::tempdir().unwrap();
    let bottles = Bottles::new(root.path().join("bottles"));
    let first = prepared(&bottles, "My Game!");
    let second = bottles
        .create("my game", Kind::Application, "GE-Proton11-19", 2)
        .unwrap();
    assert_eq!(
        (first.id.as_str(), second.id.as_str()),
        ("my-game", "my-game-2")
    );
    assert!(first.config.settings.performance_mode);
    assert!(!second.config.settings.performance_mode);

    let updated = bottles
        .update(&first.id, |config| {
            let id = config.add_program("Game", "C:\\game.exe".to_owned(), String::new());
            let program = config.program_mut(&id).unwrap();
            program.in_launcher = true;
            program.play_seconds = 60;
        })
        .unwrap();
    assert_eq!(bottles.get(&first.id).unwrap(), updated);

    let copy = bottles.duplicate(&first.id, "Copy", 3).unwrap();
    assert_eq!(copy.config.name, "Copy");
    assert_eq!(copy.config.programs[0].play_seconds, 0);
    assert!(!copy.config.programs[0].in_launcher);
    assert_eq!(
        std::fs::read_link(copy.prefix().join("dosdevices/z:")).unwrap(),
        Path::new("/")
    );

    let names: Vec<String> = bottles
        .list()
        .bottles
        .into_iter()
        .map(|bottle| bottle.config.name)
        .collect();
    assert_eq!(names, ["Copy", "my game", "My Game!"]);
    bottles.delete(&first.id).unwrap();
    assert!(bottles.get(&first.id).is_err());
    assert!(bottles.get("../escape").is_err());
    assert!(root.path().join("bottles").exists());
}

#[test]
fn maps_windows_paths_through_drive_letters() {
    let root = tempfile::tempdir().unwrap();
    let bottle = prepared(&Bottles::new(root.path()), "Paths");
    let game = bottle.drive_c().join("Program Files/Game/Game.EXE");
    write(&game, b"MZ");

    for windows in [
        "C:\\Program Files\\Game\\Game.EXE",
        "c:\\program files\\game\\game.exe",
        "\"%ProgramFiles%\\GAME\\game.exe\"",
    ] {
        assert_eq!(
            bottle.unix_path(windows).as_deref(),
            Some(game.as_path()),
            "{windows}"
        );
    }
    assert_eq!(
        bottle.unix_path("Z:\\tmp").as_deref(),
        Some(Path::new("/tmp"))
    );
    assert_eq!(bottle.unix_path("Q:\\nothing"), None);
    assert_eq!(
        bottle.windows_path(&game),
        "C:\\Program Files\\Game\\Game.EXE"
    );
    assert_eq!(
        bottle.windows_path(Path::new("/games/x.exe")),
        "Z:\\games\\x.exe"
    );
}

#[test]
fn discovers_start_menu_programs_once() {
    let root = tempfile::tempdir().unwrap();
    let bottles = Bottles::new(root.path());
    let bottle = prepared(&bottles, "Menu");
    write(&bottle.drive_c().join("Games/Racer/racer.exe"), b"MZ");
    write(&bottle.drive_c().join("Games/Racer/unins000.exe"), b"MZ");
    let menu = bottle
        .drive_c()
        .join("ProgramData/Microsoft/Windows/Start Menu/Programs/Racer");
    write(
        &menu.join("Racer.lnk"),
        link("C:\\Games\\Racer\\racer.exe", "-fullscreen"),
    );
    write(
        &menu.join("Uninstall Racer.lnk"),
        link("C:\\Games\\Racer\\unins000.exe", ""),
    );
    write(
        &menu.join("Missing.lnk"),
        link("C:\\Games\\Gone\\gone.exe", ""),
    );

    let discovered = bottle.discover();
    assert_eq!(discovered.len(), 1);
    assert_eq!(discovered[0].name, "Racer");
    assert_eq!(discovered[0].executable, "C:\\Games\\Racer\\racer.exe");
    assert_eq!(discovered[0].arguments, "-fullscreen");

    let updated = bottles
        .update(&bottle.id, |config| {
            assert_eq!(config.merge_discovered(&discovered), ["racer"]);
            assert!(config.merge_discovered(&discovered).is_empty());
        })
        .unwrap();
    assert_eq!(updated.config.programs[0].origin, ProgramOrigin::StartMenu);
}

#[test]
fn syncs_settings_into_the_user_hive() {
    let root = tempfile::tempdir().unwrap();
    let bottles = Bottles::new(root.path());
    let bottle = prepared(&bottles, "Registry");
    let configured = bottles
        .update(&bottle.id, |config| {
            config.settings.windows_version = WindowsVersion::Windows11;
            config.settings.dll_overrides = vec![
                DllOverride {
                    name: "D3DCompiler_47".to_owned(),
                    mode: DllMode::NativeThenBuiltin,
                },
                DllOverride {
                    name: "xinput1_3".to_owned(),
                    mode: DllMode::Disabled,
                },
            ];
        })
        .unwrap();
    let applied = configured.sync_registry(UNIX_EPOCH).unwrap().unwrap();
    assert_eq!(applied, ["d3dcompiler_47", "xinput1_3"]);
    let hive = std::fs::read_to_string(configured.prefix().join("user.reg")).unwrap();
    assert!(hive.contains("\"Version\"=\"win11\""));
    assert!(hive.contains("\"d3dcompiler_47\"=\"native,builtin\""));
    assert!(hive.contains("\"xinput1_3\"=\"\""));

    let trimmed = bottles
        .update(&bottle.id, |config| {
            config.applied_overrides = applied.clone();
            config.settings.dll_overrides.truncate(1);
        })
        .unwrap();
    trimmed.sync_registry(UNIX_EPOCH).unwrap();
    let hive = std::fs::read_to_string(trimmed.prefix().join("user.reg")).unwrap();
    assert!(!hive.contains("xinput1_3"));

    let fresh = bottles.create("Fresh", Kind::Game, "x", 1).unwrap();
    assert_eq!(fresh.sync_registry(UNIX_EPOCH).unwrap(), None);
}

#[test]
fn reads_installed_winetricks_verbs() {
    let root = tempfile::tempdir().unwrap();
    let bottle = prepared(&Bottles::new(root.path()), "Verbs");
    write(
        &bottle.prefix().join("winetricks.log"),
        "vcrun2022\ncorefonts\nvcrun2022\nuninstall corefonts\ndotnet48\n",
    );
    assert_eq!(bottle.installed_verbs(), ["vcrun2022", "dotnet48"]);
}

#[test]
fn writes_launcher_entries_that_run_the_program() {
    let root = tempfile::tempdir().unwrap();
    let bottles = Bottles::new(root.path().join("bottles"));
    let bottle = prepared(&bottles, "Entries");
    write(&bottle.drive_c().join("Game/Game.exe"), b"MZ");
    let bottle = bottles
        .update(&bottle.id, |config| {
            config.add_program(
                "My \"Game\"",
                "C:\\Game\\Game.exe".to_owned(),
                String::new(),
            );
        })
        .unwrap();
    let program = &bottle.config.programs[0];
    let entries = LauncherEntries::new(root.path().join("applications"));
    let command: Vec<String> = [
        "/run/rikka/bin/rikka-wine",
        "run",
        &bottle.id,
        "--program",
        &program.id,
    ]
    .map(str::to_owned)
    .to_vec();
    entries.write(&bottle, program, &command, "Game").unwrap();

    let path: PathBuf = entries.path(&bottle.id, &program.id);
    let entry = DesktopEntry::parse(
        "entry.desktop",
        &path,
        &std::fs::read_to_string(&path).unwrap(),
        &[],
    )
    .unwrap();
    assert_eq!(entry.name, "My \"Game\"");
    assert_eq!(Exec::words(&entry.exec), command);
    assert_eq!(entry.startup_wm_class.as_deref(), Some("game.exe"));
    entries.remove_bottle(&bottle.id).unwrap();
    assert!(!path.exists());
}
