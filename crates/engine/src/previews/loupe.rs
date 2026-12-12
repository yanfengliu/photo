//! A focus check in the Library needs the developed pixels at their native
//! resolution. Only the part in view is rendered, in memory, on the same
//! pool and from the same decoded source as the previews. No Develop
//! session is opened and no detail tile goes to disk.

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use photo_core::colorimetry::RgbSpace;
use photo_core::develop::DevelopSettings;
use photo_core::geom::Rect;
use photo_core::image::Rgba8Image;
use photo_core::meta::PhotoId;
use photo_develop::{CancelToken, Quality, RenderRequest, Renderer, actual_size_view};
use photo_imaging::View;

use crate::engine::{Engine, JobFailure};
use crate::jobs::{JobKey, Lane};
use crate::sources::Sources;
use crate::stamp::Stamp;

/// What is available for the requested 1:1 rectangle in the Library.
#[derive(Clone, Debug)]
pub enum LoupeDetail {
    /// Decoding or rendering. Keep the ordinary preview visible.
    Pending,
    /// Full quality, one pixel per output pixel, in sRGB.
    Ready(Arc<Rgba8Image>),
    /// No full-resolution picture is available. The preview may still work.
    Failed(String),
}

pub(super) struct Request {
    pub(super) photo: PhotoId,
    pub(super) stamp: Option<Stamp>,
    version: u64,
    view: View,
    cancel: CancelToken,
    // Panning a mask-heavy edit shouldn't parse its JSON every frame.
    settings: Option<Arc<DevelopSettings>>,
    detail: LoupeDetail,
    /// When requested, or when a failure started its retry delay.
    pub(super) since: Instant,
}

impl Request {
    pub(super) fn pending(&self) -> bool {
        matches!(self.detail, LoupeDetail::Pending)
    }
}

impl Engine {
    /// The visible region of the catalog edit, in full-resolution output
    /// pixels. Ask each frame alongside the standard preview, which also
    /// watches for changes to the file. The newest request replaces any
    /// earlier one, even for a different photo. The call never decodes or
    /// renders on the caller's thread.
    pub fn loupe_detail(&mut self, photo: PhotoId, rect: Rect) -> LoupeDetail {
        let subject = match self.subject(photo) {
            Ok(subject) => subject,
            Err(error) => return LoupeDetail::Failed(error.to_string()),
        };
        let view = actual_size_view(rect);
        let version = subject.version;
        let previous = self
            .previews
            .loupe
            .as_ref()
            .filter(|held| held.photo == photo && held.version == version);
        if let Some(kept) = previous
            && match kept.detail {
                // A pan will not bring a missing original back.
                LoupeDetail::Failed(_) => kept.since.elapsed() < self.previews.retry_after,
                _ => kept.view == view,
            }
        {
            if kept.pending() {
                self.promote(&JobKey::Loupe);
            }
            return kept.detail.clone();
        }

        let settings = previous
            .and_then(|kept| kept.settings.clone())
            .map_or_else(|| self.catalog.develop_settings(photo).map(Arc::new), Ok);
        self.clear_loupe();
        let cancel = CancelToken::new();
        self.previews.loupe = Some(Request {
            photo,
            stamp: None,
            version,
            view,
            cancel: cancel.clone(),
            settings: settings.as_ref().ok().cloned(),
            detail: LoupeDetail::Pending,
            since: Instant::now(),
        });
        let settings = match settings {
            Ok(settings) => settings,
            Err(error) => {
                let reason = error.to_string();
                self.finish_loupe(&cancel, Err(reason.clone()));
                return LoupeDetail::Failed(reason);
            }
        };
        let sources = self.sources.clone();
        let failed = cancel.clone();
        self.submit(
            Lane::Interactive,
            Some(JobKey::Loupe),
            None,
            move |_| {
                let result = render(&subject.path, &sources, &settings, view, &cancel);
                Box::new(move |engine| engine.finish_loupe(&cancel, result))
            },
            move |engine, failure| {
                let reason = match failure {
                    JobFailure::Skipped => "Cancelled".into(),
                    JobFailure::Panicked(reason) => reason,
                };
                engine.finish_loupe(&failed, Err(reason))
            },
        );
        LoupeDetail::Pending
    }

    /// Release the tile and stop work when leaving the 1:1 view.
    pub fn clear_loupe(&mut self) {
        if let Some(request) = self.previews.loupe.take() {
            request.cancel.cancel();
        }
    }

    // A pan away and back can ask for exactly the same pixels again.
    // Check the original request's token even for a late failure.
    fn finish_loupe(&mut self, cancel: &CancelToken, result: Result<Tile, String>) -> bool {
        if cancel.is_cancelled() {
            return false;
        }
        let Some(request) = &mut self.previews.loupe else {
            return false;
        };
        match result {
            Ok(tile) => {
                request.stamp = Some(tile.stamp);
                request.detail = LoupeDetail::Ready(Arc::new(tile.image));
                let (photo, version) = (request.photo, request.version);
                self.remember_size(photo, version, tile.size);
                self.reconcile_loupe(photo);
            }
            Err(reason) => {
                request.since = Instant::now();
                request.detail = LoupeDetail::Failed(reason);
            }
        }
        true
    }
}

struct Tile {
    stamp: Stamp,
    size: (u32, u32),
    image: Rgba8Image,
}

fn render(
    path: &Path,
    sources: &Sources,
    settings: &DevelopSettings,
    view: View,
    cancel: &CancelToken,
) -> Result<Tile, String> {
    if cancel.is_cancelled() {
        return Err("Cancelled".into());
    }
    let stamp = Stamp::read(path).map_err(|error| error.to_string())?;
    let source = sources
        .decode(path, stamp)
        .map_err(|error| error.to_string())?;
    let size = photo_develop::output_size(&source, settings);
    let request = RenderRequest {
        source: &source,
        settings,
        view,
        quality: Quality::Full,
        space: RgbSpace::Srgb,
    };
    let image = Renderer::new()
        .render_rgba8(&request, cancel)
        .ok_or("Cancelled")?;
    Ok(Tile { size, image, stamp })
}
