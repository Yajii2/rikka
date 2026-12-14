use rikka_tool::Reply;
use video_editor_assistant::{ExportOrder, ExportRange};
use video_editor_export::{Order, Range, Resolution, Span, Summary};

use super::{Answer, reply};
use crate::editor::VideoEditor;

pub(in crate::editor) fn exported(summary: &Summary) -> Reply {
    let mut text = format!("Exported to {}", summary.path.display());
    if summary.frames > 1 {
        text.push_str(&format!(
            ": {} frames, {:.2} s{}",
            summary.frames,
            summary.duration.as_secs_f64(),
            match summary.sound {
                true => ", with sound",
                false => ", silent",
            }
        ));
    }
    if summary.offline > 0 {
        text.push_str(&format!(
            "; {} missing media file(s) rendered as gaps",
            summary.offline
        ));
    }
    if summary.undecodable > 0 {
        text.push_str(&format!(
            "; {} sound(s) could not be decoded and are silent",
            summary.undecodable
        ));
    }
    text.push('.');
    Reply::new(text)
}

impl VideoEditor {
    pub(super) fn export_for(&mut self, order: ExportOrder, answer: Answer) {
        if let Err(refusal) = self.ready() {
            return reply(answer, Err(refusal));
        }
        match self.ordered(&order) {
            Ok(job) => match self.start_export(job) {
                Ok(()) => self.export_waiters.push(answer),
                Err(trouble) => reply(answer, Err(trouble.to_string())),
            },
            Err(refusal) => reply(answer, Err(refusal)),
        }
    }

    fn ordered(&self, order: &ExportOrder) -> Result<Order, String> {
        let project = self.project();
        if project.is_empty() {
            return Err("the timeline is empty".to_owned());
        }
        let format = project.format();
        let mut settings = self.preferences.export();
        settings.target = order.target;
        if let Some(quality) = order.quality {
            settings.video = settings.video.with_preset(quality, format);
        }
        if let Some(side) = order.short_side {
            let resolution = Resolution::Short(side);
            if !resolution.fits(format) {
                return Err(format!(
                    "{side} px is more than four times the project's size"
                ));
            }
            settings.video.resolution = resolution;
            settings.still.resolution = resolution;
        }
        let extension = settings.extension();
        let path = match &order.path {
            Some(path) => rikka_fs::with_extension(path, extension),
            None => self
                .export_folder()
                .join(format!("{}.{extension}", self.name())),
        };
        let clock = self.clock();
        let span = match &order.range {
            ExportRange::Whole => Span::resolve(project, Range::Whole),
            ExportRange::Marks => Span::resolve(project, Range::Marks),
            ExportRange::Span(span) => {
                let frames = span.frames(&clock)?;
                Span::new(frames.start, frames.end)
            }
        };
        let at = match &order.at {
            Some(at) => at.frame(&clock)?,
            None => self.transport.frame(),
        };
        let job = Order::from_settings(std::sync::Arc::clone(project), &settings, span, at, path)
            .ok_or("that range holds no frames")?;
        Ok(match order.overwrite {
            true => job.overwriting(),
            false => job,
        })
    }
}
