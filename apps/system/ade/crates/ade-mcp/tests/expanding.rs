use std::collections::BTreeMap;

use ade_mcp::{
    Error, Http, Server, Stdio, Transport, referenced_secret, secret_name, secret_reference,
};

fn environment() -> BTreeMap<&'static str, &'static str> {
    BTreeMap::from([
        ("TOKEN", "hunter2"),
        ("HOME", "/home/someone"),
        ("EMPTY", ""),
    ])
}

fn filled(server: &Server) -> Result<Server, Error> {
    let environment = environment();
    server.expanded(
        |name| environment.get(name).map(|value| (*value).to_owned()),
        |_| None,
    )
}

#[test]
fn references_expand_with_fallbacks() {
    let cases = [
        ("${TOKEN}", "hunter2"),
        ("Bearer ${TOKEN}", "Bearer hunter2"),
        ("${HOME}/src:${TOKEN}", "/home/someone/src:hunter2"),
        ("${MISSING:-plan b}", "plan b"),
        ("${EMPTY:-fallback}", "fallback"),
        ("${TOKEN:-unused}", "hunter2"),
        ("$TOKEN", "$TOKEN"),
        ("${not a name}", "${not a name}"),
        ("${UNCLOSED", "${UNCLOSED"),
        ("plain", "plain"),
    ];

    for (input, expected) in cases {
        let server = Server::new(
            "one",
            Http::new("https://example.invalid").with_header("X", input),
        );
        let expanded = filled(&server).expect("every reference should resolve");
        let Transport::Http(http) = expanded.transport() else {
            panic!("it stays remote");
        };
        assert_eq!(http.headers()["X"], expected, "{input}");
    }
}

#[test]
fn secret_references_wait_for_the_keyring() {
    let server = Server::new(
        "github",
        Http::new("https://example.invalid/?key=${secret:github.key}")
            .with_header("Authorization", "Bearer ${secret:github.token}")
            .with_header("X-Home", "${HOME}"),
    );

    assert_eq!(
        server.secret_names().into_iter().collect::<Vec<_>>(),
        ["github.key", "github.token"]
    );
    match filled(&server) {
        Err(Error::Wanting { names }) => assert_eq!(names, ["github.key", "github.token"]),
        other => panic!("{other:?}"),
    }
}

#[test]
fn secret_references_round_trip() {
    let name = secret_name("my server", "Authorization");
    assert_eq!(name, "my-server.Authorization");
    let reference = secret_reference(&name);
    assert_eq!(reference, "${secret:my-server.Authorization}");
    assert_eq!(referenced_secret(&reference), Some(name.as_str()));
    assert_eq!(referenced_secret("Bearer ${secret:x}"), None);
    assert_eq!(referenced_secret("${secret:not one}"), None);
}

#[test]
fn missing_references_are_all_reported() {
    let server = Server::new(
        "github",
        Stdio::new("npx")
            .variable("A", "${FIRST_MISSING}")
            .variable("B", "${SECOND_MISSING} and ${FIRST_MISSING}"),
    );

    match filled(&server) {
        Err(Error::Unset { names }) => {
            assert_eq!(names, ["FIRST_MISSING", "SECOND_MISSING"]);
        }
        other => panic!("{other:?}"),
    }
}
