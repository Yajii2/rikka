use std::collections::BTreeSet;

use rikka_app::prelude::*;
use video_editor_project::{ClipId, Edit, LinkId};

use super::VideoEditor;

impl VideoEditor {
    pub(crate) fn linking(&self) -> bool {
        self.linking
    }

    pub(crate) fn toggle_linking(&mut self) {
        self.linking = !self.linking;
        if self.linking {
            let selected = self.selected_list();
            self.select(selected);
        }
    }

    pub(crate) fn grouped(&self, clips: Vec<ClipId>) -> Vec<ClipId> {
        match self.linking {
            true => self.project().linked(&clips),
            false => clips,
        }
    }

    pub(crate) fn can_detach(&self) -> bool {
        !self.detachable().is_empty()
    }

    pub(crate) fn can_link(&self) -> bool {
        let project = self.project();
        let links: BTreeSet<Option<LinkId>> = self
            .session
            .selected
            .iter()
            .filter_map(|id| project.locate(*id))
            .map(|(_, clip)| clip.link())
            .collect();
        self.session.selected.len() >= 2 && (links.len() > 1 || links.contains(&None))
    }

    pub(crate) fn can_unlink(&self) -> bool {
        let project = self.project();
        self.session
            .selected
            .iter()
            .filter_map(|id| project.locate(*id))
            .any(|(_, clip)| clip.link().is_some())
    }

    pub(crate) fn detach_selected(&mut self) {
        let clips = self.detachable();
        if clips.is_empty() {
            skip_view();
            return;
        }
        self.edit(Edit::Detach(clips));
    }

    pub(crate) fn link_selected(&mut self) {
        let clips = self.selected_list();
        self.edit(Edit::Link(clips));
    }

    pub(crate) fn unlink_selected(&mut self) {
        let clips = self.selected_list();
        self.edit(Edit::Unlink(clips));
    }

    fn detachable(&self) -> Vec<ClipId> {
        let project = self.project();
        self.session
            .selected
            .iter()
            .copied()
            .filter(|id| {
                project
                    .locate(*id)
                    .is_some_and(|(_, clip)| project.is_detachable(clip))
            })
            .collect()
    }
}
