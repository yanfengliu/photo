//! The camera record belongs to the file. The annotations, settings and
//! history belong to the photographer, independently for every copy.

use std::fs;
use std::path::Path;

use egui::{Key, Modifiers};
use photo_core::meta::Rating;
use photo_engine::{ExportOutcome, Filter, Source, Target, TaskState, TextField};
use photo_testkit::{DngSpec, write_dng, write_dng_with};
use photo_ui::{Module, open_in_engine};

use super::{check_develop, drop_on_window};
use crate::{PATIENCE, Studio, TestResult, id, settle};

fn replace(path: &Path) -> TestResult {
    let mut next = DngSpec::default();
    next.exif.iso = Some(3200);
    next.exif.lens = Some("E 150-500mm F5-6.7 A057".into());
    next.exif.focal_length_mm = Some(500.0);
    next.exif.gps = None;
    next.exif.artist = None;
    let replacement = write_dng_with(path.parent().unwrap(), "other.dng", 384, 256, &next);
    fs::copy(replacement, path)?;
    Ok(())
}

#[test]
fn a_reopened_raw_keeps_each_copys_edits_and_exports_the_new_camera_details() -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = write_dng(dir.path(), "frame.dng", 240, 160);
    let studio = Studio::new();
    let mut engine = studio.options.open_engine()?;
    let first = open_in_engine(&mut engine, &path, PATIENCE)?.photo;
    let initial = engine.photo(first)?;
    assert!(initial.metadata.gps.is_some());
    let original = || Target::Photos(vec![first]);
    let copy = engine.create_virtual_copies(original())?[0];
    let duplicate = || Target::Photos(vec![copy]);
    engine.set_text(original(), TextField::Creator, "My credit")?;
    engine.set_text(duplicate(), TextField::Caption, "Long version")?;
    engine.add_keywords(original(), &["birds"])?;
    engine.set_rating(duplicate(), Rating::new(4))?;
    engine.quick_adjust(duplicate(), photo_core::develop::Adj::Brilliance, 25.0)?;
    let history = engine.history(copy)?.len();
    let undo = engine.undo_label().map(str::to_owned);
    let old_lens = initial.metadata.lens.clone().unwrap();
    engine.set_filter(Filter {
        lenses: vec![old_lens],
        ..Filter::default()
    })?;
    assert_eq!(engine.photo_count(), 2);
    replace(&path)?;
    let bytes = fs::read(&path)?;
    let sidecar = path.with_extension("xmp");
    fs::write(&sidecar, b"not an XMP packet")?;
    let opened = open_in_engine(&mut engine, &path, PATIENCE)?;
    assert_eq!(opened.photo, first);
    assert!(!opened.imported);
    assert_eq!(engine.active_photo(), Some(first));
    let updated = engine.photo(first)?;
    assert_eq!(
        (updated.metadata.width, updated.metadata.height),
        (384, 256)
    );
    assert_eq!(updated.metadata.iso, Some(3200));
    assert_eq!(
        updated.metadata.lens.as_deref(),
        Some("E 150-500mm F5-6.7 A057")
    );
    assert_eq!(updated.metadata.focal_length_mm, Some(500.0));
    assert!(updated.metadata.gps.is_none());
    assert_eq!(updated.file_size, bytes.len() as u64);
    assert_eq!(updated.import_id, initial.import_id);
    assert_eq!(updated.creator, "My credit");
    assert_eq!(engine.keywords_of(original())?[0].keyword.name, "birds");
    assert_eq!(
        engine.source(),
        &Source::AllPhotos,
        "the old lens filter no longer matches"
    );
    assert_eq!(engine.photo_count(), 2);
    assert_eq!(engine.summary(first).unwrap().width, 384);
    let other = engine.photo(copy)?;
    assert_eq!(other.metadata, updated.metadata);
    assert_eq!(other.file_size, updated.file_size);
    assert_eq!(other.caption, "Long version");
    assert_eq!(other.rating, Rating::new(4));
    assert_eq!(engine.develop_settings(copy)?.tone.brilliance, 25.0);
    assert_eq!(engine.history(copy)?.len(), history);
    assert_eq!(engine.undo_label(), undo.as_deref());
    engine.undo()?;
    assert_eq!(engine.develop_settings(copy)?.tone.brilliance, 0.0);
    assert_eq!(engine.photo(copy)?.metadata, updated.metadata);
    let mut settings = engine.default_export_settings();
    // Studio keeps its default export folder under the protected catalog.
    settings.location.folder = photo_engine::Folder::Specific(dir.path().join("exports"));
    assert!(!settings.metadata.strip_location);
    let run = engine.start_export(original(), settings)?;
    assert!(engine.wait_idle(PATIENCE));
    let result = &engine.export_results(run).unwrap()[0].result;
    let Ok(ExportOutcome::Written { path: exported, .. }) = result else {
        panic!("export failed: {result:?}");
    };
    let exported = exported.clone();
    let jpeg = open_in_engine(&mut engine, &exported, PATIENCE)?.photo;
    let meta = engine.photo(jpeg)?.metadata;
    assert_eq!(meta.iso, updated.metadata.iso);
    assert_eq!(meta.lens, updated.metadata.lens);
    assert_eq!(meta.focal_length_mm, Some(500.0));
    assert!(
        meta.gps.is_none(),
        "the old location must not follow the new original"
    );
    assert_eq!(fs::read(&path)?, bytes);
    assert_eq!(fs::read(sidecar)?, b"not an XMP packet");
    drop(engine);
    let saved = studio.options.open_engine()?;
    assert_eq!(saved.photo(first)?.metadata, updated.metadata);
    assert_eq!(saved.photo(copy)?.metadata, updated.metadata);
    Ok(())
}

#[test]
fn cancelling_a_changed_file_open_keeps_the_old_record_and_can_be_retried() -> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = write_dng(dir.path(), "frame.dng", 240, 160);
    let studio = Studio::new();
    let mut app = studio.app_with(vec![raw.clone()]);
    settle(&mut app)?;
    let photo = id(&app, "frame.dng");
    let old = app.app().engine().photo(photo)?;
    replace(&raw)?;
    app.app_mut().hold_results(true);
    drop_on_window(&mut app, &[&raw])?;
    app.press_key(Key::Escape, Modifiers::NONE)?;
    app.app_mut().hold_results(false);
    settle(&mut app)?;
    assert_eq!(app.app().module(), Module::Library);
    assert_eq!(app.app().engine().photo(photo)?, old);
    assert_eq!(
        app.app().engine().tasks().last().unwrap().state,
        TaskState::Cancelled
    );
    drop_on_window(&mut app, &[&raw])?;
    settle(&mut app)?;
    check_develop(&app, "frame.dng")?;
    assert_eq!(app.app().engine().photo(photo)?.metadata.iso, Some(3200));
    Ok(())
}
