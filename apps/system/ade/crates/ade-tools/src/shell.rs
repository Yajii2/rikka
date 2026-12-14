use rikka_sync::Mutex;
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use rikka_prompt::Prompt;
use rikka_types::CancelToken;
use rustix::io::Errno;
use rustix::process::{Pid, Signal, kill_process_group};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::{Child, Command};
use tokio::sync::Notify;
use tokio::time::Instant;

use crate::askpass::Askpass;
use crate::environment::Environment;
use crate::error::Result;
use crate::limits::most;
use crate::logs::Log;
use crate::machine::Entry;
use crate::masks::Masking;
use crate::output_buffer::OutputBuffer;
use crate::secrets::Secrets;

const FLUSHING: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    timeout_ms: u64,
    longest: u64,
    output: usize,
    retain: usize,
}

impl Limits {
    pub(crate) fn read(prompt: &Prompt) -> Result<Limits> {
        Ok(Limits {
            timeout_ms: prompt.limit("timeout_ms")?,
            longest: prompt.limit("max_timeout_ms")?,
            output: most(prompt, "output_bytes")?,
            retain: most(prompt, "retain_bytes")?,
        })
    }

    pub(crate) fn output(self) -> usize {
        self.output
    }

    pub(crate) fn timeout(self, requested: Option<u64>) -> Duration {
        Duration::from_millis(requested.unwrap_or(self.timeout_ms).min(self.longest))
    }

    pub(crate) fn retain(self) -> usize {
        self.retain
    }
}

pub(crate) struct CommandSpec<'a> {
    pub(crate) command: &'a str,
    pub(crate) at: &'a Path,
    pub(crate) environment: Option<&'a Environment>,
    pub(crate) entry: Option<&'a dyn Entry>,
    pub(crate) secrets: &'a Secrets,
    pub(crate) askpass: Option<&'a Askpass>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ended {
    Exited(i32),
    Signalled,
    Unstarted(String),
}

#[derive(Clone, Debug)]
pub(crate) struct Running {
    trail: Arc<Mutex<OutputBuffer>>,
    log: Option<Log>,
    ended: Arc<Mutex<Option<Ended>>>,
    exited: Arc<Notify>,
    killing: CancelToken,
}

impl Running {
    pub(crate) fn new(retain: usize, log: Option<Log>) -> (Running, Launch) {
        let running = Running {
            trail: Arc::new(Mutex::new(OutputBuffer::new(retain))),
            log,
            ended: Arc::new(Mutex::new(None)),
            exited: Arc::new(Notify::new()),
            killing: CancelToken::new(),
        };
        let launch = Launch(Some(running.clone()));
        (running, launch)
    }

    fn spawn(&self, command: CommandSpec<'_>) -> std::result::Result<(), String> {
        if self.killing.is_cancelled() {
            self.end(Ended::Signalled);
            return Ok(());
        }

        let mut shell = Command::new("bash");
        shell
            .arg("-lc")
            .arg(command.command)
            .current_dir(command.at)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        unsafe {
            shell.pre_exec(|| {
                rustix::process::setsid()?;
                Ok(())
            });
        }
        if let Some(environment) = command.environment {
            environment.apply(&mut shell);
        }
        shell
            .env("PAGER", "cat")
            .env("GIT_PAGER", "cat")
            .env("TERM", "dumb");
        if let Some(entry) = command.entry {
            entry.apply(shell.as_std_mut());
        }
        command.secrets.apply(&mut shell);
        if let Some(askpass) = command.askpass {
            askpass.apply(&mut shell);
        }
        let masks = command.secrets.masks();
        let mut child = match shell.spawn() {
            Ok(child) => child,
            Err(error) => {
                let reason = format!("bash could not be started: {error}");
                self.end(Ended::Unstarted(reason.clone()));
                return Err(reason);
            }
        };

        let mut out = child.stdout.take().expect("stdout should be piped");
        let mut err = child.stderr.take().expect("stderr should be piped");
        let reading = Arc::clone(&self.trail);
        let log = self.log.clone();
        let mut draining = tokio::spawn(async move {
            tokio::join!(
                drain(&mut out, &reading, log.as_ref(), masks.masking()),
                drain(&mut err, &reading, log.as_ref(), masks.masking())
            );
        });

        let watching = self.clone();
        tokio::spawn(async move {
            let leader = leader(&child);
            let killing = watching.killing.clone();

            let ended = tokio::select! {
                () = killing.cancelled() => {
                    if let Some(leader) = leader {
                        kill_group(leader);
                    }
                    child.wait().await
                }
                ended = child.wait() => ended,
            };

            if tokio::time::timeout(FLUSHING, &mut draining).await.is_err() {
                draining.abort();
            }

            let ended = match ended.ok().and_then(|status| status.code()) {
                Some(code) => Ended::Exited(code),
                None => Ended::Signalled,
            };
            watching.end(ended);
        });

        Ok(())
    }

    fn end(&self, ended: Ended) {
        self.ended.lock().get_or_insert(ended);
        self.exited.notify_waiters();
    }

    pub(crate) fn note(&self, text: &str) {
        emit(text.as_bytes(), &self.trail, self.log.as_ref());
    }

    pub(crate) fn trail(&self) -> &Arc<Mutex<OutputBuffer>> {
        &self.trail
    }

    pub(crate) fn ended(&self) -> Option<Ended> {
        self.ended.lock().clone()
    }

    pub(crate) fn kill(&self) {
        self.killing.cancel();
    }

    pub(crate) async fn killed(&self) {
        self.killing.cancelled().await;
    }

    pub(crate) async fn wait_exit(&self) -> Ended {
        loop {
            let waiting = self.exited.notified();
            tokio::pin!(waiting);
            waiting.as_mut().enable();

            if let Some(ended) = self.ended() {
                return ended;
            }
            waiting.await;
        }
    }

    pub(crate) async fn wait_until(&self, deadline: Instant) -> Option<Ended> {
        tokio::time::timeout_at(deadline, self.wait_exit())
            .await
            .ok()
    }

    pub(crate) fn output(&self, room: usize) -> String {
        self.trail.lock().summary(room).trim_end().to_owned()
    }

    pub(crate) fn read(&self, room: usize) -> String {
        self.trail.lock().read_new(room).trim_end().to_owned()
    }
}

pub(crate) struct Launch(Option<Running>);

impl Launch {
    pub(crate) fn start(mut self, command: CommandSpec<'_>) -> std::result::Result<(), String> {
        self.0
            .take()
            .expect("a launch is consumed by its first start")
            .spawn(command)
    }

    pub(crate) fn abandon(mut self, reason: String) {
        if let Some(running) = self.0.take() {
            running.end(Ended::Unstarted(reason));
        }
    }
}

impl Drop for Launch {
    fn drop(&mut self) {
        if let Some(running) = self.0.take() {
            running.end(Ended::Signalled);
        }
    }
}

pub(crate) struct KillOnDrop(Option<Running>);

impl KillOnDrop {
    pub(crate) fn new(running: &Running) -> KillOnDrop {
        KillOnDrop(Some(running.clone()))
    }

    pub(crate) fn disarm(&mut self) {
        self.0 = None;
    }
}

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        if let Some(running) = self.0.take() {
            running.kill();
        }
    }
}

pub(crate) struct KillGroupOnDrop(Option<Pid>);

impl KillGroupOnDrop {
    pub(crate) fn new(child: &Child) -> KillGroupOnDrop {
        KillGroupOnDrop(leader(child))
    }

    pub(crate) fn disarm(&mut self) {
        self.0 = None;
    }
}

impl Drop for KillGroupOnDrop {
    fn drop(&mut self) {
        if let Some(leader) = self.0.take() {
            kill_group(leader);
        }
    }
}

fn leader(child: &Child) -> Option<Pid> {
    child
        .id()
        .and_then(|leader| i32::try_from(leader).ok())
        .and_then(Pid::from_raw)
}

fn kill_group(leader: Pid) {
    if let Err(error) = kill_process_group(leader, Signal::KILL)
        && error != Errno::SRCH
    {
        tracing::warn!("failed to kill a command: {error}");
    }
}

async fn drain(
    pipe: &mut (impl AsyncRead + Unpin),
    trail: &Mutex<OutputBuffer>,
    log: Option<&Log>,
    mut masking: Masking,
) {
    let mut buffer = [0u8; 8192];

    loop {
        match pipe.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(read) => emit(&masking.push(&buffer[..read]), trail, log),
        }
    }
    emit(&masking.finish(), trail, log);
}

fn emit(bytes: &[u8], trail: &Mutex<OutputBuffer>, log: Option<&Log>) {
    if bytes.is_empty() {
        return;
    }
    trail.lock().push(bytes);
    if let Some(log) = log {
        log.wrote(bytes);
    }
}
