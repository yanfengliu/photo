//! A finished metadata read can wait for the engine to poll, while the
//! path changes on disk or its owner changes in the catalog.

use std::fs;

use super::{PATIENCE, engine_with, jpegs, next_event};
use crate::commands::Target;
use crate::tasks::TaskState;

#[test]
fn a_late_camera_record_never_follows_another_replacement_or_a_relinked_master() {
    for relink in [false, true] {
        let (dir, files) = jpegs(1, 96, 64);
        let (_catalog, mut engine, ids) = engine_with(&files, 1);
        let first = ids[0];
        let next = photo_testkit::write_jpeg(dir.path(), "next.jpg", 240, 160);
        let last = photo_testkit::write_jpeg(dir.path(), "last.jpg", 384, 256);
        fs::copy(next, &files[0]).unwrap();
        let job = engine.check_open_file(first).unwrap().unwrap();
        let result = next_event(&engine);
        if relink {
            engine.catalog.relink_photo(first, &last).unwrap();
        } else {
            fs::copy(last, &files[0]).unwrap();
        }
        let expected = engine.photo(first).unwrap();
        engine.handle(result);
        assert!(engine.wait_idle(PATIENCE));
        assert!(matches!(
            engine.task(job).unwrap().state,
            TaskState::Failed(_)
        ));
        assert_eq!(engine.photo(first).unwrap(), expected);
    }
}

#[test]
fn restoring_a_removed_virtual_copy_uses_the_camera_details_now_on_its_master() {
    let (dir, files) = jpegs(1, 96, 64);
    let (_catalog, mut engine, ids) = engine_with(&files, 1);
    let master = ids[0];
    let copy = engine.create_virtual_copies(Target::Photos(ids)).unwrap()[0];
    engine
        .remove_from_catalog(Target::Photos(vec![copy]))
        .unwrap();
    let replacement = photo_testkit::write_jpeg(dir.path(), "new.jpg", 240, 160);
    fs::copy(replacement, &files[0]).unwrap();
    let run = engine.check_open_file(master).unwrap().unwrap();
    assert!(engine.wait_idle(PATIENCE));
    assert_eq!(engine.task(run).unwrap().state, TaskState::Finished);
    let updated = engine.photo(master).unwrap();
    assert_eq!(updated.metadata.width, 240);
    engine.undo().unwrap();
    let restored = engine.photo(copy).unwrap();
    assert_eq!(restored.metadata, updated.metadata);
    assert_eq!(restored.file_size, updated.file_size);
    assert_eq!(restored.file_mtime, updated.file_mtime);
}

#[test]
fn a_failed_file_check_or_an_unchanged_file_preserves_the_entire_record() {
    let (_dir, files) = jpegs(1, 96, 64);
    let (_catalog, mut engine, ids) = engine_with(&files, 1);
    let photo = ids[0];
    let old = engine.photo(photo).unwrap();
    for corrupt in [false, true] {
        if corrupt {
            fs::write(&files[0], b"partial").unwrap();
        }
        let job = engine.check_open_file(photo).unwrap().unwrap();
        assert!(engine.wait_idle(PATIENCE));
        assert_eq!(engine.task(job).unwrap().errors, u64::from(corrupt));
        assert_eq!(engine.photo(photo).unwrap(), old);
    }
}

/// Keep both old preview jobs in hand until replacements for the *same*
/// edits have been queued. Neither a successful old decode nor a missing
/// file report may then stand in for the new file.
#[test]
fn reopening_retires_old_preview_results_without_advancing_any_edit() {
    use crate::previews::{PreviewSize, PreviewState};

    for missing in [false, true] {
        let (dir, files) = jpegs(1, 96, 64);
        let (_catalog, mut engine, ids) = engine_with(&files, 1);
        let master = ids[0];
        let copy = engine.create_virtual_copies(Target::Photos(ids)).unwrap()[0];
        let views = [
            (master, PreviewSize::Standard),
            (copy, PreviewSize::Thumbnail),
        ];
        let versions = views.map(|(id, _)| engine.photo(id).unwrap().develop_version);
        if missing {
            fs::rename(&files[0], dir.path().join("away.jpg")).unwrap();
        }
        let old = views.map(|(id, size)| {
            assert!(matches!(engine.preview(id, size), PreviewState::Pending));
            next_event(&engine)
        });
        let replacement = photo_testkit::write_jpeg(dir.path(), "new.jpg", 240, 160);
        fs::copy(replacement, &files[0]).unwrap();
        let run = engine.check_open_file(master).unwrap().unwrap();
        engine.handle(next_event(&engine));
        assert_eq!(engine.task(run).unwrap().state, TaskState::Finished);
        for (id, size) in views {
            assert!(matches!(engine.preview(id, size), PreviewState::Pending));
        }
        for delayed in old {
            engine.handle(delayed);
        }
        for (id, size) in views {
            assert!(matches!(engine.preview(id, size), PreviewState::Pending));
        }
        assert!(engine.wait_idle(PATIENCE));
        for ((id, size), version) in views.into_iter().zip(versions) {
            let record = engine.photo(id).unwrap();
            assert_eq!(record.develop_version, version);
            assert!(!record.missing);
            let new = engine.preview(id, size);
            let image = new.ready().unwrap().image();
            assert_eq!((image.width, image.height), (240, 160));
        }
    }
}

#[test]
fn reopening_a_returned_original_beats_a_missing_report_in_the_same_poll() {
    let (dir, files) = jpegs(1, 96, 64);
    let (_catalog, mut engine, ids) = engine_with(&files, 1);
    let photo = ids[0];
    fs::rename(&files[0], dir.path().join("gone.jpg")).unwrap();
    engine.thumbnail(photo);
    let missing = next_event(&engine);
    let new = photo_testkit::write_jpeg(dir.path(), "new.jpg", 240, 160);
    fs::copy(new, &files[0]).unwrap();
    let run = engine.check_open_file(photo).unwrap().unwrap();
    let present = next_event(&engine);
    engine.handle(missing);
    engine.handle(present);
    engine.settle();
    assert_eq!(engine.task(run).unwrap().state, TaskState::Finished);
    assert!(!engine.photo(photo).unwrap().missing);
}
