use ade_tools::{Masks, Secret};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};

const TOKEN: &str = "s3cr\"et/to+ken=value~1";

fn uri_component(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(byte).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}

fn hex(text: &str) -> String {
    text.bytes().map(|byte| format!("{byte:02x}")).collect()
}

#[test]
fn every_common_spelling_of_a_secret_is_masked() {
    let secret = Secret::new(TOKEN);
    let masks = Masks::new([("TOKEN", &secret)]);

    let spelled = [
        ("plain", format!("value: {TOKEN}.")),
        ("json", serde_json::json!({ "token": TOKEN }).to_string()),
        ("uri component", format!("?t={}&n=1", uri_component(TOKEN))),
        ("hex", format!("dump {}", hex(TOKEN))),
        ("hex upper", hex(TOKEN).to_uppercase()),
        (
            "basic auth",
            format!(
                "Authorization: Basic {}",
                STANDARD.encode(format!("me:{TOKEN}"))
            ),
        ),
        ("base64", STANDARD.encode(TOKEN)),
        ("base64 shifted", STANDARD.encode(format!("ab{TOKEN}"))),
        ("base64url", URL_SAFE_NO_PAD.encode(format!("x{TOKEN}"))),
    ];

    for (spelling, text) in spelled {
        let masked = masks.mask(&text);
        assert!(masked.contains("[secret TOKEN]"), "{spelling}: {masked}");
        assert!(!masked.contains(TOKEN), "{spelling}: {masked}");
    }
}

#[test]
fn text_without_secrets_is_untouched() {
    let secret = Secret::new(TOKEN);
    let masks = Masks::new([("TOKEN", &secret)]);
    let text = "nothing to see: s3cr et";
    assert_eq!(masks.mask(text), text);
    assert_eq!(Masks::default().mask(text), text);
}
