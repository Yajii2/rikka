use std::path::PathBuf;

use rikka_app::prelude::*;
use rikka_settings::session::appearance;
use rikka_theme::{Accent, MaterialYou, Role, Theme, ThemeColors, ThemeSpec, UserThemes, Variant};
use rikka_widgets::{Unsaved, column, column_of};
use settings_themes::Draft;

use crate::appearance::accent::accent;
use crate::appearance::editor::{self, Editor, Leaving};
use crate::appearance::glass::{background, glass};
use crate::appearance::material::material;
use crate::appearance::shadows::shadows;
use crate::appearance::themes::{self, Installed};
use crate::appearance::wallpapers::{self, Wallpapers};
use crate::appearance::work::{self, Report};
use crate::controls::{Choices, choice, flag_or};
use crate::domain::{Domain, domain_page};
use crate::notice::domain_notice;
use crate::page::Page;
use crate::pending::Pending;
use crate::session::Session;

const MATERIAL: &str = "settings-appearance-material";
const ACCENT: &str = "settings-appearance-accent";
const STAGE: &str = "settings-appearance-stage";

type Saved = Result<(ThemeSpec, PathBuf), String>;

const POSITIONS: Choices = &[
    (
        appearance::TASKBAR_TOP,
        "settings.appearance.taskbar-positions.top",
    ),
    (
        appearance::TASKBAR_BOTTOM,
        "settings.appearance.taskbar-positions.bottom",
    ),
    (
        appearance::TASKBAR_LEFT,
        "settings.appearance.taskbar-positions.left",
    ),
    (
        appearance::TASKBAR_RIGHT,
        "settings.appearance.taskbar-positions.right",
    ),
];

#[derive(State)]
pub(crate) struct Appearance {
    themes: Vec<Installed>,
    tab: Option<Variant>,
    domain: Domain,
    wallpapers: Wallpapers,
    editor: Option<Editor>,
    report: Option<Report>,
    deleting: Option<PathBuf>,
    busy: bool,
}

impl Page for Appearance {
    fn opened(&mut self, _: &Pending, session: &Session) {
        self.tab = None;
        self.wallpapers.watch();
        self.reload_themes();
        self.forget_stale_preview(session);
    }

    fn closed(&mut self) {
        self.wallpapers.conceal();
        self.stop_trying();
    }
}

domain_page!(Appearance);

impl Appearance {
    pub(crate) fn new() -> Self {
        Self {
            themes: Vec::new(),
            tab: None,
            domain: Domain::new(appearance::DOMAIN),
            wallpapers: Wallpapers::new(),
            editor: None,
            report: None,
            deleting: None,
            busy: false,
        }
    }

    pub(crate) fn forget_stale_preview(&mut self, session: &Session) {
        self.domain.open::<Self>(session);
        let trying = self.editor.as_ref().is_some_and(Editor::is_trying);
        if !trying
            && self
                .domain
                .non_empty_string(appearance::THEME_PREVIEW)
                .is_some()
        {
            self.domain.reset(appearance::THEME_PREVIEW);
        }
    }

    pub(crate) fn reveal_wallpapers(&mut self) {
        self.wallpapers.reveal();
    }

    pub(crate) fn holds_unsaved(&self) -> bool {
        self.editor
            .as_ref()
            .is_some_and(|editor| editor.draft().is_modified())
    }

    pub(crate) fn close_requested(&mut self) {
        match &mut self.editor {
            Some(editor) if editor.draft().is_modified() => editor.ask_leaving(Leaving::Window),
            _ => {
                self.stop_trying();
                request_window(WindowRequest::Close);
            }
        }
    }

    pub(super) fn show(&mut self, variant: Variant) {
        self.tab = Some(variant);
    }

    pub(super) fn wear(&mut self, index: usize) {
        match self.themes.get(index).map(Installed::slug) {
            Some(Theme::LIGHT_SLUG) => self.domain.reset(appearance::THEME),
            Some(slug) => self.domain.set(appearance::THEME, slug),
            None => {}
        }
    }

    pub(super) fn wear_accent(&mut self, accent: Accent) {
        match accent {
            Accent::Theme => self.domain.reset(appearance::ACCENT),
            chosen => self.domain.set(appearance::ACCENT, chosen.to_setting()),
        }
    }

    pub(super) fn number(&self, key: &str, absent: f64) -> f32 {
        self.domain.get(key).unwrap_or(absent) as f32
    }

    pub(super) fn themes(&self) -> &[Installed] {
        &self.themes
    }

    pub(super) fn editor_mut(&mut self) -> Option<&mut Editor> {
        self.editor.as_mut()
    }

    pub(super) fn is_busy(&self) -> bool {
        self.busy
    }

    pub(super) fn accent(&self) -> Accent {
        let setting = self
            .domain
            .get::<String>(appearance::ACCENT)
            .unwrap_or_default();
        Accent::parse(&setting).unwrap_or_default()
    }

    pub(super) fn worn(&self) -> Option<usize> {
        let slug = self.domain.non_empty_string(appearance::THEME);
        let slug = slug.as_deref().unwrap_or(Theme::LIGHT_SLUG);
        self.themes.iter().position(|theme| theme.slug() == slug)
    }

    pub(super) fn material(&self) -> MaterialYou {
        self.domain
            .store()
            .map_or_else(MaterialYou::default, |store| {
                rikka_appearance::Appearance::read(store).material()
            })
    }

    pub(super) fn reload_themes(&mut self) {
        spawn_blocking(themes::discover, |appearance: &mut Appearance, themes| {
            motion::reshape();
            appearance.themes = themes;
        });
    }

    pub(super) fn report(&mut self, report: Report) {
        motion::reshape();
        self.report = Some(report);
    }

    pub(super) fn dismiss_report(&mut self) {
        motion::reshape();
        self.report = None;
    }

    pub(super) fn create(&mut self) {
        let worn = self.worn().and_then(|index| self.themes.get(index));
        let (variant, colors) = match worn {
            Some(theme) => {
                let spec = theme.spec(self.material());
                let resolved = spec.colors.resolve(spec.variant);
                (
                    spec.variant,
                    ThemeColors::new(resolved.get(Role::Base), resolved.get(Role::Accent)),
                )
            }
            None => {
                let light = Theme::light().opaque_palette();
                (
                    Variant::Light,
                    ThemeColors::new(light.background, light.accent),
                )
            }
        };
        let name = tr!("settings.appearance.editor.untitled").to_string();
        match ThemeSpec::new(name, UserThemes::PLACEHOLDER_SLUG, variant, colors) {
            Ok(spec) => self.open_editor(Draft::new(spec)),
            Err(error) => self.report(Report::Unsaved(error.to_string())),
        }
    }

    pub(super) fn edit(&mut self, index: usize) {
        let Some(theme) = self.themes.get(index) else {
            return;
        };
        match theme.file() {
            Some(file) => {
                let draft = Draft::open(theme.spec(self.material()), file.to_path_buf());
                self.open_editor(draft);
            }
            None => self.duplicate(index),
        }
    }

    pub(super) fn duplicate(&mut self, index: usize) {
        let Some(theme) = self.themes.get(index) else {
            return;
        };
        let mut copy = theme.spec(self.material());
        copy.name = tr!(
            "settings.appearance.editor.copy-of",
            name = copy.name.as_str()
        )
        .to_string();
        UserThemes::PLACEHOLDER_SLUG.clone_into(&mut copy.slug);
        copy.author = None;
        self.open_editor(Draft::new(copy));
    }

    pub(super) fn import(&mut self) {
        self.busy = true;
        work::import(
            |appearance: &mut Appearance, imported: Result<Option<ThemeSpec>, String>| {
                appearance.busy = false;
                match imported {
                    Ok(Some(spec)) => appearance.open_editor(Draft::new(spec)),
                    Ok(None) => {}
                    Err(reason) => appearance.report(Report::Unreadable(reason)),
                }
            },
        );
    }

    pub(super) fn export(&mut self, index: usize) {
        if let Some(theme) = self.themes.get(index) {
            work::export(theme.spec(self.material()));
        }
    }

    pub(super) fn export_draft(&mut self) {
        if let Some(editor) = &self.editor {
            work::export(editor.draft().spec().clone());
        }
    }

    pub(super) fn ask_deleting(&mut self, index: usize) {
        if let Some(file) = self.themes.get(index).and_then(Installed::file) {
            self.ask_deleting_file(file.to_path_buf());
        }
    }

    fn ask_deleting_file(&mut self, file: PathBuf) {
        motion::reshape();
        self.deleting = Some(file);
    }

    pub(super) fn answer_deleting(&mut self, accepted: bool) {
        motion::reshape();
        let Some(file) = self.deleting.take() else {
            return;
        };
        if !accepted {
            return;
        }
        let worn = self
            .worn()
            .and_then(|index| self.themes.get(index))
            .and_then(Installed::file);
        if worn == Some(file.as_path()) {
            self.domain.reset(appearance::THEME);
        }
        if self
            .editor
            .as_ref()
            .is_some_and(|editor| editor.draft().file() == Some(file.as_path()))
        {
            self.close_editor();
        }
        work::remove(
            file,
            |appearance: &mut Appearance, removed: Result<(), String>| {
                if let Err(reason) = removed {
                    appearance.report(Report::Undeletable(reason));
                }
                appearance.reload_themes();
            },
        );
    }

    pub(super) fn delete_draft(&mut self) {
        let file = self
            .editor
            .as_ref()
            .and_then(|editor| editor.draft().file())
            .map(PathBuf::from);
        if let Some(file) = file {
            self.ask_deleting_file(file);
        }
    }

    pub(super) fn deleting(&self) -> Option<&Installed> {
        let file = self.deleting.as_deref()?;
        self.themes.iter().find(|theme| theme.file() == Some(file))
    }

    fn open_editor(&mut self, draft: Draft) {
        motion::reshape();
        self.report = None;
        self.editor = Some(Editor::new(draft));
    }

    pub(super) fn close_editor(&mut self) {
        self.stop_trying();
        motion::reshape();
        self.editor = None;
    }

    pub(super) fn leave_editor(&mut self) {
        match &mut self.editor {
            Some(editor) if editor.draft().is_modified() => editor.ask_leaving(Leaving::Gallery),
            _ => self.close_editor(),
        }
    }

    pub(super) fn answer_leaving(&mut self, answer: Unsaved) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        let Some(leaving) = editor.take_leaving() else {
            return;
        };
        match answer {
            Unsaved::Cancel => {}
            Unsaved::Discard => self.finish_leaving(leaving),
            Unsaved::Save => self.save(Some(leaving)),
        }
    }

    fn finish_leaving(&mut self, leaving: Leaving) {
        self.close_editor();
        if leaving == Leaving::Window {
            request_window(WindowRequest::Close);
        }
    }

    pub(super) fn save(&mut self, then: Option<Leaving>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        let Some(spec) = editor.ready_to_save() else {
            return;
        };
        let file = editor.draft().file().map(PathBuf::from);
        editor.saving(true);
        work::save(
            spec,
            file,
            move |appearance: &mut Appearance, saved: Saved| {
                let Some(editor) = &mut appearance.editor else {
                    return;
                };
                editor.saving(false);
                match saved {
                    Ok((spec, path)) => {
                        let first = editor.draft().is_new();
                        editor.saved(spec.clone(), path);
                        appearance.reread_themes();
                        if first {
                            appearance.domain.set(appearance::THEME, spec.slug.as_str());
                        }
                        if let Some(leaving) = then {
                            appearance.finish_leaving(leaving);
                        }
                    }
                    Err(reason) => appearance.report(Report::Unsaved(reason)),
                }
            },
        );
    }

    fn reread_themes(&mut self) {
        let revision = self
            .domain
            .get::<i64>(appearance::THEME_REVISION)
            .unwrap_or(0);
        self.domain
            .set(appearance::THEME_REVISION, revision.wrapping_add(1));
        self.reload_themes();
    }

    pub(super) fn edited(&mut self, commit: bool) {
        let Some(editor) = &self.editor else {
            return;
        };
        if commit && editor.is_trying() {
            let preview = editor.draft().spec().to_toml();
            self.domain.set(appearance::THEME_PREVIEW, preview);
        }
    }

    pub(super) fn try_on(&mut self, on: bool) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        editor.trying(on);
        match on {
            true => {
                let preview = editor.draft().spec().to_toml();
                self.domain.set(appearance::THEME_PREVIEW, preview);
            }
            false => self.domain.reset(appearance::THEME_PREVIEW),
        }
    }

    fn stop_trying(&mut self) {
        if let Some(editor) = &mut self.editor
            && editor.is_trying()
        {
            editor.trying(false);
            self.domain.reset(appearance::THEME_PREVIEW);
        }
    }

    fn showing(&self) -> Option<String> {
        self.domain.non_empty_string(appearance::WALLPAPER)
    }

    fn taskbar(&self) -> bool {
        self.domain
            .get(appearance::TASKBAR)
            .unwrap_or(appearance::TASKBAR_DEFAULT)
    }

    fn indicators(&self) -> Vec<appearance::Indicator> {
        self.domain
            .get::<Vec<String>>(appearance::TASKBAR_INDICATORS)
            .map_or_else(
                || appearance::Indicator::DEFAULT.to_vec(),
                |value| appearance::Indicator::parse_list(&value),
            )
    }

    fn show_indicator(&mut self, indicator: appearance::Indicator, shown: bool) {
        let remaining = self
            .indicators()
            .into_iter()
            .filter(|shown| *shown != indicator)
            .chain(shown.then_some(indicator));
        self.domain.set_value(
            appearance::TASKBAR_INDICATORS,
            appearance::Indicator::to_value(remaining),
        );
    }

    fn shown(&self, worn: Option<&Installed>) -> Variant {
        self.tab
            .or_else(|| worn.map(Installed::variant))
            .unwrap_or(Variant::Light)
    }
}

pub(crate) fn view(appearance: &Appearance) -> impl View {
    let stage = page_stack(
        usize::from(appearance.editor.is_some()),
        match &appearance.editor {
            Some(editor) => editor::view(editor).build(),
            None => settings(appearance).build(),
        },
    )
    .fill_width()
    .build()
    .keyed(STAGE);
    let mut layers = vec![stage];
    layers.extend(prompts(appearance));
    column_of(layers).fill_width()
}

fn prompts(appearance: &Appearance) -> Vec<Element> {
    if let Some(editor) = &appearance.editor
        && editor.leaving().is_some()
    {
        return unsaved_prompt(
            &editor.draft().spec().name,
            editor.is_saving(),
            Appearance::answer_leaving,
        )
        .keyed("settings-appearance-unsaved")
        .centered_on(STAGE)
        .with_scrim();
    }
    if let Some(theme) = appearance.deleting() {
        return confirm_prompt(
            tr!("settings.appearance.delete.title", name = theme.name()),
            tr!("settings.appearance.delete.body"),
            tr!("settings.appearance.delete.accept"),
            Appearance::answer_deleting,
        )
        .keyed("settings-appearance-delete")
        .centered_on(STAGE)
        .with_scrim();
    }
    Vec::new()
}

fn settings(appearance: &Appearance) -> impl View {
    column! {
        domain_notice(
            &appearance.domain,
            "settings.appearance.unavailable",
            "settings.appearance.refused",
        );
        work::notice(appearance.report.as_ref());
        section(tr!("settings.appearance.theme"), theme(appearance));
        glass(appearance);
        shadows(appearance);
        section(tr!("settings.appearance.desktop"), desktop(appearance));
        section(
            tr!("settings.appearance.indicators.title"),
            indicators(appearance),
        );
        wallpaper_section(appearance);
    }
    .gap(Space::ROOMY)
    .fill_width()
}

fn theme(appearance: &Appearance) -> impl View {
    let worn = appearance.worn();
    let worn_theme = worn.and_then(|index| appearance.themes.get(index));
    let shown = appearance.shown(worn_theme);
    let wears_material = worn_theme.is_some_and(Installed::is_material);
    let shows_material = wears_material && worn_theme.is_some_and(|theme| theme.variant() == shown);
    let generated = appearance.material();
    column! {
        background(appearance);
        themes::gallery(appearance, worn, shown, generated);
        if shows_material {
            motion::unfold(MATERIAL, material(appearance, generated, shown));
        }
        if !wears_material {
            motion::unfold(ACCENT, accent(appearance, worn_theme, generated));
        }
    }
    .gap(Space::NORMAL)
    .fill_width()
}

fn wallpaper_section(appearance: &Appearance) -> Element {
    appearance.wallpapers.section(section(
        tr!("settings.appearance.wallpaper"),
        wallpapers::view(&appearance.wallpapers, appearance.showing().as_deref()),
    ))
}

fn desktop(appearance: &Appearance) -> impl View {
    column! {
        flag_or(
            appearance,
            tr!("settings.appearance.taskbar"),
            appearance::TASKBAR,
            appearance::TASKBAR_DEFAULT,
        );
        choice(
            appearance,
            tr!("settings.appearance.taskbar-position"),
            appearance::TASKBAR_POSITION,
            POSITIONS,
        )
        .dimmed(!appearance.taskbar());
    }
    .gap(Space::SNUG)
}

fn indicator_label(indicator: appearance::Indicator) -> &'static str {
    match indicator {
        appearance::Indicator::Weather => "settings.appearance.indicators.weather",
        appearance::Indicator::Cpu => "settings.appearance.indicators.cpu",
        appearance::Indicator::Memory => "settings.appearance.indicators.memory",
        appearance::Indicator::Gpu => "settings.appearance.indicators.gpu",
        appearance::Indicator::Temperature => "settings.appearance.indicators.temperature",
        appearance::Indicator::Disk => "settings.appearance.indicators.disk",
        appearance::Indicator::Network => "settings.appearance.indicators.network",
        appearance::Indicator::InputMethod => "settings.appearance.indicators.input-method",
        appearance::Indicator::AiUsage => "settings.appearance.indicators.ai-usage",
        appearance::Indicator::Volume => "settings.appearance.indicators.volume",
    }
}

fn indicators(appearance: &Appearance) -> impl View {
    let dimmed = !appearance.taskbar();
    let shown = appearance.indicators();
    column! {
        for indicator in appearance::Indicator::ALL {
            field(
                Label::translated(indicator_label(indicator)),
                switch(shown.contains(&indicator)).on_toggle(
                    move |appearance: &mut Appearance, on: bool| {
                        appearance.show_indicator(indicator, on);
                    },
                ),
            )
            .dimmed(dimmed);
        }
    }
    .gap(Space::SNUG)
}

impl std::fmt::Debug for Appearance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Appearance")
            .field("themes", &self.themes.len())
            .field("wallpapers", &self.wallpapers.count())
            .field("editing", &self.editor.is_some())
            .finish_non_exhaustive()
    }
}
