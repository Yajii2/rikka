use std::borrow::Cow;
use std::path::{Path, PathBuf};

const SUDO: &str = "sudo";

const ROOT: &str = "0";

pub(super) struct Caller {
    pub(super) sudo: u32,
    pub(super) command: String,
    pub(super) folder: Option<PathBuf>,
}

impl Caller {
    pub(super) fn inspect(pid: u32, helper: &Path) -> Result<Caller, String> {
        let process = proc(pid);
        let program = std::fs::read_link(process.join("exe"))
            .map_err(|error| format!("failed to read the caller's program: {error}"))?;
        if program != helper {
            return Err(format!("{} is not the askpass helper", program.display()));
        }

        let sudo = parent(&process)?;
        let status = std::fs::read_to_string(proc(sudo).join("status"))
            .map_err(|error| format!("failed to read the helper's parent: {error}"))?;
        if field(&status, "Name") != Some(SUDO) {
            return Err("the helper was not started by sudo".to_owned());
        }
        let effective = field(&status, "Uid").and_then(|ids| ids.split_whitespace().nth(1));
        if effective != Some(ROOT) {
            return Err("the helper's sudo is not running as root".to_owned());
        }

        let arguments = std::fs::read(proc(sudo).join("cmdline"))
            .map_err(|error| format!("failed to read sudo's command: {error}"))?;
        let command: Vec<Cow<'_, str>> = arguments
            .split(|byte| *byte == 0)
            .filter(|word| !word.is_empty())
            .map(String::from_utf8_lossy)
            .collect();
        let command: Vec<Cow<'_, str>> = std::iter::once(Cow::Borrowed(SUDO))
            .chain(command.iter().skip(1).map(|word| quoted(word)))
            .collect();

        Ok(Caller {
            sudo,
            command: command.join(" "),
            folder: std::fs::read_link(process.join("cwd")).ok(),
        })
    }
}

fn proc(pid: u32) -> PathBuf {
    Path::new("/proc").join(pid.to_string())
}

fn parent(process: &Path) -> Result<u32, String> {
    let stat = std::fs::read_to_string(process.join("stat"))
        .map_err(|error| format!("failed to read the caller's state: {error}"))?;
    stat.rsplit_once(')')
        .and_then(|(_, after)| after.split_whitespace().nth(1))
        .and_then(|parent| parent.parse().ok())
        .ok_or_else(|| "the caller's state names no parent".to_owned())
}

fn field<'a>(status: &'a str, name: &str) -> Option<&'a str> {
    status.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key == name).then(|| value.trim())
    })
}

fn quoted(word: &str) -> Cow<'_, str> {
    let plain = word
        .chars()
        .all(|letter| letter.is_ascii_alphanumeric() || "_./:=@%+,-".contains(letter));
    match plain {
        true => Cow::Borrowed(word),
        false => Cow::Owned(format!("'{}'", word.replace('\'', r"'\''"))),
    }
}
