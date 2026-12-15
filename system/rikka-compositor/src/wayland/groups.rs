use std::sync::Arc;

use rikka_compositor_geometry::{Logical, Point, Rect, Size};
use rikka_compositor_protocols::rikka_window_group_manager_v1::{
    self, Error as ManagerError, RikkaWindowGroupManagerV1,
};
use rikka_compositor_protocols::rikka_window_member_v1::{
    self, Error, RikkaWindowMemberV1, TabFlags,
};
use rikka_compositor_server::{DisplayHandle, Module};
use rikka_compositor_shell::ToplevelId;

use crate::context::windows_ctx;
use crate::state::Compositor;
use crate::windows::{ClientTab, Member};

pub(crate) struct WindowGroupProtocol;

impl Module<Compositor> for WindowGroupProtocol {
    fn install(self, display: &DisplayHandle<Compositor>) {
        display.serve::<RikkaWindowGroupManagerV1>(manager);
        display
            .serve::<RikkaWindowMemberV1>(member)
            .destroyed(member_destroyed);
        display.global::<RikkaWindowGroupManagerV1>().publish();
    }
}

fn manager(
    compositor: &mut Compositor,
    manager: RikkaWindowGroupManagerV1,
    request: rikka_window_group_manager_v1::Request,
) {
    let rikka_window_group_manager_v1::Request::GetMember { id, toplevel } = request else {
        return;
    };
    let Some(toplevel) = toplevel
        .key::<ToplevelId>()
        .filter(|toplevel| compositor.shell.toplevel(*toplevel).is_some())
    else {
        return;
    };
    if compositor.windows.members.contains(toplevel) {
        return manager.post_error(ManagerError::AlreadyMember);
    }
    id.set_key(toplevel);
    compositor.windows.members.insert(toplevel, Member::new(id));
    windows_ctx!(compositor).member_joined(toplevel);
}

fn member(
    compositor: &mut Compositor,
    object: RikkaWindowMemberV1,
    request: rikka_window_member_v1::Request,
) {
    let Some(toplevel) = object.key::<ToplevelId>() else {
        return;
    };
    let Some(record) = compositor
        .windows
        .members
        .get_mut(toplevel)
        .filter(|record| record.is(&object))
    else {
        return;
    };
    match request {
        rikka_window_member_v1::Request::Destroy => {}
        rikka_window_member_v1::Request::SetWell {
            x,
            y,
            width,
            height,
        } => {
            if width < 0 || height < 0 {
                return object.post_error(Error::InvalidWell);
            }
            let well = (width > 0 && height > 0)
                .then(|| Rect::<i32, Logical>::new(Point::new(x, y), Size::new(width, height)));
            record.pend_well(well);
        }
        rikka_window_member_v1::Request::AddTab {
            id,
            title,
            icon,
            flags,
        } => {
            let tab = ClientTab {
                id,
                title: Arc::from(title),
                icon: (icon != 0).then_some(icon),
                closable: flags.contains(TabFlags::CLOSABLE),
            };
            if record.pend_tab(tab).is_err() {
                object.post_error(Error::DuplicateTab);
            }
        }
        rikka_window_member_v1::Request::SelectTab { id } => record.pend_selection(id),
        rikka_window_member_v1::Request::Commit => {
            if record.commit().is_err() {
                return object.post_error(Error::UnknownTab);
            }
            windows_ctx!(compositor).member_committed(toplevel);
        }
        rikka_window_member_v1::Request::Claim { token } => {
            record.claim = Some(token.to_owned());
        }
    }
}

fn member_destroyed(compositor: &mut Compositor, object: RikkaWindowMemberV1) {
    let Some(toplevel) = object.key::<ToplevelId>() else {
        return;
    };
    compositor.windows.members.remove(toplevel, &object);
    windows_ctx!(compositor).member_committed(toplevel);
}
