//! Saves of metadata to sidecars, with the worker held so that the order
//! in which they are asked for, cancelled and run is fixed.

use photo_core::meta::{FileKind, Rating};

use super::{PATIENCE, engine_with, hold_worker, jpegs};
use crate::commands::Target;
use crate::sidecars::image_info;
use crate::tasks::TaskState;

#[test]
fn cancelling_the_newest_save_of_a_sidecar_leaves_the_older_one_to_reach_the_file() {
    let (_files_dir, files) = jpegs(1, 96, 64);
    let (_dir, mut engine, ids) = engine_with(&files, 1);
    let photo = || Target::Photos(vec![ids[0]]);
    // The one worker is busy, so both saves wait for it.
    let release = hold_worker(&mut engine);
    engine.set_rating(photo(), Rating::new(1)).unwrap();
    let older = engine.save_metadata_to_files(photo()).unwrap();
    engine.set_rating(photo(), Rating::new(5)).unwrap();
    let newer = engine.save_metadata_to_files(photo()).unwrap();
    assert!(engine.cancel_task(newer));
    release.send(()).unwrap();
    assert!(engine.wait_idle(PATIENCE));

    let state = |task| engine.task(task).map(|info| info.state.clone());
    assert_eq!(state(older), Some(TaskState::Finished));
    assert_eq!(state(newer), Some(TaskState::Cancelled));
    let sidecar = photo_xmp::sidecar_path(&files[0], FileKind::Raster);
    let kept = photo_xmp::read_sidecar(&sidecar, image_info(FileKind::Raster, 96, 64)).unwrap();
    assert_eq!(
        kept.map(|data| data.rating),
        Some(Rating::new(1)),
        "the save that was not cancelled is in the file"
    );
}

#[test]
fn sidecars_with_colliding_names_are_rejected_before_any_job_starts() {
    let dir = tempfile::tempdir().unwrap();
    let first = photo_testkit::write_dng(dir.path(), "Cafe\u{301}.dng", 96, 64);
    let second = photo_testkit::write_dng(dir.path(), "CAFÉ.arw", 96, 64);
    let third = photo_testkit::write_jpeg(dir.path(), "independent.jpg", 96, 64);
    let files = [third.clone(), first.clone(), second.clone()];
    let (_catalog, mut engine, ids) = engine_with(&files, 1);
    let target = Target::Photos(ids);
    let before = engine.tasks().len();
    assert!(engine.save_metadata_to_files(target.clone()).is_err());
    assert!(engine.read_metadata_from_files(target).is_err());
    assert_eq!(engine.tasks().len(), before);
    assert!(!first.with_extension("xmp").exists());
    assert!(!second.with_extension("xmp").exists());
    assert!(!third.with_extension("jpg.xmp").exists());
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_cannot_redirect_a_confirmed_xmp_save() {
    use crate::SidecarDirection;
    use std::os::unix::fs::symlink;

    let (dir, files) = jpegs(1, 96, 64);
    let (_catalog, mut engine, ids) = engine_with(&files, 1);
    let plan = engine.sidecar_plan(&Target::Photos(ids)).unwrap();
    let sidecar = plan.files().next().unwrap().to_owned();
    let elsewhere = dir.path().join("unrelated.xmp");
    // A link can arrive after the user has reviewed the path.
    let release = hold_worker(&mut engine);
    let task = engine
        .transfer_sidecars(plan, SidecarDirection::Save)
        .unwrap();
    symlink(&elsewhere, &sidecar).unwrap();
    release.send(()).unwrap();
    assert!(engine.wait_idle(PATIENCE));
    assert!(!elsewhere.exists());
    assert!(sidecar.is_symlink());
    assert_eq!(engine.task(task).unwrap().errors, 1);
    assert_eq!(engine.metadata_issues(task).unwrap()[0].path, sidecar);
}

#[test]
fn a_confirmed_sidecar_destination_is_never_redirected_to_a_relinked_file() {
    use crate::SidecarDirection;

    let (dir, files) = jpegs(1, 96, 64);
    let (_catalog, mut engine, ids) = engine_with(&files, 1);
    let photo = ids[0];
    let other = photo_testkit::write_jpeg(dir.path(), "different.jpg", 96, 64);
    let plan = engine.sidecar_plan(&Target::Photos(ids)).unwrap();
    let source = photo_xmp::sidecar_path(&files[0], FileKind::Raster);
    let destination = photo_xmp::sidecar_path(&other, FileKind::Raster);
    assert_eq!(plan.files().next().unwrap(), source);
    engine.catalog.relink_photo(photo, &other).unwrap();
    for direction in [SidecarDirection::Save, SidecarDirection::Read] {
        assert!(engine.transfer_sidecars(plan.clone(), direction).is_err());
    }
    assert!(engine.wait_idle(PATIENCE));
    assert!(!source.exists());
    assert!(!destination.exists());
}
