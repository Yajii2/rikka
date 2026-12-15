use rikka_text::IconFont;
use rikka_ui::{EventCtx, GroupEvent, GroupTab, Grouping, PaintCtx, WindowRequest};

use super::Tabs;
use crate::rows;

impl Tabs {
    pub(super) fn joins_group(&self, ctx: &PaintCtx<'_>) -> bool {
        self.in_caption && ctx.grouping() == Grouping::Tab
    }

    pub(super) fn offer_group(&self, ctx: &mut PaintCtx<'_>) {
        ctx.offer_well(ctx.bounds());
        let closes = self.on_close.is_set();
        let tabs = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| GroupTab {
                id: index_id(index),
                title: tab.label.as_str().to_owned(),
                icon: tab
                    .icon
                    .filter(|glyph| glyph.font() == IconFont::MaterialSymbols)
                    .map(|glyph| glyph.codepoint()),
                closable: closes && tab.closable,
            })
            .collect();
        ctx.offer_tabs(tabs, self.selection().map(index_id));
    }

    pub(super) fn group_event(&self, event: &GroupEvent, ctx: &mut EventCtx<'_>) {
        ctx.set_handled();
        match event {
            GroupEvent::Activate(id) => {
                let chosen = Some(*id as usize).filter(|index| self.selectable(*index));
                rows::select(ctx, &self.on_select, self.selection(), chosen);
            }
            GroupEvent::Close(id) => self.close(*id as usize, ctx),
            GroupEvent::NewTab => ctx.act(&self.on_new, ()),
            GroupEvent::Move { id, index } => {
                let Some(transfer) = self.moving.transfer() else {
                    return;
                };
                ctx.call(&transfer.lift, (*id as usize,));
                ctx.call(&transfer.land, (*index,));
                self.settled(ctx);
            }
            GroupEvent::Split { id, token } => {
                let Some((lift, tear_off)) = self.tearing_off() else {
                    return;
                };
                ctx.request_window(WindowRequest::Claim(token.clone()));
                ctx.call(lift, (*id as usize,));
                ctx.call(tear_off, ());
                self.settled(ctx);
            }
        }
    }
}

fn index_id(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}
