mod host;

use std::sync::Arc;

use rikka_app::Sender;
use rikka_app::prelude::*;
use rikka_assist::ToolRegistration;
use video_editor_assistant::{KIT, ToolHost, functions, offering};

use crate::editor::VideoEditor;
use host::WindowToolHost;

pub(crate) fn serve_relay() -> rikka_app::Result<()> {
    rikka_i18n::embedded!().build()?.install();
    if let Err(error) = KIT.relay(tr!("video-editor.title")) {
        tracing::error!(%error, "failed to relay Video Editor's tools");
        std::process::exit(1);
    }
    Ok(())
}

pub(crate) fn seat(sender: Sender<VideoEditor>, title: String) -> Option<ToolRegistration> {
    let host: Arc<dyn ToolHost> = Arc::new(WindowToolHost::new(sender));
    let seated = offering(tr!("video-editor.title").as_str())
        .and_then(|offering| ToolRegistration::register(offering, title, functions(&host)?));
    seated
        .inspect_err(|error| tracing::warn!(%error, "failed to offer window tools"))
        .ok()
}
