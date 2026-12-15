use serde_json::{Map, Value, json};

use crate::innertube::Locale;

const DESKTOP_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const VISION_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
const IOS_AGENT: &str =
    "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)";
const MUSIC_ORIGIN: &str = "https://music.youtube.com";
const YOUTUBE_ORIGIN: &str = "https://www.youtube.com";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Client {
    Web,
    Music,
    VisionOs,
    Ios,
}

impl Client {
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Client::Web => "WEB",
            Client::Music => "WEB_REMIX",
            Client::VisionOs => "VISIONOS",
            Client::Ios => "IOS",
        }
    }

    #[must_use]
    pub fn version(self) -> &'static str {
        match self {
            Client::Web => "2.20261210.10.00",
            Client::Music => "1.20260707.12.00",
            Client::VisionOs => "1.02",
            Client::Ios => "20.10.4",
        }
    }

    #[must_use]
    pub fn number(self) -> u32 {
        match self {
            Client::Web => 1,
            Client::Music => 67,
            Client::VisionOs => 101,
            Client::Ios => 5,
        }
    }

    #[must_use]
    pub fn agent(self) -> &'static str {
        match self {
            Client::Web | Client::Music => DESKTOP_AGENT,
            Client::VisionOs => VISION_AGENT,
            Client::Ios => IOS_AGENT,
        }
    }

    #[must_use]
    pub fn origin(self) -> &'static str {
        match self {
            Client::Music => MUSIC_ORIGIN,
            Client::Web | Client::VisionOs | Client::Ios => YOUTUBE_ORIGIN,
        }
    }

    pub(crate) fn decorate(self, payload: &mut Value) {
        if self == Client::Music {
            payload["isAudioOnly"] = json!(true);
        }
    }

    pub(crate) fn context(
        self,
        visitor: Option<&str>,
        on_behalf: Option<&str>,
        locale: &Locale,
    ) -> Value {
        let mut client = Map::new();
        client.insert("hl".into(), json!(locale.language));
        client.insert("gl".into(), json!(locale.region));
        client.insert("clientName".into(), json!(self.name()));
        client.insert("clientVersion".into(), json!(self.version()));
        client.insert("userAgent".into(), json!(self.agent()));
        client.insert("utcOffsetMinutes".into(), json!(0));
        if let Some(visitor) = visitor {
            client.insert("visitorData".into(), json!(visitor));
        }
        let device = match self {
            Client::Web | Client::Music => json!({
                "osName": "Windows",
                "osVersion": "10.0",
                "platform": "DESKTOP",
                "clientFormFactor": "UNKNOWN_FORM_FACTOR",
                "browserName": "Chrome",
                "browserVersion": "131.0.0.0",
                "originalUrl": self.origin(),
            }),
            Client::VisionOs => json!({
                "deviceMake": "Apple",
                "deviceModel": "RealityDevice17,1",
                "osName": "visionOS",
                "osVersion": "26.5.23O471",
            }),
            Client::Ios => json!({
                "deviceMake": "Apple",
                "deviceModel": "iPhone16,2",
                "osName": "iPhone",
                "osVersion": "18.3.2.22D82",
            }),
        };
        if let Value::Object(device) = device {
            client.extend(device);
        }
        let mut user = Map::new();
        user.insert("lockedSafetyMode".into(), json!(false));
        if let Some(page) = on_behalf {
            user.insert("onBehalfOfUser".into(), json!(page));
        }
        json!({
            "client": client,
            "user": user,
            "request": { "useSsl": true, "internalExperimentFlags": [] },
        })
    }
}
