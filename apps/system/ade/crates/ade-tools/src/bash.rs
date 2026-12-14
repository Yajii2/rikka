use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use rikka_agent::{Function, Reply};
use rikka_file_edit::Files;
use rikka_llm::{Tool, Value, json};
use rikka_prompt::{Facts, Prompt};
use rikka_sync::Mutex;
use serde::Deserialize;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::askpass::Askpass;
use crate::dev_shell::{DevShell, Entered};
use crate::environment::Environment;
use crate::error::Result;
use crate::jobs::Jobs;
use crate::known;
use crate::logs::{Log, Logs};
use crate::machine::{Entry, Machine};
use crate::secrets::Secrets;
use crate::shell::{CommandSpec, Ended, KillOnDrop, Launch, Limits, Running};

#[derive(Debug, Deserialize)]
struct Args {
    command: String,
    #[serde(default)]
    timeout: Option<u64>,
    #[serde(default)]
    background: bool,
}

pub(crate) struct Bash {
    pub(crate) files: Arc<Files>,
    pub(crate) jobs: Jobs,
    pub(crate) logs: Logs,
    pub(crate) machine: Option<Arc<dyn Machine>>,
    pub(crate) secrets: Secrets,
    pub(crate) askpass: Option<Askpass>,
    pub(crate) told_failure: Mutex<Option<Arc<str>>>,
}

struct Prepared {
    entry: Option<Box<dyn Entry>>,
    environment: Option<Arc<Environment>>,
    dev_shell_failure: Option<Arc<str>>,
}

struct Preparing(JoinHandle<std::result::Result<Prepared, String>>);

impl Future for Preparing {
    type Output = std::result::Result<Prepared, String>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.0).poll(context).map(|joined| {
            joined
                .map_err(|error| format!("failed to prepare the command: {error}"))
                .and_then(|prepared| prepared)
        })
    }
}

impl Drop for Preparing {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub(crate) fn declare(bash: Bash, prompt: &Prompt, facts: &Facts) -> Result<Function> {
    let tool = Tool::new(prompt.name())
        .description(prompt.body(facts)?)
        .string("command", prompt.param("command", facts)?)
        .integer("timeout", prompt.param("timeout", facts)?)
        .boolean("background", prompt.param("background", facts)?)
        .optional("timeout")
        .optional("background")
        .build()
        .map_err(|error| crate::error::Error::Undeclarable {
            name: prompt.name().to_owned(),
            reason: error.to_string(),
        })?;

    let limits = Limits::read(prompt)?;
    let bash = Arc::new(bash);
    Ok(Function::new(tool, move |input: Value| {
        let bash = Arc::clone(&bash);
        async move { bash.run(limits, input).await }
    }))
}

impl Bash {
    async fn run(
        self: Arc<Self>,
        limits: Limits,
        input: Value,
    ) -> std::result::Result<Reply, String> {
        let args: Args =
            serde_json::from_value(input).map_err(|error| format!("invalid arguments: {error}"))?;

        let waited = limits.timeout(args.timeout);
        let deadline = Instant::now() + waited;
        let reading = known::read(&args.command);
        let builds = reading.builds();

        let mut preparing = Preparing(tokio::spawn(Arc::clone(&self).prepare()));
        let Ok(prepared) = tokio::time::timeout_at(deadline, &mut preparing).await else {
            let log = self.logs.open(reading.named());
            let (running, launch) = Running::new(limits.retain(), log.clone());
            let id = self
                .jobs
                .command(&args.command, running.clone(), log_notice(&log, builds));
            tokio::spawn(Arc::clone(&self).follow(args.command, running, launch, preparing));
            return Ok(Reply::new(postponed(id, waited.as_millis(), log.as_ref())));
        };
        let prepared = prepared?;
        let log = self.logs.open(reading.named());
        let (running, launch) = Running::new(limits.retain(), log.clone());
        self.start(launch, &args.command, &prepared)
            .inspect_err(|_| forget(&log))?;
        let mut kill_guard = KillOnDrop::new(&running);

        let reply = match args.background {
            true => {
                kill_guard.disarm();
                let id = self
                    .jobs
                    .command(&args.command, running, log_notice(&log, builds));
                Reply::new(started(id, log.as_ref()))
            }
            false => {
                let room = limits.output();
                let ended = running.wait_until(deadline).await;
                kill_guard.disarm();
                match ended {
                    Some(ended) => command_reply(ended, &running.output(room), log, builds, room),
                    None if waits_only(&args.command) => {
                        running.kill();
                        running.wait_exit().await;
                        forget(&log);
                        let waited = waited.as_millis();
                        replied(
                            cut(
                                &format!(
                                    "the command was still running after {waited}ms and was killed"
                                ),
                                &running.output(room),
                            ),
                            true,
                            None,
                        )
                    }
                    None => {
                        let output = match builds {
                            true => None,
                            false => Some(running.read(room)),
                        };
                        let id =
                            self.jobs
                                .command(&args.command, running, log_notice(&log, builds));
                        Reply::new(handed(
                            id,
                            waited.as_millis(),
                            output.as_deref(),
                            log.as_ref(),
                        ))
                    }
                }
            }
        };

        let reply = match prepared.entry.as_deref().and_then(Entry::news) {
            Some(news) => reply.appended(&format!("\n\n{news}")),
            None => reply,
        };
        let preface = self.preface(&prepared);
        Ok(match preface.is_empty() {
            true => reply,
            false => reply.prefaced(&preface),
        })
    }

    async fn prepare(self: Arc<Self>) -> std::result::Result<Prepared, String> {
        let developing = async {
            match DevShell::of(self.files.root()) {
                Some(dev_shell) => Some(dev_shell.enter().await),
                None => None,
            }
        };
        let (entry, entered) = tokio::join!(self.enter(), developing);
        let (environment, dev_shell_failure) = match entered {
            None => (None, None),
            Some(Entered::Developed(environment)) => (Some(environment), None),
            Some(Entered::Failed(reason)) => (None, Some(reason)),
        };
        Ok(Prepared {
            entry: entry?,
            environment,
            dev_shell_failure,
        })
    }

    async fn follow(
        self: Arc<Self>,
        command: String,
        running: Running,
        launch: Launch,
        preparing: Preparing,
    ) {
        let prepared = tokio::select! {
            () = running.killed() => return,
            prepared = preparing => prepared,
        };
        match prepared {
            Ok(prepared) => {
                running.note(&self.preface(&prepared));
                let _ = self.start(launch, &command, &prepared);
            }
            Err(reason) => launch.abandon(reason),
        }
    }

    fn start(
        &self,
        launch: Launch,
        command: &str,
        prepared: &Prepared,
    ) -> std::result::Result<(), String> {
        launch.start(CommandSpec {
            command,
            at: self.files.root(),
            environment: prepared.environment.as_deref(),
            entry: prepared.entry.as_deref(),
            secrets: &self.secrets,
            askpass: self.askpass.as_ref(),
        })
    }

    fn preface(&self, prepared: &Prepared) -> String {
        let mut preface = String::new();
        if let Some(reason) = prepared.entry.as_deref().and_then(Entry::unavailable) {
            preface.push_str(&format!("({reason})\n\n"));
        }
        if let Some(reason) = &prepared.dev_shell_failure {
            preface.push_str(&self.outside(reason));
        }
        preface
    }

    fn outside(&self, reason: &Arc<str>) -> String {
        let mut told = self.told_failure.lock();
        if told.as_ref().is_some_and(|told| Arc::ptr_eq(told, reason)) {
            return String::from(
                "(ran outside the flake's dev shell, which failed to evaluate)\n\n",
            );
        }
        *told = Some(Arc::clone(reason));
        format!("(ran outside the flake's dev shell, which failed to evaluate:\n{reason})\n\n")
    }

    async fn enter(&self) -> std::result::Result<Option<Box<dyn Entry>>, String> {
        let Some(machine) = self.machine.clone() else {
            return Ok(None);
        };
        tokio::task::spawn_blocking(move || machine.enter())
            .await
            .map(Some)
            .map_err(|error| format!("failed to reach the machine: {error}"))
    }
}

fn command_reply(ended: Ended, output: &str, log: Option<Log>, builds: bool, room: usize) -> Reply {
    let (status, failed) = ending(ended);
    let log = match log {
        Some(log) if builds || log.bytes() > room => Some(log),
        Some(log) => {
            log.forget();
            None
        }
        None => None,
    };

    let text = match (&log, builds) {
        (Some(log), true) => format!("{status}. {}", whole(log)),
        (Some(log), false) => format!("{}\n\n{}", plainly(&status, failed, output), whole(log)),
        (None, _) => plainly(&status, failed, output),
    };

    replied(text, failed, log.as_ref())
}

fn plainly(status: &str, failed: bool, output: &str) -> String {
    match (failed, output.is_empty()) {
        (true, _) => cut(status, output),
        (false, true) => "(it printed nothing)".to_owned(),
        (false, false) => output.to_owned(),
    }
}

fn ending(ended: Ended) -> (String, bool) {
    match ended {
        Ended::Exited(0) => ("the command succeeded".to_owned(), false),
        Ended::Exited(code) => (format!("the command exited with code {code}"), true),
        Ended::Signalled => ("the command was killed by a signal".to_owned(), true),
        Ended::Unstarted(reason) => (format!("the command could not start: {reason}"), true),
    }
}

fn replied(text: String, failed: bool, log: Option<&Log>) -> Reply {
    let reply = match failed {
        true => Reply::new(text).failed(),
        false => Reply::new(text),
    };

    match log {
        Some(log) => reply.detail(json!({ "at": log.path().display().to_string() })),
        None => reply,
    }
}

fn log_notice(log: &Option<Log>, builds: bool) -> Option<String> {
    log.as_ref()
        .filter(|_| builds)
        .map(|log| log.display_path().to_owned())
}

fn forget(log: &Option<Log>) {
    if let Some(log) = log {
        log.forget();
    }
}

fn whole(log: &Log) -> String {
    format!(
        "Its whole output is in {} ({} bytes); read what you need out of that file.",
        log.display_path(),
        log.bytes()
    )
}

fn written_to(log: Option<&Log>) -> String {
    match log {
        Some(log) => format!(
            " Everything it prints is written to {}.",
            log.display_path()
        ),
        None => String::new(),
    }
}

fn started(id: u64, log: Option<&Log>) -> String {
    format!(
        "it is running in the background as job {id}. You will be told when it ends; read what \
         it printed with the Jobs tool.{}",
        written_to(log)
    )
}

fn postponed(id: u64, waited_ms: u128, log: Option<&Log>) -> String {
    format!(
        "its environment (the flake's dev shell or this conversation's machine) was still being \
         prepared after {waited_ms}ms, so the command became background job {id} and starts once \
         that is ready. You will be told when it ends.{}",
        written_to(log)
    )
}

fn handed(id: u64, waited_ms: u128, output: Option<&str>, log: Option<&Log>) -> String {
    let handed = format!(
        "the command was still running after {waited_ms}ms, so it was moved to the background as \
         job {id} rather than killed. You will be told when it ends.{}",
        written_to(log)
    );

    match output.map(str::trim).filter(|output| !output.is_empty()) {
        Some(output) => format!("{handed} What it had printed by then:\n{output}"),
        None => handed,
    }
}

fn cut(reason: &str, output: &str) -> String {
    match output.is_empty() {
        true => reason.to_owned(),
        false => format!("{reason}.\n{output}"),
    }
}

fn waits_only(command: &str) -> bool {
    let command = command.trim();
    if command.contains([';', '&', '|', '\n']) {
        return false;
    }

    command
        .split_whitespace()
        .next()
        .and_then(|program| program.rsplit('/').next())
        .is_some_and(|program| program == "sleep")
}
