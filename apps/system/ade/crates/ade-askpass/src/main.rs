use std::ffi::OsStr;
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixStream;
use std::process::ExitCode;

use rustix::event::{PollFd, PollFlags, poll};
use rustix::io::Errno;
use rustix::process::{DumpableBehavior, set_dumpable_behavior};
use zeroize::Zeroizing;

const SOCKET: &str = "RIKKA_ADE_ASKPASS";

const PROGRAM: &str = "rikka-ade-askpass";

const ADMITTED: u8 = b'+';

const REFUSED: u8 = b'-';

const PASSWORD_BYTES: usize = 1024;

fn main() -> ExitCode {
    let Some(socket) = std::env::var_os(SOCKET) else {
        eprintln!("{PROGRAM}: {SOCKET} is not set");
        return ExitCode::FAILURE;
    };
    let prompt = std::env::args_os().nth(1).unwrap_or_default();

    match ask(&socket, &prompt) {
        Ok(Some(password)) => match std::io::stdout().lock().write_all(&password) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{PROGRAM}: failed to hand the password to sudo: {error}");
                ExitCode::FAILURE
            }
        },
        Ok(None) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{PROGRAM}: failed to ask for the password: {error}");
            ExitCode::FAILURE
        }
    }
}

fn ask(socket: &OsStr, prompt: &OsStr) -> std::io::Result<Option<Zeroizing<Vec<u8>>>> {
    let mut stream = UnixStream::connect(socket)?;
    let mut line: Vec<u8> = prompt
        .as_bytes()
        .iter()
        .map(|byte| match byte {
            b'\n' => b' ',
            other => *other,
        })
        .collect();
    line.push(b'\n');
    stream.write_all(&line)?;

    if !answered(&stream)? {
        return Ok(None);
    }
    admitted(&mut stream)?;
    set_dumpable_behavior(DumpableBehavior::NotDumpable)
        .map_err(|error| std::io::Error::other(format!("failed to shield its memory: {error}")))?;

    if !answered(&stream)? {
        return Ok(None);
    }
    let mut password = Zeroizing::new(Vec::with_capacity(PASSWORD_BYTES));
    stream.read_to_end(&mut password)?;
    Ok((!password.is_empty()).then_some(password))
}

fn admitted(stream: &mut UnixStream) -> std::io::Result<()> {
    let mut verdict = [0u8; 1];
    stream.read_exact(&mut verdict)?;
    match verdict[0] {
        ADMITTED => Ok(()),
        REFUSED => {
            let mut reason = Vec::new();
            stream.read_to_end(&mut reason)?;
            Err(std::io::Error::other(format!(
                "ADE refused: {}",
                String::from_utf8_lossy(&reason)
            )))
        }
        other => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("ADE answered with an unknown verdict {other:#04x}"),
        )),
    }
}

fn answered(stream: &UnixStream) -> std::io::Result<bool> {
    let stdout = std::io::stdout();
    loop {
        let mut watched = [
            PollFd::new(stream, PollFlags::IN),
            PollFd::new(&stdout, PollFlags::empty()),
        ];
        match poll(&mut watched, None) {
            Ok(_) => {}
            Err(Errno::INTR) => continue,
            Err(error) => return Err(error.into()),
        }
        if !watched[1].revents().is_empty() {
            return Ok(false);
        }
        if !watched[0].revents().is_empty() {
            return Ok(true);
        }
    }
}
