use std::collections::BTreeSet;

use rikka_nix::{Distribution, Document, Module};

const CATALOG: &str = r#"{
  "components": {
    "base": {"name": "Rikka desktop", "summary": "The session", "offer": "required", "version": "0.1.0", "installed": true},
    "browser": {"name": "Browser", "summary": "Browse the web", "offer": "selected", "version": "0.1.0", "installed": true},
    "cut": {"name": "Cut", "summary": "Edit video", "offer": "offered", "version": "0.2.0", "installed": false}
  }
}"#;

fn distribution() -> Distribution {
    Distribution::parse(CATALOG).expect("the fixture parses")
}

#[test]
fn apps_module_round_trips_choices() {
    let distribution = distribution();
    let mut apps = Module::Apps.blank();
    apps.set("rikka.apps.browser.enable", true)
        .expect("it sets");
    assert_eq!(
        distribution.chosen(&apps).expect("it reads"),
        BTreeSet::from(["browser".to_owned()])
    );

    let chosen = BTreeSet::from(["cut".to_owned(), "base".to_owned()]);
    distribution.choose(&mut apps, &chosen).expect("it writes");
    let written = Document::parse(apps.source()).expect("output should parse as Nix");
    assert_eq!(written.get::<bool>("rikka.apps.cut.enable"), Ok(Some(true)));
    assert_eq!(written.get::<bool>("rikka.apps.browser.enable"), Ok(None));
    assert_eq!(written.get::<bool>("rikka.apps.base.enable"), Ok(None));
    assert_eq!(
        distribution.chosen(&written).expect("it reads"),
        BTreeSet::from(["cut".to_owned()])
    );
}

#[test]
fn dropping_unoffered_keeps_only_optional_apps() {
    let sources = [
        "{ ... }:\n{\n  rikka.apps.browser.enable = true;\n  rikka.apps.retired.enable = true;\n  rikka.apps.base.enable = true;\n}\n",
        "{ ... }:\n{\n  rikka.apps = {\n    browser.enable = true;\n    retired = {\n      enable = true;\n    };\n  };\n}\n",
        "{ ... }:\n{\n  rikka = {\n    apps.base.enable = true;\n    apps.browser.enable = if true then true else false;\n  };\n}\n",
    ];
    let distribution = distribution();
    for source in sources {
        let mut apps = Document::parse(source).expect("the fixture parses");

        distribution.drop_unoffered(&mut apps).expect("it writes");

        let written = Document::parse(apps.source()).expect("output should parse as Nix");
        let left: Vec<String> = written
            .paths()
            .expect("it lists")
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(left, ["rikka.apps.browser.enable"], "{source}");
    }
}
