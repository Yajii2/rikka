use rikka_tzdata::{Country, Tzdata};

const ZONE_TABLE: &str = "\
# tzdb timezone descriptions
#
JP\t+353916+1394441\tAsia/Tokyo
US\t+404251-0740023\tAmerica/New_York\tEastern (most areas)
AR\t-3436-05827\tAmerica/Argentina/Buenos_Aires\tBuenos Aires (BA, CF)
GB\t+513030-0000731\tEurope/London
XX\t+99\tBroken/Row
";

const COUNTRY_TABLE: &str = "\
# ISO 3166 alpha-2 country codes
JP\tJapan
GB\tBritain (UK)
";

fn tzdata() -> (tempfile::TempDir, Tzdata) {
    let root = tempfile::tempdir().expect("a temporary folder");
    std::fs::write(root.path().join("zone.tab"), ZONE_TABLE).expect("zone.tab is written");
    std::fs::write(root.path().join("iso3166.tab"), COUNTRY_TABLE).expect("iso3166.tab is written");
    let tzdata = Tzdata::at(root.path());
    (root, tzdata)
}

fn near(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-4
}

#[test]
fn zones_carry_their_principal_city_in_signed_degrees() {
    let (_root, tzdata) = tzdata();
    let cases = [
        (
            "Asia/Tokyo",
            "JP",
            35.0 + 39.0 / 60.0 + 16.0 / 3600.0,
            139.0 + 44.0 / 60.0 + 41.0 / 3600.0,
        ),
        (
            "America/New_York",
            "US",
            40.0 + 42.0 / 60.0 + 51.0 / 3600.0,
            -(74.0 + 23.0 / 3600.0),
        ),
        (
            "America/Argentina/Buenos_Aires",
            "AR",
            -(34.0 + 36.0 / 60.0),
            -(58.0 + 27.0 / 60.0),
        ),
        (
            "Europe/London",
            "GB",
            51.0 + 30.0 / 60.0 + 30.0 / 3600.0,
            -(7.0 / 60.0 + 31.0 / 3600.0),
        ),
    ];
    for (name, country, latitude, longitude) in cases {
        let zone = tzdata.zone(name).expect(name);
        assert_eq!(zone.country, country, "{name}");
        assert!(near(zone.latitude, latitude), "{name}: {}", zone.latitude);
        assert!(
            near(zone.longitude, longitude),
            "{name}: {}",
            zone.longitude
        );
    }
    assert_eq!(
        tzdata.zones().len(),
        cases.len(),
        "the malformed row is skipped"
    );
    assert_eq!(tzdata.zone("Broken/Row"), None);
}

#[test]
fn countries_are_listed_by_code() {
    let (_root, tzdata) = tzdata();
    assert_eq!(
        tzdata.countries(),
        [
            Country {
                code: "JP".to_owned(),
                name: "Japan".to_owned()
            },
            Country {
                code: "GB".to_owned(),
                name: "Britain (UK)".to_owned()
            },
        ]
    );
}

#[test]
fn missing_tables_read_as_empty() {
    let root = tempfile::tempdir().expect("a temporary folder");
    let tzdata = Tzdata::at(root.path());
    assert!(tzdata.zones().is_empty());
    assert!(tzdata.countries().is_empty());
}
