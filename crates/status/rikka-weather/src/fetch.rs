use std::time::Duration;

use serde::de::DeserializeOwned;

use crate::error::{Error, Result};
use crate::nominatim;
use crate::open_meteo::{air, forecast, geocoding};

const USER_AGENT: &str = concat!(
    "Rikka/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/project-rikka/rikka)"
);
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Debug)]
pub(crate) struct Fetcher {
    client: rikka_net::Client,
}

impl Fetcher {
    pub(crate) fn new() -> Result<Fetcher> {
        let client = rikka_net::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(PATIENCE)
            .build()?;
        Ok(Fetcher { client })
    }

    async fn text(&self, url: &str, query: &[(&'static str, String)]) -> Result<String> {
        Ok(self
            .client
            .get(url)
            .query(query)
            .send()
            .await?
            .error_for_status()
            .await?
            .text()
            .await?)
    }

    pub(crate) async fn forecast(&self, latitude: f64, longitude: f64) -> Result<String> {
        self.text(forecast::URL, &forecast::query(latitude, longitude))
            .await
    }

    pub(crate) async fn air(&self, latitude: f64, longitude: f64) -> Result<String> {
        self.text(air::URL, &air::query(latitude, longitude)).await
    }

    pub(crate) async fn geocode(
        &self,
        name: &str,
        country: Option<&str>,
        language: &str,
        count: usize,
    ) -> Result<String> {
        self.text(
            geocoding::URL,
            &geocoding::query(name, country, language, count),
        )
        .await
    }

    pub(crate) async fn look_up(
        &self,
        name: &str,
        country: Option<&str>,
        language: &str,
        count: usize,
    ) -> Result<String> {
        self.text(
            nominatim::SEARCH,
            &nominatim::search(name, country, language, count),
        )
        .await
    }
}

pub(crate) fn parsed<T: DeserializeOwned>(body: &str) -> Result<T> {
    serde_json::from_str(body).map_err(|error| Error::Unreadable(error.to_string()))
}
