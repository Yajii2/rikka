use std::time::Duration;

use rikka_app::Sender;
use tokio::sync::oneshot;
use video_editor_assistant::{Order, Source, ToolHost, ToolResponse};

use crate::editor::VideoEditor;

const READING: Duration = Duration::from_secs(180);
const RENDERING: Duration = Duration::from_secs(600);
const ANALYSING: Duration = Duration::from_secs(3600);
const EXPORTING: Duration = Duration::from_secs(6 * 3600);

pub(crate) struct WindowToolHost {
    sender: Sender<VideoEditor>,
}

impl WindowToolHost {
    pub(crate) fn new(sender: Sender<VideoEditor>) -> Self {
        Self { sender }
    }
}

fn patience(order: &Order) -> Duration {
    match order {
        Order::Export(_) => EXPORTING,
        Order::Shots(_) | Order::Change(_) => ANALYSING,
        Order::Listen(listening) => match listening.source {
            Source::Program => RENDERING,
            Source::Media(_) => ANALYSING,
        },
        Order::View(_) | Order::Media(_) | Order::Open(_) => RENDERING,
        Order::Project(_)
        | Order::Settings(_)
        | Order::History(_)
        | Order::Save(_)
        | Order::New(_) => READING,
    }
}

impl ToolHost for WindowToolHost {
    fn handle(&self, order: Order) -> ToolResponse {
        let patience = patience(&order);
        let (answer, reply) = oneshot::channel();
        let sent = self.sender.send(move |editor: &mut VideoEditor| {
            editor.serve(order, answer);
        });
        Box::pin(async move {
            sent.map_err(|_| "the Video Editor window has closed".to_owned())?;
            match tokio::time::timeout(patience, reply).await {
                Ok(Ok(result)) => result,
                Ok(Err(_)) => Err("the Video Editor window closed before it answered".to_owned()),
                Err(_) => Err("the Video Editor did not answer in time".to_owned()),
            }
        })
    }
}
