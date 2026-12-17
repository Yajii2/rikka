use rikka_app::prelude::*;
use rikka_translators::Engine;
use rikka_widgets::column;

use crate::social::Social;

const CHOICE: f32 = 220.0;

pub(crate) fn view(social: &Social) -> Element {
    page([translation(social), automatic(social)]).any()
}

fn translation(social: &Social) -> Element {
    let translations = &social.translations;
    let engine = translations.engine();
    let targets = engine.targets();
    let target_at = translations
        .target()
        .and_then(|target| targets.position(&target))
        .map_or(0, |at| at + 1);
    let endonyms: Vec<&'static str> = targets.endonyms().collect();
    let major = targets.major;
    let languages = targets.languages;
    section(
        tr!("social.settings.translation"),
        column! {
            field(
                tr!("social.settings.target"),
                combo(target_at)
                    .option(tr!("social.settings.target-system"))
                    .options(endonyms)
                    .more(1 + major, tr!("social.settings.more-languages"))
                    .on_select(move |social: &mut Social, at: usize| {
                        let target = at.checked_sub(1).and_then(|at| languages.get(at)).copied();
                        social.translations.set_target(target);
                    })
                    .width(CHOICE),
            );
            field(
                tr!("social.settings.service"),
                combo(Engine::all().position(|candidate| candidate == engine))
                    .options(Engine::all().map(Engine::label))
                    .on_select(|social: &mut Social, at: usize| {
                        if let Some(engine) = Engine::all().nth(at) {
                            social.translations.set_engine(engine);
                        }
                    })
                    .width(CHOICE),
            );
        }
        .gap(Space::NORMAL)
        .fill_width(),
    )
    .any()
}

fn automatic(social: &Social) -> Element {
    let rows: Vec<Element> = social
        .services
        .iter()
        .filter(|surface| surface.translates())
        .map(|surface| {
            let service = surface.service();
            let slug = service.slug;
            field(
                service.name,
                switch(social.translations.automatic(slug)).on_toggle(
                    move |social: &mut Social, on: bool| {
                        social.translations.set_automatic(slug, on);
                    },
                ),
            )
            .any()
        })
        .collect();
    section(
        tr!("social.settings.automatic"),
        column_of(rows).gap(Space::NORMAL).fill_width(),
    )
    .any()
}
