use rikka_weather::{Error, Place, Search};
use serde_json::json;

fn place(latitude: f64, longitude: f64) -> Place {
    Place {
        name: String::new(),
        region: None,
        country: None,
        country_code: None,
        latitude,
        longitude,
    }
}

#[test]
fn stored_places_are_read_leniently_but_never_out_of_range() {
    let cases = [
        (
            json!({"name": "Fuchu", "region": "Tokyo", "latitude": 35.67, "longitude": 139.48}),
            true,
        ),
        (json!({"name": "Fuchu", "latitude": 35.67}), false),
        (
            json!({"name": "Nowhere", "latitude": 120.0, "longitude": 0.0}),
            false,
        ),
        (json!("Fuchu"), false),
        (json!({}), false),
    ];
    for (stored, readable) in cases {
        assert_eq!(
            Place::from_setting(stored.clone()).is_some(),
            readable,
            "{stored}"
        );
    }
}

#[test]
fn places_in_one_forecast_cell_are_the_same_spot() {
    let station = place(35.6812, 139.7671);
    assert!(station.same_spot(&place(35.6849, 139.7698)));
    assert!(!station.same_spot(&place(35.69, 139.7671)));
}

#[test]
fn area_names_region_and_country_without_repeating_the_place() {
    let named = |name: &str, region: Option<&str>, country: Option<&str>| Place {
        name: name.to_owned(),
        region: region.map(str::to_owned),
        country: country.map(str::to_owned),
        ..place(0.0, 0.0)
    };
    let cases = [
        (
            named("Fuchu", Some("Tokyo"), Some("Japan")),
            Some("Tokyo, Japan"),
        ),
        (named("Tokyo", Some("Tokyo"), Some("Japan")), Some("Japan")),
        (named("Monaco", None, Some("Monaco")), None),
        (named("Somewhere", None, None), None),
    ];
    for (place, area) in cases {
        assert_eq!(place.area().as_deref(), area, "{}", place.name);
    }
}

#[tokio::test]
async fn search_refuses_anything_but_a_country_code() {
    for code in ["JPN", "J", "1A", ""] {
        assert_eq!(
            Search::new("Fuchu").country(code).run().await,
            Err(Error::InvalidCountry(code.to_owned())),
        );
    }
}
