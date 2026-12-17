pub use rikka_secrets_protocol::names::SCHEMA_ATTRIBUTE as ATTRIBUTE;

pub const LLM: &str = "os.rikka.Llm";
pub const MCP: &str = "os.rikka.Mcp";
pub const DISCORD: &str = "os.rikka.Discord";
pub const MUSIC: &str = "os.rikka.Music";
pub const PROTON: &str = "os.rikka.Proton";
pub const REMOTE: &str = "os.rikka.Remote";
pub const MINECRAFT: &str = "os.rikka.Minecraft";
pub const TWITTER: &str = "os.rikka.Twitter";
pub const PIXIV: &str = "os.rikka.Pixiv";
pub const BILIBILI: &str = "os.rikka.Bilibili";
/// Secrets of SDK applications, keyed by [`APP_ID`] and [`APP_NAME`].
pub const APP: &str = "os.rikka.App";

pub const APP_ID: &str = "app";
pub const APP_NAME: &str = "name";

pub const ALL: [&str; 11] = [
    LLM, MCP, DISCORD, MUSIC, PROTON, REMOTE, MINECRAFT, TWITTER, PIXIV, BILIBILI, APP,
];
