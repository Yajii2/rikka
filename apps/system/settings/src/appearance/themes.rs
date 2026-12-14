use std::path::{Path, PathBuf};
use std::rc::Rc;

use rikka_app::prelude::*;
use rikka_theme::{MaterialYou, Origin, Palette, Theme, ThemeRegistry, ThemeSpec, Variant};
use rikka_widgets::{column, row};

use crate::appearance::component::Appearance;

const TILE_WIDTH: f32 = 176.0;
const PREVIEW_HEIGHT: f32 = 92.0;
pub(super) const PREVIEW_BORDER: f32 = 1.0;
pub(super) const PREVIEW_BORDER_ALPHA: f32 = 0.35;
const WINDOW_WIDTH: f32 = 112.0;
const LINE_HEIGHT: f32 = 6.0;
const TITLE_LINE_WIDTH: f32 = 64.0;
const BODY_LINE_WIDTH: f32 = 44.0;
const PILL_WIDTH: f32 = 34.0;
const PILL_HEIGHT: f32 = 12.0;
const ACTIONS: &str = "settings-appearance-theme-actions";

const VARIANTS: [Variant; 2] = [Variant::Light, Variant::Dark];

#[derive(Clone, Debug)]
pub(super) struct Installed {
    spec: ThemeSpec,
    family: Family,
    palette: Palette,
    file: Option<PathBuf>,
}

impl Installed {
    pub(super) fn slug(&self) -> &str {
        &self.spec.slug
    }

    pub(super) fn name(&self) -> &str {
        &self.spec.name
    }

    pub(super) fn variant(&self) -> Variant {
        self.spec.variant
    }

    pub(super) fn is_material(&self) -> bool {
        self.family == Family::Material
    }

    pub(super) fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    pub(super) fn spec(&self, material: MaterialYou) -> ThemeSpec {
        match self.family {
            Family::Material => material.spec(self.spec.variant),
            Family::Rikka | Family::Installed => self.spec.clone(),
        }
    }

    fn preview(&self, material: MaterialYou) -> Palette {
        match self.family {
            Family::Material => Theme::from_spec(&self.spec(material)).opaque_palette(),
            Family::Rikka | Family::Installed => self.palette,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Family {
    Rikka,
    Installed,
    Material,
}

impl Family {
    fn of(spec: &ThemeSpec, origin: &Origin) -> Self {
        match (spec.slug.as_str(), origin) {
            (Theme::LIGHT_SLUG | Theme::DARK_SLUG, Origin::BuiltIn) => Self::Rikka,
            (_, Origin::Generated) => Self::Material,
            _ => Self::Installed,
        }
    }
}

pub(super) fn discover() -> Vec<Installed> {
    let registry = rikka_appearance::Appearance::current()
        .registry()
        .inspect_err(|error| tracing::warn!("failed to read themes: {error}"));
    let mut themes: Vec<Installed> = registry
        .iter()
        .flat_map(ThemeRegistry::entries)
        .map(|(spec, origin)| Installed {
            spec: spec.clone(),
            family: Family::of(spec, origin),
            palette: Theme::from_spec(spec).opaque_palette(),
            file: origin.user_file().map(Path::to_path_buf),
        })
        .collect();
    themes.sort_by_cached_key(|theme| (theme.family, theme.spec.name.to_lowercase()));
    themes
}

struct Tile {
    index: usize,
    name: String,
    palette: Palette,
    editable: bool,
}

pub(super) fn gallery(
    appearance: &Appearance,
    worn: Option<usize>,
    shown: Variant,
    material: MaterialYou,
) -> impl View {
    let at = VARIANTS
        .iter()
        .position(|variant| *variant == shown)
        .unwrap_or_default();
    let themes = appearance.themes();
    column! {
        row! {
            segmented(at)
                .segments(VARIANTS.map(label))
                .on_select(|appearance: &mut Appearance, at: usize| {
                    if let Some(variant) = VARIANTS.get(at) {
                        appearance.show(*variant);
                    }
                })
                .grow(1.0);
            button(row! {
                icon(MaterialSymbol::FILE_OPEN);
                text(tr!("settings.appearance.import.button"));
            }.gap(Space::TIGHT).align_items(Align::Center))
            .secondary()
            .loading(appearance.is_busy())
            .on_press(Appearance::import);
            button(row! {
                icon(MaterialSymbol::ADD);
                text(tr!("settings.appearance.new"));
            }.gap(Space::TIGHT).align_items(Align::Center))
            .secondary()
            .on_press(Appearance::create);
        }
        .gap(Space::SNUG)
        .align_items(Align::Center)
        .fill_width();
        page_stack(at, column! { grid(themes, worn, shown, material); }.fill_width())
            .fill_width();
        worn.and_then(|index| themes.get(index).map(|theme| (index, theme)))
            .map(|(index, theme)| motion::swap((ACTIONS, theme.slug()), actions(index, theme)));
    }
    .gap(Space::NORMAL)
    .fill_width()
}

fn label(variant: Variant) -> Label {
    match variant {
        Variant::Light => tr!("settings.appearance.variants.light"),
        Variant::Dark => tr!("settings.appearance.variants.dark"),
    }
}

fn actions(index: usize, theme: &Installed) -> impl View {
    let editable = theme.file().is_some();
    row! {
        button(row! {
            icon(MaterialSymbol::EDIT);
            text(match editable {
                true => tr!("settings.appearance.actions.edit"),
                false => tr!("settings.appearance.actions.customize"),
            });
        }.gap(Space::TIGHT).align_items(Align::Center))
        .ghost()
        .small()
        .on_press(move |appearance: &mut Appearance| appearance.edit(index));
        button(row! {
            icon(MaterialSymbol::DOWNLOAD);
            text(tr!("settings.appearance.actions.export"));
        }.gap(Space::TIGHT).align_items(Align::Center))
        .ghost()
        .small()
        .on_press(move |appearance: &mut Appearance| appearance.export(index));
        if editable {
            button(row! {
                icon(MaterialSymbol::DELETE);
                text(tr!("settings.appearance.actions.delete"));
            }.gap(Space::TIGHT).align_items(Align::Center))
            .ghost()
            .small()
            .on_press(move |appearance: &mut Appearance| appearance.ask_deleting(index));
        }
        spacer();
    }
    .gap(Space::TIGHT)
    .align_items(Align::Center)
    .fill_width()
}

fn grid(
    themes: &[Installed],
    worn: Option<usize>,
    shown: Variant,
    material: MaterialYou,
) -> impl View {
    let tiles: Rc<[Tile]> = themes
        .iter()
        .enumerate()
        .filter(|(_, theme)| theme.variant() == shown)
        .map(|(index, theme)| Tile {
            index,
            name: theme.name().to_owned(),
            palette: theme.preview(material),
            editable: theme.file().is_some(),
        })
        .collect();
    let selected = tiles.iter().position(|tile| Some(tile.index) == worn);
    let drawn = Rc::clone(&tiles);
    lazy_tiles(Length::px(TILE_WIDTH), tiles.len(), move |slot| {
        let tile = &drawn[slot.index];
        let (index, editable) = (tile.index, tile.editable);
        context_area(tile_view(tile, slot.selected), move || {
            menu(index, editable)
        })
    })
    .selected(selected)
    .lit(true)
    .gap(Space::SNUG)
    .on_select(move |appearance: &mut Appearance, at: usize| {
        if let Some(tile) = tiles.get(at) {
            appearance.wear(tile.index);
        }
    })
    .fill_width()
}

fn menu(index: usize, editable: bool) -> Vec<MenuItem> {
    let mut items = Vec::new();
    if editable {
        items.push(
            menu_item(tr!("settings.appearance.actions.edit"))
                .icon(MaterialSymbol::EDIT)
                .on_press(move |appearance: &mut Appearance| appearance.edit(index)),
        );
    }
    items.push(
        menu_item(match editable {
            true => tr!("settings.appearance.actions.duplicate"),
            false => tr!("settings.appearance.actions.customize"),
        })
        .icon(MaterialSymbol::CONTENT_COPY)
        .on_press(move |appearance: &mut Appearance| appearance.duplicate(index)),
    );
    items.push(
        menu_item(tr!("settings.appearance.actions.export"))
            .icon(MaterialSymbol::DOWNLOAD)
            .on_press(move |appearance: &mut Appearance| appearance.export(index)),
    );
    if editable {
        items.push(menu_separator());
        items.push(
            menu_item(tr!("settings.appearance.actions.delete"))
                .icon(MaterialSymbol::DELETE)
                .on_press(move |appearance: &mut Appearance| appearance.ask_deleting(index)),
        );
    }
    items
}

fn tile_view(tile: &Tile, selected: bool) -> impl View + use<> {
    column! {
        preview(tile.palette);
        text(tile.name.as_str())
            .label()
            .no_wrap()
            .color(palette().ink(selected));
    }
    .gap(Space::SNUG)
    .padding(Space::SNUG)
    .fill_width()
}

fn preview(colors: Palette) -> impl View {
    container(window(colors))
        .background(colors.background)
        .border(
            PREVIEW_BORDER,
            colors.outline.with_alpha(PREVIEW_BORDER_ALPHA),
        )
        .radius(Corner::Item.nested(Space::SNUG.px()))
        .center()
        .fill_width()
        .height(PREVIEW_HEIGHT)
}

fn window(colors: Palette) -> impl View {
    container(
        column! {
            line(colors.text, TITLE_LINE_WIDTH);
            line(colors.text_muted, BODY_LINE_WIDTH);
            row! {
                pill(colors.accent);
                pill(colors.surface_variant);
            }
            .gap(Space::TIGHT);
        }
        .gap(Space::TIGHT),
    )
    .background(colors.surface)
    .radius(Corner::Item)
    .padding(Space::SNUG)
    .width(WINDOW_WIDTH)
}

fn line(color: Color, width: f32) -> impl View {
    container(spacer())
        .background(color)
        .radius(LINE_HEIGHT / 2.0)
        .width(width)
        .height(LINE_HEIGHT)
}

fn pill(color: Color) -> impl View {
    container(spacer())
        .background(color)
        .radius(PILL_HEIGHT / 2.0)
        .width(PILL_WIDTH)
        .height(PILL_HEIGHT)
}
