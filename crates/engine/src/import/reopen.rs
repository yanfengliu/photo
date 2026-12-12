//! Explicitly opening an existing original. Refresh the file's own
//! metadata before the UI selects it (a lens or date filter may change).
//! Never repeat the import or reapply a sidecar over catalog edits.

use std::path::PathBuf;

use photo_core::meta::{PhotoId, PhotoMetadata};

use crate::browse::Refresh;
use crate::engine::{Engine, JobFailure};
use crate::error::EngineError;
use crate::jobs::Lane;
use crate::stamp::Stamp;
use crate::tasks::{TaskId, TaskKind, TaskState};

struct Check {
    photo: PhotoId,
    path: PathBuf,
    stamp: Stamp,
    replaced: bool,
}

impl Engine {
    /// Check the camera details before explicitly reopening an existing
    /// original. A running check can be cancelled. If the very same file
    /// is still open in Develop there is nothing to do.
    pub fn check_open_file(&mut self, photo: PhotoId) -> Result<Option<TaskId>, EngineError> {
        if self.is_read_only() {
            return Ok(None);
        }
        let record = self.catalog.photo(photo)?;
        let path = record.path;
        let Ok(stamp) = Stamp::read(&path) else {
            return Ok(None);
        };
        let loaded = self
            .develop()
            .filter(|s| s.photo == photo)
            .and_then(|s| s.source_stamp);
        let replaced = record.missing
            || record.file_size != stamp.bytes
            || record.file_mtime != stamp.modified_secs
            || loaded.is_some_and(|old| old != stamp);
        if !replaced && loaded == Some(stamp) {
            return Ok(None);
        }
        // The catalog stores whole seconds. Without a live stamp even a
        // replacement of the same size and second can have different EXIF.
        let check = Check {
            photo,
            path,
            stamp,
            replaced,
        };
        let (task, cancel) = self
            .tasks
            .start(TaskKind::ReadMetadata, "Reading camera details", 1);
        self.submit(
            Lane::Urgent,
            None,
            Some(cancel),
            move |_| {
                let result = photo_decode::read_metadata(&check.path).map_err(|e| e.to_string());
                Box::new(move |engine: &mut Engine| engine.checked_open_file(task, check, result))
            },
            move |engine, failure| {
                let state = match failure {
                    JobFailure::Skipped => TaskState::Cancelled,
                    JobFailure::Panicked(message) => TaskState::Failed(message),
                };
                engine.tasks.finish(task, state);
                true
            },
        );
        Ok(Some(task))
    }

    fn checked_open_file(
        &mut self,
        task: TaskId,
        check: Check,
        result: Result<PhotoMetadata, String>,
    ) -> bool {
        let state = if self.tasks.is_cancelled(task) {
            TaskState::Cancelled
        } else if Stamp::read(&check.path).ok() != Some(check.stamp) {
            TaskState::Failed("The file changed while opening. Open it again.".into())
        } else {
            match result {
                Ok(metadata) => match self.record_open_file(check, &metadata) {
                    Ok(()) => TaskState::Finished,
                    Err(error) => TaskState::Failed(error.to_string()),
                },
                Err(error) => {
                    // A damaged file already in the catalog can still show
                    // its last preview and the decode error in Develop.
                    self.toasts
                        .error(format!("Could not refresh camera details: {error}"));
                    if let Some(info) = self.tasks.get_mut(task) {
                        info.errors = 1;
                    }
                    TaskState::Finished
                }
            }
        };
        if let Some(info) = self.tasks.get_mut(task) {
            info.done = 1;
        }
        self.tasks.finish(task, state);
        true
    }

    fn record_open_file(
        &mut self,
        check: Check,
        metadata: &PhotoMetadata,
    ) -> Result<(), EngineError> {
        if !check.replaced && self.catalog.photo(check.photo)?.metadata == *metadata {
            return Ok(());
        }
        let changed = self.catalog.refresh_file_details(
            check.photo,
            &check.path,
            check.stamp.bytes,
            check.stamp.modified_secs,
            metadata,
        )?;
        if changed.is_empty() {
            return Err(EngineError::NotEditable(
                "The photo moved while opening. Open it again.".into(),
            ));
        }
        for photo in changed {
            self.discard_source_previews(photo);
        }
        self.refresh(&Refresh::list())
    }
}
