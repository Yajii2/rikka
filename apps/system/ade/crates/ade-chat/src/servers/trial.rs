use ade_mcp::{Hub, Server, ServerStatus};
use ade_thread::Secret;

use crate::servers::offered::{Listed, Offered};

#[derive(Debug)]
pub(crate) enum Trial {
    Idle,
    Trying(Server),
    Reached(Vec<Listed>),
    Locked,
    Wanting(Vec<String>),
    Failed(String),
}

impl Trial {
    pub(crate) fn is_trying(&self) -> bool {
        matches!(self, Trial::Trying(_))
    }

    pub(crate) async fn run(
        hub: Hub,
        server: Server,
        place: String,
        secrets: Vec<(String, Secret)>,
    ) -> Trial {
        Trial::from_standing(&hub.probe(server, &place, &secrets).await)
    }

    fn from_standing(standing: &ServerStatus) -> Trial {
        if standing.needs_sign_in() {
            return Trial::Locked;
        }
        if !standing.wanted_secrets().is_empty() {
            return Trial::Wanting(standing.wanted_secrets().to_vec());
        }
        match standing.error() {
            Some(trouble) => Trial::Failed(trouble.to_owned()),
            None => Trial::Reached(Offered::Tools.listed(standing)),
        }
    }
}
