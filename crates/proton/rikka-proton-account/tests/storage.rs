use rikka_proton_account::{Quota, Storage, User};
use serde_json::{Value, json};

const GIB: u64 = 1 << 30;

fn user(fields: Value) -> User {
    let mut wire = json!({ "ID": "user-value", "UsedSpace": 3 * GIB, "MaxSpace": 500 * GIB });
    let (Value::Object(wire_fields), Value::Object(extra)) = (&mut wire, fields) else {
        unreachable!("user fixtures are objects");
    };
    wire_fields.extend(extra);
    serde_json::from_value(wire).unwrap()
}

#[test]
fn storage_follows_the_plan_layout() {
    let pooled = Storage::Pooled(Quota {
        used: 3 * GIB,
        max: 500 * GIB,
    });
    let cases = [
        ("pooled plan", json!({}), pooled),
        (
            "pooled plan with null drive limit",
            json!({ "MaxBaseSpace": 500 * GIB, "MaxDriveSpace": null }),
            pooled,
        ),
        (
            "split plan",
            json!({
                "UsedBaseSpace": GIB / 2,
                "MaxBaseSpace": GIB,
                "UsedDriveSpace": 2 * GIB,
                "MaxDriveSpace": 5 * GIB,
            }),
            Storage::Split {
                base: Quota {
                    used: GIB / 2,
                    max: GIB,
                },
                drive: Quota {
                    used: 2 * GIB,
                    max: 5 * GIB,
                },
            },
        ),
    ];

    for (name, fields, expected) in cases {
        assert_eq!(user(fields).storage(), expected, "{name}");
    }
}

#[test]
fn split_storage_survives_the_stored_profile() {
    let user = user(json!({ "MaxBaseSpace": GIB, "MaxDriveSpace": 5 * GIB }));

    let stored: User = serde_json::from_slice(&serde_json::to_vec(&user).unwrap()).unwrap();

    assert_eq!(stored.storage(), user.storage());
}

#[test]
fn share_is_bounded() {
    let cases = [
        (Quota { used: 0, max: 0 }, 0.0),
        (Quota { used: 1, max: 4 }, 0.25),
        (Quota { used: 9, max: 4 }, 1.0),
    ];

    for (quota, share) in cases {
        assert_eq!(quota.share(), share, "{quota:?}");
    }
}
