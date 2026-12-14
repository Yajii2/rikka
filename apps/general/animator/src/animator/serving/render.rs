use std::time::Duration;

use animator_assistant::{RenderRequest, RenderView};
use animator_cast::Resolution;
use animator_stage::{Capture, CaptureResult, CaptureView, Picture};
use rikka_app::prelude::*;
use rikka_contact_sheet::{ContactSheet, Layout, Tile, tile_size};
use rikka_tool::{Image, Media, Reply};
use rikka_types::PixelSize;
use tokio::sync::oneshot;

use super::camera::shot_of;
use super::{ReplySender, ServeError, ToolResult};
use crate::animator::Animator;

const WAIT: Duration = Duration::from_secs(60);

impl Animator {
    pub(super) fn render(&mut self, request: RenderRequest, reply: ReplySender) {
        let frames = match request.frames.is_empty() {
            true => vec![self.transport.frame()],
            false => request.frames,
        };
        let view = match request.view {
            RenderView::Film => CaptureView::CameraMotion,
            RenderView::View => CaptureView::Free,
            RenderView::Placed(placement) => CaptureView::Shot(shot_of(&placement)),
        };
        let resolution = self.output.resolution();
        let aspect = f64::from(resolution.width()) / f64::from(resolution.height().max(1));
        let layout = tile_size(
            frames.len(),
            aspect,
            tile_width(request.width.max(2), resolution),
        );
        let (done, waiting) = oneshot::channel();
        {
            let mut stage = self.stage.lock();
            stage.capture(Capture {
                frames,
                view,
                size: PixelSize::new(layout.width, layout.height),
                done,
            });
            stage.watchers().repaint();
        }
        spawn(
            deliver(waiting, reply, layout),
            |_: &mut Animator, (): ()| skip_view(),
        );
    }
}

async fn deliver(
    waiting: oneshot::Receiver<CaptureResult>,
    mut reply: ReplySender,
    layout: Layout,
) {
    let captured = tokio::select! {
        captured = tokio::time::timeout(WAIT, waiting) => captured,
        () = reply.closed() => return,
    };
    let result = match captured {
        Ok(Ok(Ok(pictures))) => tokio::task::spawn_blocking(move || sheet(pictures, layout))
            .await
            .unwrap_or_else(|error| Err(ServeError::ContactSheetTask(error))),
        Ok(Ok(Err(error))) => Err(ServeError::Capture(error)),
        Ok(Err(_)) => Err(ServeError::StageClosed),
        Err(_) => Err(ServeError::RenderTimeout),
    };
    let _ = reply.send(result);
}

fn tile_width(longest: u32, output: Resolution) -> u32 {
    match output.is_portrait() {
        true => (longest * output.width() / output.height()).max(1),
        false => longest,
    }
}

fn sheet(pictures: Vec<Picture>, layout: Layout) -> ToolResult {
    let Layout {
        columns,
        width,
        height,
        ..
    } = layout;
    let frames: Vec<String> = pictures
        .iter()
        .map(|picture| picture.frame.to_string())
        .collect();
    let tiles = pictures
        .into_iter()
        .map(|picture| Tile {
            width,
            height,
            label: Some(format!("frame {}", picture.frame)),
            rgba: picture.rgba,
        })
        .collect();
    let png = ContactSheet::new(tiles, columns)
        .png()
        .map_err(ServeError::ContactSheet)?;
    let report = match frames.len() {
        1 => format!("Frame {}, {width}×{height}.", frames[0]),
        _ => format!(
            "Frames {} in {columns} columns, left to right and top to bottom, each {width}×{height}.",
            frames.join(", ")
        ),
    };
    Ok(Reply::new(report).display(Image::inline(Media::Png, png)))
}
