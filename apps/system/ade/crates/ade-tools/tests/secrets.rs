use ade_tools::{BASH, EDIT, QuestionEvent, Request, Response, SECRET, Secret};
use rikka_llm::json;

use crate::support::Project;

const TOKEN: &str = "tok_7f3a9c2e5b1d8f4a6c0e";

fn answering(project: &Project, answer: fn(&Request) -> Response) {
    let questions = project
        .toolbox()
        .questions()
        .expect("the main toolbox asks the person")
        .clone();
    let answering = questions.clone();
    questions.watch(move |event| {
        if let QuestionEvent::Posted(asking) = event {
            answering.answer(asking.id(), answer(asking.request()));
        }
    });
}

fn entering(request: &Request) -> Response {
    let Request::Secrets(asks) = request else {
        return Response::Declined;
    };
    Response::Secrets(
        asks.iter()
            .map(|ask| (ask.name().clone(), Secret::new(TOKEN)))
            .collect(),
    )
}

async fn given(project: &Project) {
    let reply = project
        .call(
            SECRET,
            json!({ "secrets": [{ "name": "API_TOKEN", "description": "The service's API token." }] }),
        )
        .await
        .expect("the request should be answered");
    assert!(!reply.is_failed(), "{}", reply.text());
    assert!(!reply.text().contains(TOKEN), "{}", reply.text());
}

#[tokio::test]
async fn entered_secret_reaches_commands_but_never_their_output() {
    let project = Project::open();
    answering(&project, entering);
    given(&project).await;

    let reply = project
        .call(
            BASH,
            json!({ "command": "printenv API_TOKEN; printf %s \"${API_TOKEN:0:7}\"; sleep 0.2; \
                                printf '%s\\n' \"${API_TOKEN:7}\"; printf 'me:%s' \"$API_TOKEN\" | base64 -w0" }),
        )
        .await
        .expect("the command should run");
    assert!(!reply.text().contains(TOKEN), "{}", reply.text());
    assert_eq!(
        reply.text().matches("[secret API_TOKEN]").count(),
        3,
        "{}",
        reply.text()
    );

    let logged = project
        .call(
            BASH,
            json!({ "command": "seq 1 20000; printenv API_TOKEN" }),
        )
        .await
        .expect("the command should run");
    assert!(!logged.text().contains(TOKEN), "{}", logged.text());
    let log = project.only_log();
    assert!(!log.contains(TOKEN));
    assert!(
        log.ends_with("[secret API_TOKEN]\n"),
        "{}",
        &log[log.len() - 40..]
    );
}

#[tokio::test]
async fn edits_show_a_file_holding_a_secret_masked() {
    let project = Project::open();
    answering(&project, entering);
    given(&project).await;
    project.holds(
        "config.toml",
        &format!("token = \"{TOKEN}\"\nname = \"a\"\n"),
    );

    let reply = project
        .call(
            EDIT,
            json!({ "path": "config.toml", "edits": [{ "old_string": "name = \"a\"", "new_string": "name = \"b\"" }] }),
        )
        .await
        .expect("the edit should apply");

    assert!(!reply.text().contains(TOKEN), "{}", reply.text());
    assert!(
        reply.text().contains("token = \"[secret API_TOKEN]\""),
        "{}",
        reply.text()
    );
}

#[tokio::test]
async fn declined_request_sets_nothing() {
    let project = Project::open();
    answering(&project, |_| Response::Declined);

    let reply = project
        .call(
            SECRET,
            json!({ "secrets": [{ "name": "API_TOKEN", "description": "The service's API token." }] }),
        )
        .await
        .expect("the request should be answered");

    assert!(reply.is_failed(), "{}", reply.text());
    let unset = project
        .call(BASH, json!({ "command": "printenv API_TOKEN" }))
        .await
        .expect("the command should run");
    assert!(unset.is_failed(), "{}", unset.text());
}

#[tokio::test]
async fn names_the_environment_depends_on_are_refused() {
    let project = Project::open();
    answering(&project, entering);

    for name in ["PATH", "LD_PRELOAD", "1ST", "has space", ""] {
        let refused = project
            .call(
                SECRET,
                json!({ "secrets": [{ "name": name, "description": "Anything." }] }),
            )
            .await;
        assert!(refused.is_err(), "{name:?} should be refused");
    }
}
