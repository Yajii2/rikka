use fanbox_api::Piece;
use rikka_app::prelude::*;
use rikka_widgets::{column, row};

use crate::actions::Saving;
use crate::hub::{Bond, Fanbox, Stage};
use crate::{brand, pages, pictures, rail, signing};

const BODY: &str = "fanbox-desk";
const BACKDROP: Color = Color::rgba(0.0, 0.0, 0.0, 0.92);

pub(crate) fn body() -> (&'static str, social_kit::ViewId) {
    (BODY, Fanbox::here_id())
}

pub(crate) fn framed() -> Element {
    container(component(|fanbox: &Fanbox| fanbox, view))
        .on_chord(Key::Escape, Modifiers::NONE, Fanbox::escape)
        .on_chord(Key::ArrowLeft, Modifiers::ALT, Fanbox::back)
        .on_chord(Key::F(5), Modifiers::NONE, Fanbox::refresh_top)
        .on_chord(Key::Char('r'), Modifiers::CONTROL, Fanbox::refresh_top)
        .fill()
        .any()
}

impl Fanbox {
    fn escape(&mut self) {
        if self.here().viewing.is_some() {
            self.close_viewer();
        } else {
            self.back();
        }
    }
}

fn view(fanbox: &Fanbox) -> Element {
    let (rank, name, page) = match fanbox.stage() {
        Stage::SignIn => (
            0,
            "sign-in",
            component(|fanbox: &Fanbox| fanbox, signing::view).any(),
        ),
        Stage::Connect => (
            1,
            "connect",
            component(|fanbox: &Fanbox| fanbox, signing::connect).any(),
        ),
        Stage::Checking => (
            2,
            "checking",
            component(|fanbox: &Fanbox| fanbox, checking).any(),
        ),
        Stage::Desk => (3, "desk", component(|fanbox: &Fanbox| fanbox, desk).any()),
    };
    page_stack(rank, page.fill())
        .named(name)
        .fill()
        .background(palette().background)
        .any()
}

fn checking(fanbox: &Fanbox) -> Element {
    let name = fanbox
        .current_key()
        .map(|key| fanbox.account_name(key))
        .unwrap_or_default();
    container(
        column! {
            icon(brand::mark()).extent(Length::px(40.0)).color(brand::accent());
            spinner();
            text(tr!("fanbox.connecting", name = name.as_str())).heading().semibold();
        }
        .gap(Space::NORMAL)
        .align_items(Align::Center),
    )
    .center()
    .fill()
    .any()
}

fn desk(_: &Fanbox) -> Element {
    let columns = row! {
        component(|fanbox: &Fanbox| fanbox, rail::view).fill_height();
        rule_upright();
        component(|fanbox: &Fanbox| fanbox, center).grow(1.0).fill_height();
    }
    .fill();
    column_of([
        columns.build().keyed(body()),
        component(|fanbox: &Fanbox| fanbox, overlays).any(),
    ])
    .fill()
    .any()
}

fn center(fanbox: &Fanbox) -> Element {
    let toast = fanbox.here().toast.as_ref().map(|toast| {
        banner(toast.message.clone())
            .symbol(MaterialSymbol::INFO)
            .tint(brand::accent())
            .on_dismiss(tr!("fanbox.dismiss"), Fanbox::dismiss_toast)
            .fill_width()
    });
    column! {
        collapsible(toast).fill_width();
        component(|fanbox: &Fanbox| fanbox, pages::view).grow(1.0).fill_width();
    }
    .fill()
    .any()
}

fn overlays(fanbox: &Fanbox) -> Element {
    let mut layers: Vec<Element> = Vec::new();
    if fanbox.here().viewing.is_some() {
        layers.push(
            component(|fanbox: &Fanbox| fanbox, lightbox)
                .position(0.0, 0.0)
                .fill()
                .transition(fade())
                .anchored(Anchor::covering(body())),
        );
    }
    column_of(layers).any()
}

fn lightbox(fanbox: &Fanbox) -> Element {
    let Some(viewing) = fanbox.here().viewing.as_ref() else {
        return spacer().any();
    };
    let images: Vec<&fanbox_api::Image> = viewing
        .article
        .pieces
        .iter()
        .filter_map(|piece| match piece {
            Piece::Image(image) => Some(image),
            _ => None,
        })
        .collect();
    let index = viewing.index.min(images.len().saturating_sub(1));
    let Some(shown) = images.get(index) else {
        return spacer().any();
    };
    let count = images.len();
    let picture = pictures::fetched(fanbox, &shown.original)
        .or_else(|| pictures::fetched(fanbox, &shown.thumbnail));
    let body = match picture {
        Some(bytes) => image(bytes).fit(ImageFit::Contain).fill().any(),
        None => container(spinner()).center().fill().any(),
    };
    let article = std::sync::Arc::clone(&viewing.article);
    let saving = Saving {
        url: shown.original.clone(),
        name: format!("{:03}.{}", index + 1, shown.extension),
    };
    let arrow = |symbol: MaterialSymbol, by: isize, label: Label| {
        button(icon(symbol).extent(Length::px(28.0)).color(Color::WHITE))
            .icon_only()
            .ghost()
            .large()
            .on_press(move |fanbox: &mut Fanbox| fanbox.step_image(by))
            .tooltip(label)
    };
    container(
        column! {
            row! {
                button(icon(MaterialSymbol::CLOSE).extent(Length::px(22.0)).color(Color::WHITE))
                    .icon_only()
                    .ghost()
                    .on_press(Fanbox::close_viewer)
                    .tooltip(tr!("fanbox.close"));
                spacer().grow(1.0);
                if count > 1 {
                    motion::roll(index, text(format!("{} / {count}", index + 1)).label().color(Color::WHITE).tabular());
                }
                button(icon(MaterialSymbol::DOWNLOAD).extent(Length::px(22.0)).color(Color::WHITE))
                    .icon_only()
                    .ghost()
                    .on_press(move |fanbox: &mut Fanbox| fanbox.save(std::sync::Arc::clone(&article), vec![saving.clone()]))
                    .tooltip(tr!("fanbox.save.image"));
            }
            .gap(Space::SNUG)
            .align_items(Align::Center)
            .padding(Inset::all(Space::NORMAL))
            .fill_width();
            row! {
                if count > 1 {
                    arrow(MaterialSymbol::CHEVRON_LEFT, -1, tr!("fanbox.viewer.previous"));
                }
                motion::through(index, container(body).grow(1.0).fill_height()).grow(1.0);
                if count > 1 {
                    arrow(MaterialSymbol::CHEVRON_RIGHT, 1, tr!("fanbox.viewer.next"));
                }
            }
            .gap(Space::NORMAL)
            .align_items(Align::Center)
            .padding(Inset::xy(Space::NORMAL, Space::NONE))
            .grow(1.0)
            .fill_width();
            spacer().height(Space::NORMAL.px());
        }
        .fill(),
    )
    .background(BACKDROP)
    .on_chord(Key::ArrowLeft, Modifiers::NONE, |fanbox: &mut Fanbox| fanbox.step_image(-1))
    .on_chord(Key::ArrowRight, Modifiers::NONE, |fanbox: &mut Fanbox| fanbox.step_image(1))
    .fill()
    .any()
}

pub(crate) fn bond_failure(bond: &Bond) -> Option<String> {
    match bond {
        Bond::Failed(error) => Some(error.clone()),
        _ => None,
    }
}
