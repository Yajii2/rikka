use rikka_ui::{Event, GroupEvent, GroupOffer, Grouping, Ui};
use rikka_wayland_client::rikka_window_member_v1::{self, RikkaWindowMemberV1, State, TabFlags};

#[derive(Debug, Default)]
pub(crate) struct GroupLink {
    grouping: Grouping,
    heard: Vec<GroupEvent>,
    sent: Option<GroupOffer>,
}

impl GroupLink {
    pub(crate) fn grouping(&self) -> Grouping {
        self.grouping
    }

    pub(crate) fn hear(&mut self, event: rikka_window_member_v1::Event) {
        let heard = match event {
            rikka_window_member_v1::Event::State { state } => {
                self.grouping = match state {
                    Ok(State::Tab) => Grouping::Tab,
                    Ok(State::Pane) => Grouping::Pane {
                        carries_buttons: false,
                    },
                    Ok(State::PaneWithButtons) => Grouping::Pane {
                        carries_buttons: true,
                    },
                    Ok(State::Standalone) => Grouping::Alone,
                    Err(unknown) => {
                        tracing::warn!("unknown window group state: {unknown:?}");
                        Grouping::Alone
                    }
                };
                self.sent = None;
                return;
            }
            rikka_window_member_v1::Event::Activate { id } => GroupEvent::Activate(id),
            rikka_window_member_v1::Event::Close { id } => GroupEvent::Close(id),
            rikka_window_member_v1::Event::Move { id, index } => GroupEvent::Move {
                id,
                index: usize::try_from(index).unwrap_or(usize::MAX),
            },
            rikka_window_member_v1::Event::Split { id, token } => GroupEvent::Split {
                id,
                token: token.to_string(),
            },
            rikka_window_member_v1::Event::NewTab => GroupEvent::NewTab,
            _ => return,
        };
        self.heard.push(heard);
    }

    pub(crate) fn deliver(&mut self, ui: &mut Ui) {
        for heard in std::mem::take(&mut self.heard) {
            ui.handle_event(Event::Group(heard));
        }
    }

    pub(crate) fn publish(&mut self, member: &RikkaWindowMemberV1, offer: &GroupOffer) {
        if self.sent.as_ref() == Some(offer) {
            return;
        }
        match offer.well {
            Some(well) => member.set_well(
                well.min_x().round() as i32,
                well.min_y().round() as i32,
                well.width().round() as i32,
                well.height().round() as i32,
            ),
            None => member.set_well(0, 0, 0, 0),
        }
        for tab in &offer.tabs {
            let flags = match tab.closable {
                true => TabFlags::CLOSABLE,
                false => TabFlags::empty(),
            };
            let icon = tab.icon.map_or(0, u32::from);
            member.add_tab(tab.id, &tab.title, icon, flags);
        }
        if let Some(selected) = offer.selected {
            member.select_tab(selected);
        }
        member.commit();
        self.sent = Some(offer.clone());
    }
}
