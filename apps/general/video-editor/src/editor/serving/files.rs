use std::path::PathBuf;

use rikka_app::prelude::*;
use rikka_tool::Reply;
use video_editor_assistant::{HistoryOrder, NewOrder, OpenOrder, SettingsOrder};
use video_editor_project::{Document, Edit, Format, Timecode};

use super::{Answer, reply};
use crate::editor::VideoEditor;
use crate::wording;

impl VideoEditor {
    pub(super) fn reformat_for(&mut self, order: SettingsOrder, answer: Answer) {
        if let Err(refusal) = self.ready() {
            return reply(answer, Err(refusal));
        }
        let from = self.project().format();
        let to = Format {
            rate: order.rate.unwrap_or(from.rate),
            width: order.width.unwrap_or(from.width),
            height: order.height.unwrap_or(from.height),
        };
        if from == to {
            skip_view();
            return reply(answer, Ok(Reply::new("The format is already that.")));
        }
        let frame = self.transport.frame();
        let project = match self.project().apply(&Edit::Reformat(to)) {
            Ok((project, _)) => project,
            Err(error) => return reply(answer, Err(format!("Nothing was changed: {error}"))),
        };
        self.document.commit(project, &order.name);
        self.changed();
        self.follow_rate(from.rate, frame);
        reply(
            answer,
            Ok(Reply::new(format!(
                "\"{}\" is one undo step: the project is {}×{} at {} fps and lasts {}.",
                order.name,
                to.width,
                to.height,
                rikka_prompt::number(to.rate.per_second()),
                Timecode::from_frame(self.project().end(), to.rate)
            ))),
        );
    }

    pub(super) fn travel(&mut self, order: HistoryOrder, answer: Answer) {
        if let Err(refusal) = self.ready() {
            return reply(answer, Err(refusal));
        }
        let (steps, undoing) = match order {
            HistoryOrder::Undo(steps) => (steps, true),
            HistoryOrder::Redo(steps) => (steps, false),
        };
        let mut moved = Vec::new();
        for _ in 0..steps {
            let change = match undoing {
                true => self.undo(),
                false => self.redo(),
            };
            match change {
                Some(change) => moved.push(wording::change(&change).to_string()),
                None => break,
            }
        }
        if moved.is_empty() {
            skip_view();
            return reply(
                answer,
                Err(format!(
                    "there is nothing to {}",
                    match undoing {
                        true => "undo",
                        false => "redo",
                    }
                )),
            );
        }
        reply(
            answer,
            Ok(Reply::new(format!(
                "{} {}.",
                match undoing {
                    true => "Undid",
                    false => "Redid",
                },
                moved.join(", ")
            ))),
        );
    }

    pub(super) fn save_for(&mut self, path: Option<PathBuf>, answer: Answer) {
        let target = path.or_else(|| self.document.path().map(std::path::Path::to_path_buf));
        match target {
            Some(target) => self.write(target, Some(answer)),
            None => {
                skip_view();
                reply(
                    answer,
                    Err("the project has no file yet; give `path`".to_owned()),
                );
            }
        }
    }

    pub(super) fn open_for(&mut self, order: OpenOrder, answer: Answer) {
        if let Err(refusal) = self.replaceable(order.discard) {
            return reply(answer, Err(refusal));
        }
        self.open_project(order.path, Some(answer));
    }

    pub(super) fn start_over_for(&mut self, order: NewOrder, answer: Answer) {
        if let Err(refusal) = self.replaceable(order.discard) {
            return reply(answer, Err(refusal));
        }
        self.hold(Document::new());
        reply(answer, Ok(Reply::new("Started an empty project.")));
    }

    fn replaceable(&mut self, discard: bool) -> Result<(), String> {
        self.ready()?;
        match self.is_modified() && !discard {
            true => Err(
                "the open project has unsaved changes; save it first, or pass `discard` to lose them"
                    .to_owned(),
            ),
            false => Ok(()),
        }
    }

    pub(in crate::editor) fn opened(&self) -> Reply {
        let project = self.project();
        let format = project.format();
        Reply::new(format!(
            "Opened \"{}\": {}×{} at {} fps, {} long, {} clip(s). Read it with Project; when media are missing the person is asked to find them.",
            self.name(),
            format.width,
            format.height,
            rikka_prompt::number(project.rate().per_second()),
            Timecode::from_frame(project.end(), project.rate()),
            project.clips().count()
        ))
    }
}
