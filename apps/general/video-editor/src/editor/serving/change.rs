use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rikka_app::prelude::*;
use rikka_tool::Reply;
use tokio::sync::oneshot;
use video_editor_analysis::Analyses;
use video_editor_assistant::{Change, ClipRef, Needs, Provided, compose, needs};
use video_editor_project::{ClipId, Timecode};

use super::{Answer, reply};
use crate::editor::VideoEditor;

type Gathered = (Result<Provided, String>, Change, Answer);

struct Hearings {
    analyses: Arc<Analyses>,
    clips: Vec<(ClipRef, PathBuf, Range<Duration>)>,
}

impl VideoEditor {
    pub(super) fn change(&mut self, change: Change, answer: Answer) {
        if let Err(refusal) = self.ready() {
            return reply(answer, Err(refusal));
        }
        let needs = needs(self.project(), &change);
        if needs == Needs::default() {
            return self.land(&change, &Provided::default(), answer);
        }
        let hearings = match needs.loudness.is_empty() {
            true => None,
            false => match self.hearings(&needs.loudness) {
                Ok(hearings) => Some(hearings),
                Err(refusal) => return reply(answer, Err(refusal)),
            },
        };
        skip_view();
        spawn(
            async move { (gather(needs.paths, hearings).await, change, answer) },
            |editor: &mut VideoEditor, (gathered, change, answer): Gathered| match gathered {
                Ok(provided) => editor.land(&change, &provided, answer),
                Err(refusal) => reply(answer, Err(format!("Nothing was changed: {refusal}"))),
            },
        );
    }

    fn hearings(&self, clips: &[ClipRef]) -> Result<Hearings, String> {
        let project = self.project();
        let rate = project.rate();
        let mut heard = Vec::with_capacity(clips.len());
        for clip in clips {
            let (_, found) = project
                .locate(ClipId::from_number(clip.0))
                .ok_or_else(|| format!("there is no clip c{}", clip.0))?;
            let media = found
                .media()
                .and_then(|media| project.media(media))
                .ok_or_else(|| format!("c{} is no footage", clip.0))?;
            let first = found.source_in();
            let past = found.source_at(found.end() - 1) + 1;
            heard.push((
                *clip,
                media.path().to_path_buf(),
                rate.start_of(first)..rate.start_of(past),
            ));
        }
        Ok(Hearings {
            analyses: self.analyser()?,
            clips: heard,
        })
    }

    fn land(&mut self, change: &Change, provided: &Provided, answer: Answer) {
        if let Err(refusal) = self.ready() {
            return reply(answer, Err(refusal));
        }
        let composed = match compose(self.project(), self.transport.frame(), change, provided) {
            Ok(composed) => composed,
            Err(refusal) => return reply(answer, Err(format!("Nothing was changed: {refusal}"))),
        };
        let changed = self.document.commit(composed.project, &change.name);
        if changed {
            self.adopt_selection(&composed.selected);
            self.changed();
            if let Some(frame) = composed.frame {
                self.place_playhead(frame);
            }
        }
        let project = self.project();
        let mut text = match changed {
            true => format!("\"{}\" is one undo step.\n", change.name),
            false => "Nothing changed.\n".to_owned(),
        };
        for note in &composed.notes {
            text.push_str(note);
            text.push('\n');
        }
        text.push_str(&format!(
            "The project now lasts {} ({} frames).",
            Timecode::from_frame(project.end(), project.rate()),
            project.end()
        ));
        reply(answer, Ok(Reply::new(text)));
    }
}

async fn gather(paths: Vec<PathBuf>, hearings: Option<Hearings>) -> Result<Provided, String> {
    let mut provided = Provided::default();
    if !paths.is_empty() {
        let probed = tokio::task::spawn_blocking(move || {
            paths
                .into_iter()
                .map(|path| {
                    let probed = crate::probe::footage(&path)
                        .map_err(|error| format!("{} cannot be used: {error}", path.display()));
                    (path, probed)
                })
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|error| format!("probing stopped: {error}"))?;
        for (path, media) in probed {
            provided.media.insert(path, media?);
        }
    }
    if let Some(Hearings { analyses, clips }) = hearings {
        let asked: Vec<_> = clips
            .into_iter()
            .map(|(clip, path, span)| {
                let (sender, heard) = oneshot::channel();
                analyses.hearing(&path, move |result| {
                    let _ = sender.send(result);
                });
                (clip, path, span, heard)
            })
            .collect();
        for (clip, path, span, heard) in asked {
            let hearing = heard
                .await
                .map_err(|_| "the analysis stopped".to_owned())?
                .map_err(|error| format!("{}: {error}", path.display()))?;
            provided
                .loudness
                .insert(clip, hearing.loudness.integrated_over(span));
        }
    }
    Ok(provided)
}
