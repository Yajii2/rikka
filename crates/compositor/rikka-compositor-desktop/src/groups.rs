use crate::desktop::Desktop;
use crate::error::{Error, Result};
use crate::ids::WindowId;
use crate::visibility::Visibility;

impl<P> Desktop<P> {
    pub fn embed(&mut self, member: WindowId, group: WindowId) -> Result<()> {
        if !self.known(group)?.is_group() {
            return Err(Error::NotGroup(group));
        }
        let window = self.known(member)?;
        let embeddable = !window.unmanaged
            && !window.is_group()
            && window.host.is_none()
            && !matches!(window.visibility, Visibility::Exiting(_));
        if !embeddable {
            return Err(Error::NotEmbeddable(member));
        }
        self.stack.retain(|stacked| *stacked != member);
        if let Some(members) = self.members.get_mut(group) {
            members.push(member);
        }
        let window = self.known_mut(member)?;
        window.host = Some(group);
        window.tucked = false;
        window.confined = false;
        if window.visibility == Visibility::Minimized {
            window.visibility = Visibility::Shown;
        }
        self.settle(member);
        Ok(())
    }

    pub fn release(&mut self, member: WindowId) -> Result<()> {
        let window = self.known_mut(member)?;
        let Some(group) = window.host.take() else {
            return Ok(());
        };
        window.tucked = false;
        window.well = None;
        if let Some(members) = self.members.get_mut(group) {
            members.retain(|embedded| *embedded != member);
        }
        let at = self
            .stack
            .iter()
            .position(|stacked| *stacked == group)
            .map_or(self.stack.len(), |at| at + 1);
        self.stack.insert(at, member);
        if let Some(window) = self.windows.get_mut(member)
            && window.visibility == Visibility::Tucked
        {
            window.visibility = Visibility::Shown;
        }
        self.settle(member);
        Ok(())
    }

    pub fn set_tucked(&mut self, member: WindowId, tucked: bool) -> Result<bool> {
        let window = self.known_mut(member)?;
        if window.host.is_none() {
            return Err(Error::NotEmbeddable(member));
        }
        if window.tucked == tucked {
            return Ok(false);
        }
        window.tucked = tucked;
        self.settle(member);
        Ok(true)
    }

    pub fn order_members(&mut self, group: WindowId, order: &[WindowId]) -> Result<()> {
        let members = self.members.get_mut(group).ok_or(Error::NotGroup(group))?;
        members.sort_by_key(|member| order.iter().position(|placed| placed == member));
        Ok(())
    }

    pub fn members(&self, group: WindowId) -> &[WindowId] {
        self.members.get(group).map_or(&[], Vec::as_slice)
    }

    pub fn unit_of(&self, id: WindowId) -> WindowId {
        self.windows
            .get(id)
            .and_then(|window| window.host)
            .unwrap_or(id)
    }

    pub fn stacked_windows(&self) -> impl DoubleEndedIterator<Item = WindowId> + '_ {
        self.stacking().flat_map(move |id| {
            let members = self.members.get(id).map(Vec::as_slice);
            let own = members.is_none().then_some(id);
            own.into_iter()
                .chain(members.into_iter().flatten().copied())
        })
    }
}
