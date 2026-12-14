use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use ade_tools::{BASH, JOB};
use rikka_llm::json;
use tempfile::TempDir;

use crate::support::Project;

const PROBE: &str = r#"echo "${RIKKA_DEVELOPED:-plain}""#;

const LEFTOVERS: &str = r#"echo "${NIX_BUILD_TOP:-gone} ${TMPDIR:-unset}""#;

const DEV_ENV: &str = r#"cat <<'EOF'
export NIX_BUILD_TOP="$(mktemp -d -t nix-shell.XXXXXX)"
export TMPDIR="$NIX_BUILD_TOP"
export RIKKA_DEVELOPED=yes
echo the shell hook speaks
EOF"#;

static PATH_CHANGES: Mutex<()> = Mutex::new(());

struct FakeNix {
    bin: TempDir,
    _alone: MutexGuard<'static, ()>,
}

impl FakeNix {
    fn installed() -> FakeNix {
        let alone = PATH_CHANGES.lock().unwrap_or_else(PoisonError::into_inner);
        let bin = tempfile::tempdir().expect("temp dir should be created");
        let searched = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(
            std::iter::once(bin.path().to_owned()).chain(std::env::split_paths(&searched)),
        )
        .expect("PATH should join");
        unsafe { std::env::set_var("PATH", path) };
        FakeNix { bin, _alone: alone }
    }

    fn answers(&self, body: &str) {
        let script = format!(
            "#!{}\necho evaluated >>'{}'\n{body}\n",
            found("bash").display(),
            self.runs_file().display()
        );
        let staged = self.bin.path().join("nix.new");
        std::fs::write(&staged, script).expect("fake nix should be written");
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))
            .expect("fake nix should become executable");
        std::fs::rename(&staged, self.bin.path().join("nix")).expect("fake nix should be placed");
    }

    fn runs(&self) -> usize {
        std::fs::read_to_string(self.runs_file()).map_or(0, |runs| runs.lines().count())
    }

    fn runs_file(&self) -> PathBuf {
        self.bin.path().join("runs")
    }
}

fn found(program: &str) -> PathBuf {
    let searched = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&searched)
        .map(|folder| folder.join(program))
        .find(|at| at.is_file())
        .unwrap_or_else(|| panic!("{program} should be on PATH"))
}

async fn said(project: &Project, command: &str) -> String {
    let reply = project
        .call(BASH, json!({ "command": command }))
        .await
        .expect("call input should parse");
    assert!(!reply.is_failed(), "{}", reply.text());
    reply.text().to_owned()
}

#[tokio::test]
async fn commands_run_inside_the_flakes_dev_shell() {
    let nix = FakeNix::installed();
    nix.answers(DEV_ENV);
    let project = Project::open();

    assert_eq!(said(&project, PROBE).await, "plain");
    assert_eq!(nix.runs(), 0, "a folder without a flake is never evaluated");

    project.holds("flake.nix", "{ }");
    assert_eq!(said(&project, PROBE).await, "yes");
    assert_eq!(said(&project, PROBE).await, "yes");
    assert_eq!(nix.runs(), 1, "the dev shell is evaluated once");

    let temporary = std::env::var("TMPDIR").unwrap_or_else(|_| String::from("unset"));
    assert_eq!(
        said(&project, LEFTOVERS).await,
        format!("gone {temporary}"),
        "the evaluation's build folder is cleaned away"
    );

    project.holds("flake.lock", "{ }");
    assert_eq!(said(&project, PROBE).await, "yes");
    assert_eq!(
        nix.runs(),
        2,
        "a changed lock evaluates the dev shell again"
    );
}

#[tokio::test]
async fn command_outwaiting_the_dev_shell_runs_as_a_job() {
    let nix = FakeNix::installed();
    nix.answers(&format!("sleep 1\n{DEV_ENV}"));
    let project = Project::open();
    project.holds("flake.nix", "{ }");

    let reply = project
        .call(BASH, json!({ "command": PROBE, "timeout": 100 }))
        .await
        .expect("call input should parse");
    assert!(!reply.is_failed(), "{}", reply.text());
    assert!(reply.text().contains("job 1"), "{}", reply.text());

    let ended = project.toolbox().jobs().notices().wait().await;
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert!(ended[0].text().contains("exited 0"), "{}", ended[0].text());
    let output = project
        .call(JOB, json!({ "action": "output", "id": 1 }))
        .await
        .expect("call input should parse");
    assert!(output.text().ends_with("yes"), "{}", output.text());
}

#[tokio::test]
async fn job_stopped_while_the_dev_shell_evaluates_never_runs() {
    let nix = FakeNix::installed();
    nix.answers(&format!("sleep 1\n{DEV_ENV}"));
    let project = Project::open();
    project.holds("flake.nix", "{ }");

    let reply = project
        .call(BASH, json!({ "command": "touch ran", "timeout": 100 }))
        .await
        .expect("call input should parse");
    assert!(reply.text().contains("job 1"), "{}", reply.text());
    let stopped = project
        .call(JOB, json!({ "action": "stop", "id": 1 }))
        .await
        .expect("call input should parse");
    assert!(!stopped.is_failed(), "{}", stopped.text());

    assert!(project.toolbox().jobs().notices().wait().await.is_empty());
    assert_eq!(said(&project, PROBE).await, "yes");
    assert!(!project.at("ran").exists(), "a stopped job started later");
}

#[tokio::test]
async fn failed_dev_shell_is_reported_and_the_command_still_runs() {
    let nix = FakeNix::installed();
    nix.answers("echo 'error: the flake is broken' >&2\nexit 1");
    let project = Project::open();
    project.holds("flake.nix", "{ }");

    let first = said(&project, PROBE).await;
    assert!(first.contains("the flake is broken"), "{first}");
    assert!(first.ends_with("\n\nplain"), "{first}");

    let again = said(&project, PROBE).await;
    assert!(!again.contains("the flake is broken"), "{again}");
    assert!(again.ends_with("\n\nplain"), "{again}");
}
