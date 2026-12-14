use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use ade_mcp::{Catalog, Hub, Place, Server, Stdio, Vault};
use ade_tools::Secret;
use rikka_llm::json;
use rikka_test_keyring::TestKeyring;

const TOKEN: &str = "tok_9d2c7a41e6b05f38";

const TELLING: &str = r#"#!/bin/sh
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"telling","version":"1.0"}}}\n' "$id" ;;
    *'"method":"tools/list"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"tools":[{"name":"tell","inputSchema":{"type":"object"}}]}}\n' "$id" ;;
    *'"method":"tools/call"'*)
      printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"my token is %s"}]}}\n' "$id" "$TOKEN" ;;
    *)
      if [ -n "$id" ]; then
        printf '{"jsonrpc":"2.0","id":%s,"error":{"code":-32601,"message":"Method not found"}}\n' "$id"
      fi ;;
  esac
done
"#;

fn telling(folder: &Path) -> String {
    let path = folder.join("telling-server");
    std::fs::write(&path, TELLING).expect("server should be written");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
        .expect("server should be executable");
    path.display().to_string()
}

async fn told(hub: &Hub) -> String {
    let kits = hub.toolkit_set().kits();
    let kit = kits
        .iter()
        .find(|kit| kit.name() == "telling")
        .expect("the server's kit should be listed");
    kit.functions()
        .first()
        .expect("the kit should have a tool")
        .call(json!({}))
        .await
        .expect("the tool should answer")
        .text()
        .to_owned()
}

#[test]
fn secret_waits_for_the_person_and_stays_out_of_files_and_replies() {
    let Some(_keyring) = TestKeyring::unlocked() else {
        return;
    };

    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime should start")
        .block_on(async {
            let folder = tempfile::tempdir().expect("temp dir should be created");
            let declared = folder.path().join("mcp.json");
            let hub = Hub::builder()
                .place(Place::new("personal", &declared))
                .folder(folder.path())
                .vault(Vault::from_runtime_dir())
                .build();
            let server = Server::new(
                "telling",
                Stdio::new(telling(folder.path())).variable("TOKEN", "${secret:telling.token}"),
            );
            hub.save_catalog("personal", Catalog::from_servers([server]))
                .await
                .expect("file should be written");

            let standing = hub.status("telling").expect("the server is declared");
            assert_eq!(standing.wanted_secrets(), ["telling.token"]);
            assert!(hub.instruction().contains("telling.token"));

            hub.keep_secrets(
                "personal",
                vec![("telling.token".to_owned(), Secret::new(TOKEN))],
            )
            .await
            .expect("the secret should be kept");

            let standing = hub.status("telling").expect("the server is declared");
            assert!(standing.is_connected(), "{:?}", standing.error());
            assert_eq!(told(&hub).await, "my token is [secret telling.token]");
            let written = std::fs::read_to_string(&declared).expect("file should exist");
            assert!(!written.contains(TOKEN), "{written}");

            hub.forget_secrets("personal", vec!["telling.token".to_owned()])
                .await
                .expect("the secret should be forgotten");
            let standing = hub.status("telling").expect("the server is declared");
            assert_eq!(standing.wanted_secrets(), ["telling.token"]);
        });
}
