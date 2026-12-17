const AREA_SEPARATOR: &str = ", ";

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Place {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country_code: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
}

impl Place {
    #[must_use]
    pub fn from_setting(value: serde_json::Value) -> Option<Place> {
        serde_json::from_value::<Place>(value)
            .ok()
            .filter(Place::is_valid)
    }

    #[must_use]
    pub fn same_spot(&self, other: &Place) -> bool {
        rounded(self.latitude) == rounded(other.latitude)
            && rounded(self.longitude) == rounded(other.longitude)
    }

    #[must_use]
    pub fn area(&self) -> Option<String> {
        let parts: Vec<&str> = [self.region.as_deref(), self.country.as_deref()]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty() && *part != self.name)
            .collect();
        (!parts.is_empty()).then(|| parts.join(AREA_SEPARATOR))
    }

    pub(crate) fn is_valid(&self) -> bool {
        (-90.0..=90.0).contains(&self.latitude) && (-180.0..=180.0).contains(&self.longitude)
    }
}

pub(crate) fn rounded(degrees: f64) -> f64 {
    (degrees * 100.0).round() / 100.0
}
