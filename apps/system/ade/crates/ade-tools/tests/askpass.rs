use ade_tools::BASH;
use rikka_llm::json;

use crate::support::Project;

const HELPER: &str = "RIKKA_ASKPASS_HELPER_PATH";

#[tokio::test]
async fn helper_learns_why_a_caller_sudo_did_not_start_is_refused() {
    let helper = std::env::var_os(HELPER).expect("the test names the askpass helper");
    let project = Project::fitted(|setup| setup.askpass(helper));

    let reply = project
        .call(BASH, json!({ "command": "\"$SUDO_ASKPASS\" 'Password:'" }))
        .await
        .expect("call input should parse");

    assert!(reply.is_failed(), "{}", reply.text());
    assert!(
        reply
            .text()
            .contains("ADE refused: the helper was not started by sudo"),
        "{}",
        reply.text()
    );
}
