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

#[test]
fn decoding_new_pixels_before_open_does_not_verify_the_catalog_headers() {
    use photo_testkit::{DngSpec, write_dng_with};
    use std::time::{Duration, SystemTime};

    let dir = tempfile::tempdir().unwrap();
    let make = |iso, millis: u64| {
        let mut spec = DngSpec::default();
        spec.exif.iso = Some(iso);
        let path = write_dng_with(dir.path(), "same.dng", 240, 160, &spec);
        let time = SystemTime::UNIX_EPOCH + Duration::from_millis(1_700_000_000_000 + millis);
        fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(time)
            .unwrap();
        crate::stamp::Stamp::read(&path).unwrap()
    };
    let before = make(100, 100);
    let (_catalog, mut engine, ids) = engine_with(&[dir.path().join("same.dng")], 1);
    let photo = ids[0];
    assert_eq!(engine.photo(photo).unwrap().metadata.iso, Some(100));
    let after = make(6400, 700);
    assert_eq!(before.bytes, after.bytes);
    assert_eq!(before.modified_secs, after.modified_secs);
    assert_ne!(before.modified_nanos, after.modified_nanos);
    engine.open_develop(photo).unwrap();
    assert!(engine.wait_idle(PATIENCE));
    assert_eq!(engine.develop().unwrap().source_stamp, Some(after));
    engine.check_open_file(photo).unwrap();
    assert!(engine.wait_idle(PATIENCE));
    assert_eq!(engine.photo(photo).unwrap().metadata.iso, Some(6400));
    assert_eq!(
        engine.check_open_file(photo).unwrap(),
        None,
        "already verified"
    );
}

#[test]
fn smart_lens_counts_follow_a_replacement_including_copies() {
    use crate::{SmartField, SmartOp, SmartRule, SmartRules, Source};
    use photo_testkit::{DngSpec, write_dng_with};

    let dir = tempfile::tempdir().unwrap();
    let make = |lens: &str| {
        let mut spec = DngSpec::default();
        spec.exif.lens = Some(lens.to_owned());
        write_dng_with(dir.path(), "smart.dng", 240, 160, &spec)
    };
    let (_catalog, mut engine, ids) = engine_with(&[make("Original lens")], 1);
    let master = ids[0];
    engine.create_virtual_copies(Target::Photos(ids)).unwrap();
    let set = engine.create_collection_set("Gear", None).unwrap();
    let rules = SmartRules {
        match_all: true,
        rules: vec![SmartRule {
            field: SmartField::Lens,
            op: SmartOp::Contains,
            value: "Original".into(),
        }],
    };
    let child = engine
        .create_smart_collection("Old lens", Some(set), &rules)
        .unwrap();
    let counts = |engine: &crate::Engine| {
        [child, set].map(|id| {
            engine
                .collections()
                .iter()
                .find(|c| c.id == id)
                .unwrap()
                .photo_count
        })
    };
    // A set counts regular collections only (Source::Collection).
    assert_eq!(counts(&engine), [2, 0]);
    make("Replacement");
    engine.check_open_file(master).unwrap().unwrap();
    assert!(engine.wait_idle(PATIENCE));
    engine.set_source(Source::Collection(child)).unwrap();
    assert_eq!(engine.photo_count(), 0);
    assert_eq!(counts(&engine), [0, 0]);
}

#[test]
fn restoring_the_same_file_retires_missing_reports_before_during_and_after_the_check() {
    for order in 0..3 {
        let (dir, files) = jpegs(1, 96, 64);
        let (_catalog, mut engine, ids) = engine_with(&files, 1);
        let master = ids[0];
        let copy = engine.create_virtual_copies(Target::Photos(ids)).unwrap()[0];
        let gone = dir.path().join("gone.jpg");
        fs::rename(&files[0], &gone).unwrap();
        engine.thumbnail(copy);
        let missing = next_event(&engine);
        fs::rename(&gone, &files[0]).unwrap();
        let run = engine.check_open_file(master).unwrap().unwrap();
        let present = next_event(&engine);
        if order == 2 {
            engine.handle(present);
            engine.handle(missing);
        } else {
            engine.handle(missing);
            if order == 1 {
                engine.settle();
                assert!(engine.photo(master).unwrap().missing);
            }
            engine.handle(present);
        }
        engine.settle();
        assert_eq!(engine.task(run).unwrap().state, TaskState::Finished);
        for id in [master, copy] {
            assert!(!engine.photo(id).unwrap().missing, "catalog order {order}");
            assert!(
                !engine.summary(id).unwrap().missing,
                "browser order {order}"
            );
        }
    }
}

#[test]
fn reopening_an_unchanged_raw_during_the_embedded_preview_finishes_the_edited_render() {
    use crate::{PreviewOrigin, PreviewState};
    use photo_core::develop::Adj;

    let dir = tempfile::tempdir().unwrap();
    let raw = photo_testkit::write_dng(dir.path(), "interim.dng", 384, 256);
    let (_catalog, mut engine, ids) = engine_with(&[raw], 1);
    let photo = ids[0];
    engine.check_open_file(photo).unwrap().unwrap();
    assert!(engine.wait_idle(PATIENCE));
    // Establish the old preview's file stamp before the new edit.
    engine.standard_preview(photo);
    assert!(engine.wait_idle(PATIENCE));
    let first = engine.standard_preview(photo);
    let first = first.ready().unwrap();
    assert_eq!(first.origin(), PreviewOrigin::Rendered);
    assert!(first.histogram().is_some());
    engine
        .quick_adjust(Target::Photos(ids), Adj::Exposure, 1.0)
        .unwrap();
    assert!(matches!(
        engine.standard_preview(photo),
        PreviewState::Pending
    ));
    engine.handle(next_event(&engine));
    let interim = engine.standard_preview(photo);
    let interim = interim.ready().unwrap();
    assert_eq!(interim.origin(), PreviewOrigin::EmbeddedPreview);
    assert!(interim.histogram().is_none());
    assert_ne!(interim.version(), first.version());

    assert_eq!(engine.check_open_file(photo).unwrap(), None);
    engine.standard_preview(photo);
    assert!(engine.wait_idle(PATIENCE));
    let rendered = engine.standard_preview(photo);
    let rendered = rendered.ready().unwrap();
    assert_eq!(rendered.version(), interim.version());
    assert_eq!(rendered.origin(), PreviewOrigin::Rendered);
    assert!(rendered.histogram().is_some());
    assert!(rendered.image().pixels != first.image().pixels);
}
