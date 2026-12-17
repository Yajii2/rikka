use rikka_app::prelude::*;
use rikka_widgets::row;
use social_workspace::{PaneId, Shown, Side};

use crate::social::{HEADER, Social};

const GLYPH: f32 = 18.0;

fn tool(symbol: MaterialSymbol) -> Button {
    button(icon(symbol).extent(Length::px(GLYPH)))
        .ghost()
        .icon_only()
        .small()
        .focusless()
}

pub(crate) fn view(social: &Social, pane: PaneId, focused: bool) -> Element {
    let (mark, tint): (IconSource, Color) = match social.shown(pane) {
        Shown::Service { service, .. } => match social.surface(service) {
            Some(surface) => (
                social_surface::mark(surface.service()),
                social_surface::accent(surface.service()),
            ),
            None => (MaterialSymbol::APPS.into(), palette().text_muted),
        },
        Shown::Inbox(_) => (MaterialSymbol::INBOX.into(), palette().accent),
        Shown::Alerts => (MaterialSymbol::NOTIFICATIONS.into(), palette().accent),
        Shown::Saved => (MaterialSymbol::BOOKMARKS.into(), palette().accent),
        Shown::Settings => (MaterialSymbol::SETTINGS.into(), palette().accent),
        Shown::Start => (MaterialSymbol::APPS.into(), palette().text_muted),
    };
    let title = social.pane_title(pane);
    let detached = social.is_detached(pane);
    let several = !detached && social.workspace.panes().len() > 1;
    let full = social.workspace.is_full();
    let keepable = social.keepable(pane);
    let kept = keepable.as_ref().is_some_and(|saved| social.is_kept(saved));
    let keepable = keepable.is_some();
    let shareable = social.shareable(pane).is_some();
    row! {
        tool(MaterialSymbol::ARROW_BACK)
            .enabled(social.can_go_back(pane))
            .on_press(move |social: &mut Social| social.back(pane))
            .tooltip(tr!("social.pane.back"));
        icon(mark).extent(Length::px(GLYPH)).color(tint);
        motion::swap(
            title.clone(),
            text(title)
                .label()
                .weight(if focused { font::BOLD } else { font::MEDIUM })
                .no_wrap(),
        )
        .grow(1.0)
        .min_width(0.0);
        if keepable {
            tool(if kept { MaterialSymbol::BOOKMARK_ADDED } else { MaterialSymbol::BOOKMARK_ADD })
                .on_press(move |social: &mut Social| social.toggle_kept(pane))
                .tooltip(if kept { tr!("social.pane.unsave") } else { tr!("social.pane.save") });
        }
        if shareable {
            tool(MaterialSymbol::SHARE)
                .on_press(move |social: &mut Social| social.open_share(pane))
                .tooltip(tr!("social.pane.share"));
        }
        if detached {
            tool(MaterialSymbol::DOCK_TO_RIGHT)
                .enabled(!full)
                .on_press(move |social: &mut Social| social.dock(pane))
                .tooltip(tr!("social.pane.dock"));
        }
        if several {
            tool(MaterialSymbol::OPEN_IN_NEW)
                .on_press(move |shared: &mut Shared<Social>| crate::satellite::pop_out(shared, pane))
                .tooltip(tr!("social.pane.pop-out"));
        }
        if !full && !detached {
            tool(MaterialSymbol::VERTICAL_SPLIT)
                .on_press(move |social: &mut Social| social.split_from(pane, Side::Right))
                .tooltip(tr!("social.pane.split-right"));
            tool(MaterialSymbol::HORIZONTAL_SPLIT)
                .on_press(move |social: &mut Social| social.split_from(pane, Side::Bottom))
                .tooltip(tr!("social.pane.split-down"));
        }
        if several {
            tool(MaterialSymbol::CLOSE)
                .on_press(move |social: &mut Social| social.close_pane(pane))
                .tooltip(tr!("social.pane.close"));
        }
    }
    .gap(Space::TIGHT)
    .align_items(Align::Center)
    .padding(Inset::xy(Space::SNUG, Space::NONE))
    .height(HEADER)
    .fill_width()
    .any()
}
