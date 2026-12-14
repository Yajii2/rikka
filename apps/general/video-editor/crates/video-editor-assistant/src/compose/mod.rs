mod animate;
mod edit;
mod effects;
mod items;
mod markers;
mod sound;
mod transitions;

use std::collections::HashMap;
use std::path::PathBuf;

use video_editor_project::{Applied, Clip, ClipId, Edit, Follow, Media, Project};

use crate::order::{Change, ClipRef, EditStep, MediaRef, SoundStep, Step, Targets};
use crate::time::{Clock, Parsed};

#[derive(Clone, Debug, Default)]
pub struct Provided {
    pub media: HashMap<PathBuf, Media>,
    pub loudness: HashMap<ClipRef, Option<f32>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Needs {
    pub paths: Vec<PathBuf>,
    pub loudness: Vec<ClipRef>,
}

#[derive(Clone, Debug)]
pub struct Composed {
    pub project: Project,
    pub notes: Vec<String>,
    pub selected: Vec<ClipId>,
    pub frame: Option<i64>,
}

#[must_use]
pub fn needs(project: &Project, change: &Change) -> Needs {
    let mut needs = Needs::default();
    for step in &change.steps {
        match step {
            Step::Edit(EditStep::Lay { excerpts, .. }) => {
                for excerpt in excerpts {
                    if let MediaRef::Path(path) = &excerpt.media
                        && excerpt.media.find(project).is_none()
                        && !needs.paths.contains(path)
                    {
                        needs.paths.push(path.clone());
                    }
                }
            }
            Step::Sound(SoundStep::Normalize { clips, .. }) => {
                needs.loudness.extend(clips.iter().copied());
            }
            _ => {}
        }
    }
    needs
}

pub fn compose(
    project: &Project,
    playhead: i64,
    change: &Change,
    provided: &Provided,
) -> Parsed<Composed> {
    let mut working = Working {
        project: project.clone(),
        playhead,
        provided,
        notes: Vec::new(),
        selected: Vec::new(),
        frame: None,
    };
    for (index, step) in change.steps.iter().enumerate() {
        let within = |reason: String| format!("step {} ({}): {reason}", index + 1, step.op());
        match step {
            Step::Edit(step) => edit::apply(&mut working, step),
            Step::Item(step) => items::apply(&mut working, step),
            Step::Effect(step) => effects::apply(&mut working, step),
            Step::Animate(step) => animate::apply(&mut working, step),
            Step::Transition(step) => transitions::apply(&mut working, step),
            Step::Sound(step) => sound::apply(&mut working, step),
            Step::Marker(step) => markers::apply(&mut working, step),
        }
        .map_err(within)?;
    }
    Ok(Composed {
        project: working.project,
        notes: working.notes,
        selected: working.selected,
        frame: working.frame,
    })
}

impl Step {
    fn op(&self) -> &'static str {
        match self {
            Step::Edit(step) => match step {
                EditStep::Lay { .. } => "lay",
                EditStep::Move { .. } => "move",
                EditStep::Trim { .. } => "trim",
                EditStep::Roll { .. } => "roll",
                EditStep::Slip { .. } => "slip",
                EditStep::Slide { .. } => "slide",
                EditStep::Split { .. } => "split",
                EditStep::Delete { .. } => "delete",
                EditStep::Extract { .. } => "extract",
                EditStep::Speed { .. } => "speed",
                EditStep::Detach { .. } => "detach",
                EditStep::Link { .. } => "link",
                EditStep::Unlink { .. } => "unlink",
                EditStep::Layer { .. } => "layer",
            },
            Step::Item(_) => "item",
            Step::Effect(_) => "effect",
            Step::Animate(_) => "animate",
            Step::Transition(_) => "transition",
            Step::Sound(_) => "sound",
            Step::Marker(_) => "marker",
        }
    }
}

pub(crate) struct Working<'a> {
    project: Project,
    playhead: i64,
    provided: &'a Provided,
    notes: Vec<String>,
    selected: Vec<ClipId>,
    frame: Option<i64>,
}

impl Working<'_> {
    fn clock(&self) -> Clock {
        Clock::of_project(&self.project, self.playhead)
    }

    fn apply(&mut self, edit: &Edit) -> Parsed<Applied> {
        let (project, applied) = self
            .project
            .apply(edit)
            .map_err(|error| error.to_string())?;
        self.project = project;
        if let Some(selected) = &applied.selected
            && !selected.is_empty()
        {
            self.selected = selected.clone();
        }
        Ok(applied)
    }

    fn note(&mut self, note: String) {
        self.notes.push(note);
    }

    fn show(&mut self, frame: i64) {
        self.frame = Some(frame);
    }

    fn id(&self, clip: ClipRef) -> Parsed<ClipId> {
        let id = ClipId::from_number(clip.0);
        match self.project.locate(id) {
            Some(_) => Ok(id),
            None => Err(format!(
                "there is no clip c{}; read the project again",
                clip.0
            )),
        }
    }

    fn ids(&self, clips: &[ClipRef]) -> Parsed<Vec<ClipId>> {
        let mut ids = Vec::with_capacity(clips.len());
        for clip in clips {
            let id = self.id(*clip)?;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        Ok(ids)
    }

    fn clip(&self, id: ClipId) -> &Clip {
        self.project
            .locate(id)
            .map(|(_, clip)| clip)
            .expect("ids are checked before use")
    }

    fn group(&self, targets: &Targets, follow: Follow) -> Parsed<Vec<ClipId>> {
        let requested = self.ids(&targets.clips)?;
        Ok(match targets.alone {
            true => requested,
            false => self.project.partners(&requested, follow),
        })
    }

    fn media(&self, media: &MediaRef) -> Parsed<Media> {
        if let Some(found) = media.find(&self.project) {
            return Ok(found.clone());
        }
        match media {
            MediaRef::Id(number) => Err(format!("there is no media m{number}")),
            MediaRef::Path(path) => self
                .provided
                .media
                .get(path)
                .cloned()
                .ok_or_else(|| format!("{} could not be read as footage", path.display())),
        }
    }

    fn named(&self, id: ClipId) -> String {
        let clip = self.clip(id);
        let clock = self.clock();
        format!(
            "c{} on layer {} at {}–{}",
            id.number(),
            self.project.locate(id).map_or(0, |(layer, _)| layer),
            clock.timecode(clip.start()),
            clock.timecode(clip.end())
        )
    }
}
