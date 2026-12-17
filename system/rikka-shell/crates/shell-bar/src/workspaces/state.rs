use rikka_seam::{Payload, SeamClient, SeamError};
use rikka_session::workspaces::{self, COUNT, WorkspacesClient};
use rikka_ui::spawn;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shown {
    pub(crate) showing: usize,
    pub(crate) holding: [bool; COUNT],
}

impl Default for Shown {
    fn default() -> Shown {
        Shown {
            showing: 1,
            holding: [false; COUNT],
        }
    }
}

#[derive(Debug)]
pub(crate) struct Workspaces {
    seam: SeamClient,
    spaces: workspaces::State,
}

impl Workspaces {
    #[must_use]
    pub(crate) fn new(seam: SeamClient) -> Workspaces {
        Workspaces {
            seam,
            spaces: workspaces::State::default(),
        }
    }

    #[must_use]
    pub(crate) fn shown(&self, output: &str) -> Shown {
        self.spaces
            .display(output)
            .map_or_else(Shown::default, |displayed| Shown {
                showing: displayed.showing,
                holding: displayed.holding,
            })
    }

    #[must_use]
    pub(crate) fn changed(&mut self, spaces: workspaces::State, output: &str) -> bool {
        let shown = self.shown(output);
        self.spaces = spaces;
        shown != self.shown(output)
    }

    pub(crate) fn show(&self, output: &str, number: usize) {
        let reply = WorkspacesClient::new(self.seam.clone()).show(Some(output.to_owned()), number);
        spawn(reply, |reply: Result<Payload, SeamError>| {
            if let Err(error) = reply {
                tracing::warn!("failed to show workspace: {error}");
            }
        });
    }
}
