use std::sync::Arc;
use std::time::Duration;

use rikka_net::{Client as Http, RequestBuilder, Response};
use rikka_sync::{Mutex, MutexGuard};
use serde_json::Value;

use crate::client::Client;
use crate::error::{Error, Result};
use crate::jar::Jar;

const PATIENCE: Duration = Duration::from_secs(20);
const VISITOR_PAGE: &str = "https://www.youtube.com/sw.js_data";
const VISITOR_PREFIX: &str = "\"Cg";
const VISITOR_LEAST: usize = 20;
const DEFAULT_LANGUAGE: &str = "en";
const DEFAULT_REGION: &str = "US";
const AUTH_USER: &str = "0";

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Locale {
    pub language: String,
    pub region: String,
}

impl Locale {
    #[must_use]
    pub fn system() -> Locale {
        let locale = rikka_types::LocaleCategory::Messages.locale();
        Locale {
            language: locale
                .as_ref()
                .map(|locale| locale.language().to_owned())
                .filter(|language| !language.is_empty() && language != "C")
                .unwrap_or_else(|| DEFAULT_LANGUAGE.to_owned()),
            region: locale
                .as_ref()
                .and_then(|locale| locale.territory().map(str::to_ascii_uppercase))
                .unwrap_or_else(|| DEFAULT_REGION.to_owned()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PageId(String);

impl PageId {
    #[must_use]
    pub fn new(id: impl Into<String>) -> PageId {
        PageId(id.into())
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Identity<'a> {
    Account,
    Owner,
    Guest(Option<&'a str>),
}

#[derive(Debug)]
pub struct Innertube {
    http: Http,
    locale: Locale,
    jar: Option<Arc<Jar>>,
    page: Option<PageId>,
    visitor: Mutex<Option<String>>,
}

impl Innertube {
    #[must_use]
    pub fn new(locale: Locale, jar: Option<Jar>) -> Innertube {
        Innertube {
            http: Http::builder()
                .timeout(PATIENCE)
                .build()
                .unwrap_or_default(),
            locale,
            jar: jar.map(Arc::new),
            page: None,
            visitor: Mutex::new(None),
        }
    }

    #[must_use]
    pub fn acting_for(&self, page: Option<PageId>) -> Innertube {
        Innertube {
            http: self.http.clone(),
            locale: self.locale.clone(),
            jar: self.jar.clone(),
            page,
            visitor: Mutex::new(None),
        }
    }

    #[must_use]
    pub fn page(&self) -> Option<&PageId> {
        self.page.as_ref()
    }

    #[must_use]
    pub fn http(&self) -> &Http {
        &self.http
    }

    #[must_use]
    pub fn locale(&self) -> &Locale {
        &self.locale
    }

    #[must_use]
    pub fn is_signed_in(&self) -> bool {
        self.jar.is_some()
    }

    pub async fn call(&self, endpoint: &str, client: Client, payload: Value) -> Result<Value> {
        match self.jar {
            Some(_) => {
                self.post(endpoint, client, payload, Identity::Account)
                    .await
            }
            None => {
                let visitor = self.visitor().await;
                self.post(
                    endpoint,
                    client,
                    payload,
                    Identity::Guest(visitor.as_deref()),
                )
                .await
            }
        }
    }

    pub async fn post(
        &self,
        endpoint: &str,
        client: Client,
        mut payload: Value,
        identity: Identity<'_>,
    ) -> Result<Value> {
        let (visitor, on_behalf) = match identity {
            Identity::Guest(visitor) => (visitor, None),
            Identity::Account => (None, self.page.as_ref().map(PageId::as_str)),
            Identity::Owner => (None, None),
        };
        payload["context"] = client.context(visitor, on_behalf, &self.locale);
        client.decorate(&mut payload);
        let origin = client.origin();
        let request = self
            .http
            .post(format!(
                "{origin}/youtubei/v1/{endpoint}?prettyPrint=false&alt=json"
            ))
            .header("Accept", "*/*")
            .header("Origin", origin)
            .header("User-Agent", client.agent())
            .header("X-Youtube-Client-Name", client.number().to_string())
            .header("X-Youtube-Client-Version", client.version())
            .json(&payload);
        let request = self.identify(request, origin, identity)?;
        let jar = match identity {
            Identity::Account | Identity::Owner => self.jar.as_deref(),
            Identity::Guest(_) => None,
        };
        let response = request.send().await.map_err(Error::unreachable)?;
        let status = response.status().as_u16();
        if let Some(jar) = jar {
            let set: Vec<String> = response
                .headers()
                .get_all("set-cookie")
                .iter()
                .filter_map(|value| value.to_str().ok().map(str::to_owned))
                .collect();
            jar.absorb(&set).await;
        }
        let bytes = response.bytes().await.map_err(Error::unreachable)?;
        let answer: Value = serde_json::from_slice(&bytes)
            .map_err(|_| Error::Unreadable(format!("{endpoint} answered {status} with no JSON")))?;
        if let Some(error) = answer.get("error") {
            let message = error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("no reason given")
                .to_owned();
            return Err(Error::from_status(status, format!("{endpoint}: {message}")));
        }
        if !(200..300).contains(&status) {
            return Err(Error::from_status(
                status,
                format!("{endpoint} answered {status}"),
            ));
        }
        Ok(answer)
    }

    pub fn identify(
        &self,
        request: RequestBuilder,
        origin: &str,
        identity: Identity<'_>,
    ) -> Result<RequestBuilder> {
        let page = match identity {
            Identity::Guest(Some(visitor)) => {
                return Ok(request.header("X-Goog-Visitor-Id", visitor));
            }
            Identity::Guest(None) => return Ok(request),
            Identity::Account => self.page.as_ref(),
            Identity::Owner => None,
        };
        let jar = self
            .jar
            .as_deref()
            .ok_or_else(|| Error::Refused("no Google account is signed in".into()))?;
        let authorization = jar
            .authorization(origin)
            .ok_or_else(|| Error::Refused("the YouTube cookies are missing".into()))?;
        let request = request
            .header("Cookie", jar.header())
            .header("Authorization", authorization)
            .header("X-Origin", origin)
            .header("X-Goog-AuthUser", AUTH_USER);
        Ok(match page {
            Some(page) => request.header("X-Goog-PageId", page.as_str()),
            None => request,
        })
    }

    pub async fn visitor(&self) -> Option<String> {
        if let Some(known) = self.visitor_id().clone() {
            return Some(known);
        }
        match self.issued_visitor().await {
            Ok(issued) => {
                *self.visitor_id() = Some(issued.clone());
                Some(issued)
            }
            Err(error) => {
                tracing::warn!("no YouTube visitor id: {error}");
                None
            }
        }
    }

    pub fn adopt_visitor(&self, visitor: String) {
        *self.visitor_id() = Some(visitor);
    }

    async fn issued_visitor(&self) -> Result<String> {
        let request = self
            .http
            .get(VISITOR_PAGE)
            .header("User-Agent", Client::VisionOs.agent());
        let page = answered(request, "the visitor page")
            .await?
            .text()
            .await
            .map_err(Error::unreachable)?;
        visitor_in(&page).ok_or_else(|| Error::Unreadable("no visitor id".into()))
    }

    fn visitor_id(&self) -> MutexGuard<'_, Option<String>> {
        self.visitor.lock()
    }
}

pub async fn answered(request: RequestBuilder, what: &str) -> Result<Response> {
    let response = request.send().await.map_err(Error::unreachable)?;
    let status = response.status().as_u16();
    match response.is_success() {
        true => Ok(response),
        false => Err(Error::from_status(
            status,
            format!("{what} answered {status}"),
        )),
    }
}

fn visitor_in(page: &str) -> Option<String> {
    page.match_indices(VISITOR_PREFIX).find_map(|(at, _)| {
        let rest = &page[at + 1..];
        let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || "%_+=-".contains(c)))?;
        (end >= VISITOR_LEAST && rest[end..].starts_with('"')).then(|| rest[..end].to_owned())
    })
}
