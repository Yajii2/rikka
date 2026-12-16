use rikka_dirs::Paths;
use rikka_i18n::I18nBuilder;
use social_surface::{Opener, Surface};

pub(crate) fn open(
    paths: &Paths,
    opener: &Opener,
) -> Result<Vec<Box<dyn Surface>>, Box<dyn std::error::Error>> {
    let state = paths.state_dir();
    let cache = paths.cache_dir();
    Ok(vec![
        Box::new(discord_surface::open(state, cache, opener.clone())?),
        Box::new(twitter_surface::open(state, opener.clone())?),
        Box::new(youtube_surface::open(state, opener.clone())?),
    ])
}

pub(crate) fn catalogs(builder: I18nBuilder) -> I18nBuilder {
    builder
        .embedded(discord_surface::CATALOGS)
        .embedded(twitter_surface::CATALOGS)
        .embedded(youtube_surface::CATALOGS)
}
