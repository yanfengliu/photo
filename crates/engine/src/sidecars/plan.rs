//! A confirmation names a fixed set of originals. Selection, filters or
//! a relink must never silently redirect it to another sidecar.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use photo_catalog::{PhotoRecord, same_name_key};
use photo_core::meta::{FileKind, PhotoId};

use crate::{Engine, EngineError, Target, TaskId};

/// Which copy of the metadata the photographer wants to keep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidecarDirection {
    /// Save catalog values to sidecars.
    Save,
    /// Read sidecars into the catalog as one undoable change.
    Read,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Original {
    id: PhotoId,
    source: PathBuf,
    sidecar: PathBuf,
}

/// Destinations for an explicit XMP transfer. The engine supplies the
/// paths, so a confirmation cannot name an arbitrary output file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SidecarPlan {
    originals: Vec<Original>,
    copies: usize,
    conflict: Option<PathBuf>,
}

impl SidecarPlan {
    /// The sidecars in the same order as their originals.
    pub fn files(&self) -> impl ExactSizeIterator<Item = &Path> {
        self.originals.iter().map(|entry| entry.sidecar.as_path())
    }

    /// Virtual copies skipped. A selected copy never selects its master.
    pub fn skipped_copies(&self) -> usize {
        self.copies
    }

    /// The first destination shared by two originals, if any. Such a
    /// transfer is ambiguous and will be refused before any file work.
    pub fn conflict(&self) -> Option<&Path> {
        self.conflict.as_deref()
    }

    fn add(&mut self, id: PhotoId, path: &Path, kind: FileKind, copy: bool) {
        if copy {
            self.copies += 1;
        } else {
            self.originals.push(Original {
                id,
                source: path.to_owned(),
                sidecar: photo_xmp::sidecar_path(path, kind),
            });
        }
    }
}

// APFS and Windows normally ignore case. Include canonical Unicode
// equivalents and the whole path so different folders stay independent.
fn conflict(paths: impl Iterator<Item = impl AsRef<Path>>) -> Option<PathBuf> {
    let mut seen = HashSet::new();
    for path in paths {
        let path = path.as_ref();
        if !seen.insert(same_name_key(&path.to_string_lossy())) {
            return Some(path.to_owned());
        }
    }
    None
}

// Resolve folders once, and only for a basename that occurs in more
// than one directory. Different spellings can reach the same folder via
// a link or ".." even before the sidecar exists.
fn check_folders(records: &[PhotoRecord]) -> Result<(), EngineError> {
    let mut groups = HashMap::<String, Vec<PathBuf>>::new();
    for record in records {
        let path = photo_xmp::sidecar_path(&record.path, record.kind);
        let name = path.file_name().unwrap_or_default();
        groups
            .entry(same_name_key(&name.to_string_lossy()))
            .or_default()
            .push(path);
    }
    let mut folders = HashMap::new();
    for paths in groups.values().filter(|group| group.len() > 1) {
        let mut seen = HashSet::new();
        for path in paths {
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let resolved = folders
                .entry(parent)
                .or_insert_with(|| parent.canonicalize())
                .as_ref()
                .map_err(|error| {
                    EngineError::NotEditable(format!(
                        "Could not verify the XMP folder {}: {error}",
                        parent.display()
                    ))
                })?;
            if !seen.insert(same_name_key(&resolved.to_string_lossy())) {
                return Err(EngineError::NotEditable(format!(
                    "Two originals share {}. Select one at a time.",
                    path.display()
                )));
            }
        }
    }
    Ok(())
}

impl Engine {
    /// Resolve a selection once for display and confirmation. No file I/O.
    pub fn sidecar_plan(&self, target: &Target) -> Result<SidecarPlan, EngineError> {
        let mut plan = SidecarPlan::default();
        for id in self.resolve(target) {
            if let Some(s) = self.summary(id) {
                plan.add(id, &s.path, s.kind, s.is_virtual_copy());
            } else {
                let record = self.photo(id)?;
                plan.add(id, &record.path, record.kind, record.master_id.is_some());
            }
        }
        let shared = conflict(plan.files());
        plan.conflict = shared;
        Ok(plan)
    }

    /// Recheck ownership and destination against current catalog records
    /// immediately before starting a confirmed transfer.
    pub fn transfer_sidecars(
        &mut self,
        plan: SidecarPlan,
        direction: SidecarDirection,
    ) -> Result<TaskId, EngineError> {
        if self.is_read_only() {
            return Err(EngineError::NotEditable(
                "The catalog is write-protected.".into(),
            ));
        }
        let ids = plan.originals.iter().map(|entry| entry.id).collect();
        let masters = self.masters(&Target::Photos(ids))?;
        if masters.is_empty()
            || masters.len() != plan.originals.len()
            || masters.iter().zip(&plan.originals).any(|(record, entry)| {
                record.id != entry.id
                    || record.path != entry.source
                    || photo_xmp::sidecar_path(&record.path, record.kind) != entry.sidecar
            })
        {
            return Err(EngineError::NotEditable(
                "The originals changed. Check the selection and try again.".into(),
            ));
        }
        self.commit_edit()?;
        match direction {
            SidecarDirection::Save => self.save_sidecars(masters),
            SidecarDirection::Read => Ok(self.read_sidecars(masters)),
        }
    }

    pub(super) fn masters(&self, target: &Target) -> Result<Vec<PhotoRecord>, EngineError> {
        let photos = self.resolve(target);
        let mut records = self.catalog.photos(&photos)?;
        records.retain(|record| record.master_id.is_none());
        check_folders(&records)?;
        Ok(records)
    }
}
