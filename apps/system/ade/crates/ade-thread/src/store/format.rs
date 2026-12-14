use std::path::Path;

use rikka_fs::Replace;
use rikka_llm::Media;
use sha2::{Digest, Sha256};

use crate::attachment::Attachment;
use crate::call::Call;
use crate::replay::Replay;
use crate::round::Round;
use crate::thread::Summary;
use crate::turn::{Body, Speaker, Turn, TurnText};

pub(super) const META: &str = "meta.json";
pub(crate) const JOURNAL: &str = "turns.jsonl";
pub(crate) const BLOBS: &str = "blobs";

pub(super) fn read_summary(at: &Path) -> std::result::Result<Summary, String> {
    let text = std::fs::read_to_string(at).map_err(|error| error.to_string())?;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

pub(super) fn write_blob(at: &Path, bytes: &[u8]) -> std::io::Result<()> {
    Replace::new(at).private().write(bytes)
}

pub(super) fn encode_line(line: &Line) -> std::io::Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(line).map_err(std::io::Error::other)?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub(super) fn stored(turn: &Turn, blobs: &Path) -> std::io::Result<StoredTurn> {
    let body = turn.body();
    let mut attached = Vec::with_capacity(body.attachments().len());
    for attachment in body.attachments() {
        attached.push(blob(attachment, blobs)?);
    }
    let (pictured, displayed) = showings(body.rounds(), blobs)?;
    Ok(StoredTurn {
        speaker: turn.speaker(),
        text: body.text().to_owned(),
        expanded: body.expanded().map(str::to_owned),
        model: body.model().to_owned(),
        replay: body.replay().cloned(),
        context: body.context().to_vec(),
        connected: body.connected().to_vec(),
        instructions: body.instructions().map(<[String]>::to_vec),
        attached,
        rounds: body.rounds().to_vec(),
        pictured,
        shown: displayed,
        at: turn.at(),
    })
}

pub(super) fn running_line(
    written: Option<&Body>,
    turn: &Turn,
    blobs: &Path,
) -> std::io::Result<Option<Line>> {
    let body = turn.body();
    let Some(written) = written.filter(|written| written.shares_head(&body)) else {
        return Ok(Some(Line::Running(stored(turn, blobs)?)));
    };
    let kept = written
        .rounds()
        .iter()
        .zip(body.rounds())
        .take_while(|(was, now)| was == now)
        .count();
    let spoken = spoken(written, &body);
    let unchanged = kept == written.rounds().len() && kept == body.rounds().len();
    if unchanged && matches!(spoken, Spoken::Same) {
        return Ok(None);
    }
    let rounds = body.rounds()[kept..].to_vec();
    let (pictured, shown) = showings(&rounds, blobs)?;
    Ok(Some(Line::Grown(Growth {
        at: turn.at(),
        kept,
        rounds,
        pictured,
        shown,
        spoken,
    })))
}

fn spoken(written: &Body, body: &Body) -> Spoken {
    let (was, now) = (written.text(), body.text());
    if written.replay() != body.replay() || !now.starts_with(was) {
        return Spoken::Now {
            text: now.to_owned(),
            replay: body.replay().cloned(),
        };
    }
    match &now[was.len()..] {
        "" => Spoken::Same,
        more => Spoken::More(more.to_owned()),
    }
}

fn showings(rounds: &[Round], blobs: &Path) -> std::io::Result<(Vec<Showing>, Vec<Showing>)> {
    let mut pictured = Vec::new();
    let mut displayed = Vec::new();
    for call in rounds.iter().flat_map(Round::calls) {
        for picture in call.pictured() {
            pictured.push(Showing {
                call: call.id().to_owned(),
                attachment: blob(picture, blobs)?,
            });
        }
        for picture in call.displayed() {
            displayed.push(Showing {
                call: call.id().to_owned(),
                attachment: blob(picture, blobs)?,
            });
        }
    }
    Ok((pictured, displayed))
}

fn blob(attachment: &Attachment, blobs: &Path) -> std::io::Result<StoredAttachment> {
    let digest = digested(attachment.data());
    let at = blobs.join(&digest);
    if !at.exists() {
        write_blob(&at, attachment.data())?;
    }
    Ok(StoredAttachment {
        name: attachment.name().to_owned(),
        media: attachment.media().mime().to_owned(),
        digest,
    })
}

pub(crate) fn restored(stored: StoredTurn, blobs: &Path) -> Body {
    let attachments = stored
        .attached
        .iter()
        .filter_map(|entry| match attached(entry, blobs) {
            Ok(attachment) => Some(attachment),
            Err(reason) => {
                tracing::warn!("failed to parse {}: {reason}", entry.name);
                None
            }
        })
        .collect();
    let mut rounds = stored.rounds;
    for showing in &stored.pictured {
        restore(&mut rounds, showing, blobs, Call::picture);
    }
    for showing in &stored.shown {
        restore(&mut rounds, showing, blobs, Call::display);
    }
    Body::new(
        TurnText {
            text: stored.text,
            expanded: stored.expanded,
            replay: stored.replay,
            context: stored.context,
            connected: stored.connected,
            instructions: stored.instructions,
            model: stored.model,
        },
        attachments,
        rounds,
    )
}

fn restore(
    rounds: &mut [Round],
    showing: &Showing,
    blobs: &Path,
    place: impl FnOnce(&mut Call, Attachment),
) {
    let call = rounds
        .iter_mut()
        .find_map(|round| round.call(&showing.call));
    match (call, attached(&showing.attachment, blobs)) {
        (Some(call), Ok(picture)) => place(call, picture),
        (None, _) => {}
        (Some(_), Err(reason)) => {
            tracing::warn!("failed to parse {}: {reason}", showing.attachment.name);
        }
    }
}

fn attached(stored: &StoredAttachment, blobs: &Path) -> std::result::Result<Attachment, String> {
    let data = std::fs::read(blobs.join(&stored.digest)).map_err(|error| error.to_string())?;
    let media = Media::from_mime(&stored.media)
        .ok_or_else(|| format!("{} is not a type a message carries", stored.media))?;
    Attachment::new(&stored.name, media, data).map_err(|error| error.to_string())
}

pub(super) fn digested(data: &[u8]) -> String {
    rikka_types::hex::encode(Sha256::digest(data))
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Line {
    Turn(StoredTurn),
    Running(StoredTurn),
    Grown(Growth),
    Shed,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Growth {
    at: u64,
    kept: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rounds: Vec<Round>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pictured: Vec<Showing>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    shown: Vec<Showing>,
    #[serde(default, skip_serializing_if = "Spoken::is_same")]
    spoken: Spoken,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Spoken {
    #[default]
    Same,
    More(String),
    Now {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replay: Option<Replay>,
    },
}

impl Spoken {
    fn is_same(&self) -> bool {
        matches!(self, Spoken::Same)
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct StoredTurn {
    pub(crate) speaker: Speaker,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) expanded: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) replay: Option<Replay>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) context: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) connected: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) instructions: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) attached: Vec<StoredAttachment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) rounds: Vec<Round>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) pictured: Vec<Showing>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) shown: Vec<Showing>,
    pub(crate) at: u64,
}

impl StoredTurn {
    pub(super) fn grow(&mut self, growth: Growth) -> bool {
        if growth.kept > self.rounds.len() {
            return false;
        }
        self.rounds.truncate(growth.kept);
        let rounds = &self.rounds;
        let kept = |showing: &Showing| {
            rounds
                .iter()
                .flat_map(Round::calls)
                .any(|call| call.id() == showing.call)
        };
        self.pictured.retain(kept);
        self.shown.retain(kept);
        self.rounds.extend(growth.rounds);
        self.pictured.extend(growth.pictured);
        self.shown.extend(growth.shown);
        match growth.spoken {
            Spoken::Same => {}
            Spoken::More(more) => self.text.push_str(&more),
            Spoken::Now { text, replay } => {
                self.text = text;
                self.replay = replay;
            }
        }
        self.at = growth.at;
        true
    }
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct StoredAttachment {
    name: String,
    media: String,
    digest: String,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Showing {
    call: String,
    #[serde(flatten)]
    attachment: StoredAttachment,
}
