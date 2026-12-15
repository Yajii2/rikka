use rikka_app::prelude::*;
use rikka_ui::Element;
use rikka_widgets::row;
use wine_launch::Tool;

use crate::run::Invocation;
use crate::wine::Wine;

const TILE: f32 = 220.0;

fn describe(tool: Tool) -> (MaterialSymbol, Label) {
    match tool {
        Tool::Configuration => (MaterialSymbol::SETTINGS, tr!("wine.tools.configuration")),
        Tool::RegistryEditor => (MaterialSymbol::ACCOUNT_TREE, tr!("wine.tools.registry")),
        Tool::TaskManager => (MaterialSymbol::MONITORING, tr!("wine.tools.task-manager")),
        Tool::CommandPrompt => (MaterialSymbol::TERMINAL, tr!("wine.tools.command-prompt")),
        Tool::Explorer => (MaterialSymbol::FOLDER, tr!("wine.tools.explorer")),
        Tool::ControlPanel => (MaterialSymbol::TUNE, tr!("wine.tools.control-panel")),
        Tool::Uninstaller => (MaterialSymbol::DELETE_SWEEP, tr!("wine.tools.uninstaller")),
    }
}

pub(super) fn view() -> Element {
    let tiles = Tool::ALL.map(|tool| {
        let (symbol, title) = describe(tool);
        hover_lift(
            container(
                row! {
                    icon(symbol).extent(Length::px(22.0)).color(palette().accent);
                    text(title).label().semibold().no_wrap();
                }
                .gap(Space::SNUG)
                .align_items(Align::Center),
            )
            .padding(Inset::all(Space::ROOMY))
            .surface()
            .radius(Corner::Panel)
            .border(1.0, palette().outline)
            .on_press(move |wine: &mut Wine| {
                if let Some(id) = wine.selected.clone() {
                    wine.launch(&id, Invocation::Tool(tool));
                }
            })
            .fill_width(),
        )
        .width(Length::px(TILE))
        .any()
    });
    let body = row_of(tiles)
        .wrap_items()
        .gap(Space::ROOMY)
        .padding(Inset::edges(
            Space::NONE,
            Space::WIDE,
            Space::WIDE,
            Space::WIDE,
        ))
        .fill_width();
    scrollable(body).fill().any()
}
