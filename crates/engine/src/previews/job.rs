//! The worker side of a preview: check the file on disk against the source,
//! or make the pixels afresh and write them back.
//!
//! The source file's size and modification time are read once, at the start
//! of the job, before any pixels: a cache file is accepted only if it
//! recorded exactly those, and a new file records them. If the source
//! changes after that, the recorded stamp is the older one and the next
//! request renders again; the pixels can never claim a newer file than they
//! came from.
//!
//! A cache file counts only if its pixels came from where they should:
//! a render, or the embedded preview for settings this build cannot read.
//! A RAW photo that has to be rendered shows its embedded preview first,
//! handed over through `interim` while the render runs.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use photo_core::develop::{DevelopSettings, WbPreset};
use photo_core::meta::{FileKind, PhotoId};
use photo_develop::CancelToken;

use super::disk::{self, Header};
use super::render::{self, RenderError, RenderSource};
use super::{Preview, PreviewOrigin, PreviewSize};
use crate::sources::Sources;
use crate::stamp::Stamp;

/// What a worker learned about the source file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceSeen {
    /// The file was there.
    Present,
    /// The file was not there.
    Missing,
    /// The file could not be checked.
    Unknown,
}

/// An earlier renderer's preview can stand in for a missing original,
/// but must be replaced when it returns, even if the file is unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PreviewStamp {
    Source(Stamp),
    OfflineOnly,
}

/// The outcome of a preview job.
pub(crate) struct JobResult {
    pub(crate) preview: Result<Preview, String>,
    pub(crate) source: SourceSeen,
    /// How to verify these pixels against an available original.
    pub(super) stamp: Option<PreviewStamp>,
}

/// Everything a worker needs to make one preview, captured on the engine's
/// thread when the job was queued.
pub(crate) struct PreviewJob {
    pub(crate) root: PathBuf,
    pub(crate) photo: PhotoId,
    pub(crate) size: PreviewSize,
    pub(crate) version: u64,
    pub(crate) path: PathBuf,
    pub(crate) kind: FileKind,
    /// `None` when the settings were saved by a newer build.
    pub(crate) settings: Option<DevelopSettings>,
    pub(crate) sources: Sources,
    pub(crate) cancel: CancelToken,
    /// Retired when a new source or edit supersedes this request.
    pub(crate) request: crate::jobs::CancelToken,
}

impl PreviewJob {
    pub(crate) fn run(self, interim: &dyn Fn(Preview)) -> JobResult {
        // The old cache does not say whether a camera applied the gains.
        // Decode decides from the contents, independently of the suffix.
        // Leave As Shot, raster and unreadable edits on the original key.
        let balanced = self.kind == FileKind::Raw
            && self
                .settings
                .as_ref()
                .is_some_and(|s| s.white_balance.preset != WbPreset::AsShot);
        let file = if balanced {
            disk::balanced_path(&self.root, self.photo, self.size, self.version)
        } else {
            disk::file_path(&self.root, self.photo, self.size, self.version)
        };
        let stamp = match fs::metadata(&self.path) {
            Ok(metadata) => Stamp::of(&metadata),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return self.offline(&file),
            Err(error) => {
                return JobResult {
                    preview: Err(format!("cannot read {}: {error}", self.path.display())),
                    source: SourceSeen::Unknown,
                    stamp: None,
                };
            }
        };
        let wanted = if self.settings.is_some() {
            PreviewOrigin::Rendered
        } else {
            PreviewOrigin::EmbeddedPreview
        };
        if let Some((header, image)) = disk::read(&file)
            && header.version == self.version
            && header.size == self.size
            && header.source == stamp
            && header.origin == wanted
        {
            return JobResult {
                preview: Ok(Preview::new(
                    image,
                    self.version,
                    self.size,
                    header.origin,
                    header.histogram,
                )),
                source: SourceSeen::Present,
                stamp: Some(PreviewStamp::Source(stamp)),
            };
        }
        if let (FileKind::Raw, Some(settings)) = (self.kind, &self.settings)
            && let Ok(first) = render::embedded(
                &self.path,
                self.kind,
                settings.orientation,
                self.size.long_edge(),
            )
        {
            interim(Preview::new(
                first.image,
                self.version,
                self.size,
                first.origin,
                None,
            ));
        }
        let source = RenderSource {
            path: &self.path,
            kind: self.kind,
            stamp,
            settings: self.settings.as_ref(),
            sources: &self.sources,
            cancel: &self.cancel,
        };
        match render::render(&source, self.size.long_edge()) {
            Ok(rendered) => {
                let histogram = (self.size == PreviewSize::Standard)
                    .then(|| photo_imaging::histogram(&rendered.image));
                let header = Header {
                    version: self.version,
                    size: self.size,
                    origin: rendered.origin,
                    source: stamp,
                    histogram,
                };
                // A job for a newer version can finish first; this one's
                // file would then be stale before it was written.
                if !self.request.is_cancelled()
                    && !disk::newer_exists(&self.root, self.photo, self.size, self.version)
                {
                    match disk::write(&file, &header, &rendered.image) {
                        Ok(()) => {
                            disk::remove_older(&self.root, self.photo, self.size, self.version);
                        }
                        Err(error) => {
                            log::warn!("cannot write preview {}: {error}", file.display());
                        }
                    }
                }
                JobResult {
                    preview: Ok(Preview::new(
                        rendered.image,
                        self.version,
                        self.size,
                        header.origin,
                        header.histogram,
                    )),
                    source: SourceSeen::Present,
                    stamp: Some(PreviewStamp::Source(stamp)),
                }
            }
            Err(RenderError::Missing) => self.offline(&file),
            Err(RenderError::Failed(reason)) => JobResult {
                preview: Err(reason),
                source: SourceSeen::Present,
                stamp: Some(PreviewStamp::Source(stamp)),
            },
        }
    }

    /// Without an original, prefer the current renderer's preview. Let
    /// the previous one stand in only until the original is available.
    fn offline(&self, file: &Path) -> JobResult {
        let read = |path: &Path| {
            disk::read(path)
                .filter(|(header, _)| header.version == self.version && header.size == self.size)
        };
        let found = read(file)
            .map(|(h, image)| (PreviewStamp::Source(h.source), h, image))
            .or_else(|| {
                let previous = disk::file_path(&self.root, self.photo, self.size, self.version);
                if previous == file {
                    return None;
                }
                read(&previous).map(|(h, image)| (PreviewStamp::OfflineOnly, h, image))
            });
        let (preview, stamp) = match found {
            Some((stamp, header, image)) => {
                let preview = Preview::new(
                    image,
                    self.version,
                    self.size,
                    header.origin,
                    header.histogram,
                );
                (Ok(preview), Some(stamp))
            }
            _ => (
                Err(format!("the file is missing: {}", self.path.display())),
                None,
            ),
        };
        JobResult {
            preview,
            source: SourceSeen::Missing,
            stamp,
        }
    }
}

/// The thumbnail of a file offered for import: the decoder's embedded
/// preview, as the file stores it.
pub(crate) fn candidate(path: &Path) -> Result<Preview, String> {
    match photo_decode::embedded_preview(path, PreviewSize::Thumbnail.long_edge()) {
        Ok(Some(image)) => Ok(Preview::new(
            image,
            0,
            PreviewSize::Thumbnail,
            PreviewOrigin::EmbeddedPreview,
            None,
        )),
        Ok(None) => Err("the file has no embedded preview".to_string()),
        Err(error) => Err(error.to_string()),
    }
}
