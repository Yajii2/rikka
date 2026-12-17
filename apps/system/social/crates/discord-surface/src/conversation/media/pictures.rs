use std::sync::Arc;
use std::time::Duration;

use discord_core::Picture;
use rikka_app::prelude::*;
use rikka_ui::ImageSource;
use social_lightbox::{Frames, Still};

use crate::pictures;

const BLUR: u32 = 12;

pub(crate) fn frames(picture: &Picture, side: f32, bound: Size) -> Option<Arc<Frames>> {
    let bytes = pictures::fetched(picture, side)?;
    match decoded_frames(picture, bytes, bound) {
        Fetch::Ready(frames) => Some(frames),
        _ => None,
    }
}

fn decoded_frames(picture: &Picture, bytes: Arc<[u8]>, bound: Size) -> Fetch<Frames> {
    let (width, height) = (bound.width.ceil() as u32, bound.height.ceil() as u32);
    fetch_blocking(
        ("discord-frames", picture.url().to_owned(), width, height),
        move || Frames::decode(&bytes, width.max(1) * 2, height.max(1) * 2),
    )
}

pub(crate) fn blurred(picture: &Picture) -> Option<ImageSource> {
    let bytes = pictures::fetched(picture, 64.0)?;
    let decoded = fetch_blocking(("discord-blurred", picture.url().to_owned()), move || {
        shrink(&bytes)
    });
    match decoded {
        Fetch::Ready(still) => Some(still.source()),
        _ => None,
    }
}

fn shrink(bytes: &[u8]) -> rikka_image::Result<Still> {
    let still = rikka_image::read(bytes).decode()?.thumbnail(BLUR, BLUR)?;
    let (width, height) = still.dimensions();
    let pixels: Vec<u8> = still.into_rgba8();
    Ok(Still {
        width,
        height,
        pixels: Arc::from(pixels),
        delay: Duration::ZERO,
    })
}
