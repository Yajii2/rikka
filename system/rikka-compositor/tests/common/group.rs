use rikka_wayland_client::rikka_window_group_manager_v1::RikkaWindowGroupManagerV1;
use rikka_wayland_client::rikka_window_member_v1::{self, RikkaWindowMemberV1, State};

use super::client::{Client, Recorded};
use super::shell::Toplevel;

#[derive(Debug, Default)]
pub(crate) struct GroupRecord {
    pub(crate) states: Vec<(u32, State)>,
    pub(crate) activated: Vec<(u32, u32)>,
}

impl GroupRecord {
    pub(crate) fn state(&self, tag: u32) -> Option<State> {
        self.states
            .iter()
            .rev()
            .find(|(recorded, _)| *recorded == tag)
            .map(|(_, state)| *state)
    }
}

impl Client {
    pub(crate) fn member(&mut self, window: &Toplevel) -> RikkaWindowMemberV1 {
        let manager: RikkaWindowGroupManagerV1 = self.global(1);
        manager.get_member(&window.toplevel).with_key(window.tag)
    }
}

pub(crate) fn listen(queue: &mut rikka_wayland_client::Queue<Recorded>) {
    queue.on::<RikkaWindowMemberV1>(on_rikka_window_member_v1);
}

fn on_rikka_window_member_v1(
    recorded: &mut Recorded,
    proxy: RikkaWindowMemberV1,
    event: rikka_window_member_v1::Event,
) {
    let Some(tag) = proxy.key::<u32>() else {
        return;
    };
    match event {
        rikka_window_member_v1::Event::State { state } => {
            let state = state.expect("a known group state");
            recorded.group.states.push((tag, state));
        }
        rikka_window_member_v1::Event::Activate { id } => recorded.group.activated.push((tag, id)),
        _ => {}
    }
}
