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

pub(super) struct Verified {
    check: Check,
    metadata: PhotoMetadata,
}

#[derive(PartialEq, Eq)]
struct Check {
    photo: PhotoId,
    path: PathBuf,
    stamp: Stamp,
}

impl Engine {
    /// Check the camera details before explicitly reopening an existing
    /// original. A running check can be cancelled. An already verified
    /// header is reused only for the same file and full stamp.
    pub fn check_open_file(&mut self, photo: PhotoId) -> Result<Option<TaskId>, EngineError> {
        if self.is_read_only() {
            return Ok(None);
        }
        let record = self.catalog.photo(photo)?;
        if record.master_id.is_some() {
            return Err(EngineError::NotEditable("Open the original file.".into()));
        }
        let path = record.path;
        let Ok(stamp) = Stamp::read(&path) else {
            return Ok(None);
        };
        // A decode can have newer pixels than the catalog, which
        // records only whole seconds. Only a header read verifies EXIF.
        let check = Check { photo, path, stamp };
        if self
            .imports
            .verified
            .as_ref()
            .is_some_and(|verified| verified.check == check && verified.metadata == record.metadata)
            && !record.missing
            && record.file_size == stamp.bytes
            && record.file_mtime == stamp.modified_secs
        {
            self.reconcile_returned_file(photo, stamp)?;
            return Ok(None);
        }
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
                Ok(metadata) => match self.record_open_file(check, metadata) {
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
        metadata: PhotoMetadata,
    ) -> Result<(), EngineError> {
        // Read this again: even a missing flag can change in the time a
        // worker takes. Recheck ownership on no-op paths too.
        let record = self.catalog.photo(check.photo)?;
        let moved =
            || EngineError::NotEditable("The photo moved while opening. Open it again.".into());
        if record.path != check.path || record.master_id.is_some() {
            return Err(moved());
        }
        if record.missing
            || record.file_size != check.stamp.bytes
            || record.file_mtime != check.stamp.modified_secs
            || record.metadata != metadata
        {
            let changed = self.catalog.refresh_file_details(
                check.photo,
                &check.path,
                check.stamp.bytes,
                check.stamp.modified_secs,
                &metadata,
            )?;
            if changed.is_empty() {
                return Err(moved());
            }
            for photo in changed {
                self.reconcile_source_previews(photo, Some(check.stamp));
            }
            self.refresh(&Refresh::file_details())?;
        } else {
            self.reconcile_returned_file(check.photo, check.stamp)?;
        }
        self.imports.verified = Some(Verified { check, metadata });
        Ok(())
    }

    fn reconcile_returned_file(
        &mut self,
        master: PhotoId,
        stamp: Stamp,
    ) -> Result<(), EngineError> {
        for photo in self.catalog.file_photo_ids(master)? {
            self.reconcile_source_previews(photo, Some(stamp));
        }
        Ok(())
    }
}
