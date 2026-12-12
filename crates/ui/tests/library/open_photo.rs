//! Open one original directly in Develop, through the desktop UI.

mod file_details;
mod reopen;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::{Key, Modifiers, Role};
use photo_core::meta::{FileKind, Rating};
use photo_engine::{Source, TaskKind, TaskState};
use photo_ui::harness::Harness;
use photo_ui::{CanvasImage, Module, PhotoApp};

use crate::{Studio, TestResult, active, id, settle};

#[derive(Debug)]
struct File(PathBuf);

impl egui::DroppedFile for File {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        panic!("the engine opens the path on a worker")
    }
}

fn drop_on_window(harness: &mut Harness<PhotoApp>, paths: &[&Path]) -> TestResult {
    harness.drop_files(
        paths
            .iter()
            .map(|path| Arc::new(File(path.to_path_buf())) as egui::DroppedFileHandle)
            .collect(),
    )?;
    Ok(())
}

fn check_develop(harness: &Harness<PhotoApp>, name: &str) -> TestResult {
    let app = harness.app();
    let photo = id(harness, name);
    assert_eq!(app.module(), Module::Develop);
    assert_eq!(app.engine().active_photo(), Some(photo));
    assert_eq!(app.engine().selection().selected(), [photo]);
    assert_eq!(app.engine().develop().ok_or("a session")?.photo(), photo);
    assert_eq!(app.canvas_shows().photo, Some(photo));
    assert_eq!(app.canvas_shows().image, CanvasImage::Rendered);
    assert!(app.canvas_shows().current);
    Ok(())
}

#[test]
fn dropping_a_raw_opens_only_it_in_place_with_its_sidecar_and_keeps_catalog_edits() -> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = photo_testkit::write_dng(dir.path(), "First.DNG", 288, 192);
    let other = photo_testkit::write_jpeg(dir.path(), "second.jpg", 192, 128);
    let original = std::fs::read(&raw)?;
    let xmp = r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
        <rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/"
            xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
            xmp:Rating="4" crs:Exposure2012="+0.75"/>
        </rdf:RDF>"#;
    std::fs::write(raw.with_extension("xmp"), xmp)?;
    let studio = Studio::new();
    let mut harness = studio.app();
    harness.run()?;
    // No waiting on the UI thread. An import only completes when the
    // frame loop is allowed to poll the engine again.
    harness.app_mut().hold_results(true);
    drop_on_window(&mut harness, &[&raw])?;
    let engine = harness.app().engine();
    assert_eq!(engine.photo_count(), 0);
    assert_eq!(engine.tasks().len(), 1);
    assert_eq!(engine.tasks()[0].kind, TaskKind::Import);
    assert_eq!(engine.tasks()[0].state, TaskState::Running);
    harness.app_mut().hold_results(false);
    harness.run_until(1000, |app| app.module() == Module::Develop)?;
    settle(&mut harness)?;
    check_develop(&harness, "First.DNG")?;
    let first = id(&harness, "First.DNG");
    let engine = harness.app().engine();
    assert_eq!(engine.source_counts().all_photos, 1);
    let summary = engine.summary(first).ok_or("the RAW")?;
    assert_eq!(summary.path, raw);
    assert_eq!(summary.rating, Rating::new(4));
    assert_eq!(engine.develop().ok_or("a session")?.kind(), FileKind::Raw);
    assert_eq!(engine.develop_settings(first)?.tone.exposure, 0.75);

    harness.set_value(Role::Slider, "Exposure", 1.5)?;
    settle(&mut harness)?;
    drop_on_window(&mut harness, &[&other])?;
    settle(&mut harness)?;
    check_develop(&harness, "second.jpg")?;
    assert_eq!(harness.app().engine().source(), &Source::PreviousImport);
    // The RAW is hidden by Previous Import. Find its master without
    // starting a redundant import or reapplying the XMP over our edit.
    let imports = |engine: &photo_engine::Engine| {
        engine
            .tasks()
            .iter()
            .filter(|t| t.kind == TaskKind::Import)
            .count()
    };
    let count = imports(harness.app().engine());
    drop_on_window(&mut harness, &[&raw])?;
    settle(&mut harness)?;
    check_develop(&harness, "First.DNG")?;
    let engine = harness.app().engine();
    assert_eq!(engine.source(), &Source::AllPhotos);
    assert_eq!(engine.active_photo(), Some(first));
    assert_eq!(
        imports(engine),
        count,
        "a hidden original should open directly"
    );
    assert_eq!(engine.source_counts().all_photos, 2);
    assert_eq!(engine.develop_settings(first)?.tone.exposure, 1.5);
    let tasks = engine.tasks().len();
    drop_on_window(&mut harness, &[&raw])?;
    settle(&mut harness)?;
    assert_eq!(harness.app().engine().tasks().len(), tasks);
    harness.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut harness)?;
    assert_eq!(
        harness
            .app()
            .engine()
            .develop_settings(first)?
            .tone
            .exposure,
        0.75
    );
    assert_eq!(std::fs::read(&raw)?, original);
    assert_eq!(std::fs::read_to_string(raw.with_extension("xmp"))?, xmp);
    Ok(())
}

#[test]
fn invalid_drops_keep_the_current_photo_and_explain_what_happened() -> TestResult {
    let dir = tempfile::tempdir()?;
    let first = photo_testkit::write_jpeg(dir.path(), "first.jpg", 192, 128);
    let raw = photo_testkit::write_dng(dir.path(), "other.dng", 288, 192);
    let missing = dir.path().join("missing.dng");
    let broken = dir.path().join("broken.jpg");
    let stray = dir.path().join("notes.txt");
    std::fs::write(&stray, b"not a photo")?;
    std::fs::write(&broken, b"not a JPEG")?;
    let studio = Studio::new();
    let mut harness = studio.app_with(vec![first.clone()]);
    settle(&mut harness)?;
    for (paths, reason) in [
        (vec![raw.as_path(), first.as_path()], "one photo"),
        (vec![dir.path()], "folder"),
        (vec![&missing], "missing.dng"),
        (vec![&stray], "notes.txt"),
        (vec![&broken], "broken.jpg"),
    ] {
        drop_on_window(&mut harness, &paths)?;
        settle(&mut harness)?;
        let messages = harness.app().toasts().collect::<Vec<_>>();
        assert!(
            messages.iter().any(|message| message.contains(reason)),
            "{messages:?}"
        );
        assert_eq!(active(&harness).as_deref(), Some("first.jpg"));
        assert_eq!(harness.app().module(), Module::Library);
        assert_eq!(harness.app().engine().source_counts().all_photos, 1);
    }
    drop_on_window(&mut harness, &[&raw])?;
    settle(&mut harness)?;
    check_develop(&harness, "other.dng")
}

#[test]
fn the_empty_library_button_and_shortcut_open_the_chosen_file_and_cancel_changes_nothing()
-> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = photo_testkit::write_dng(dir.path(), "photo.dng", 288, 192);
    let jpeg = photo_testkit::write_jpeg(dir.path(), "photo.jpg", 192, 128);
    let studio = Studio::new();
    let mut harness = studio.app();
    let mut choices = [None, Some(raw), Some(jpeg)].into_iter();
    harness
        .app_mut()
        .set_photo_picker(move || choices.next().expect("three choices"));
    harness.run()?;
    harness.click(Role::Button, "Open Photo…")?;
    assert!(harness.app().engine().tasks().is_empty(), "cancelled");
    assert_eq!(harness.app().module(), Module::Library);
    harness.click(Role::Button, "Open Photo…")?;
    settle(&mut harness)?;
    check_develop(&harness, "photo.dng")?;
    harness.press_key(Key::G, Modifiers::NONE)?;
    assert!(!harness.control(Role::Button, "Open…")?.disabled);
    harness.press_key(Key::O, Modifiers::COMMAND)?;
    settle(&mut harness)?;
    check_develop(&harness, "photo.jpg")
}

#[test]
fn opening_another_file_flushes_a_waiting_crop_to_the_old_photo_as_one_undo_step() -> TestResult {
    let dir = tempfile::tempdir()?;
    let first = photo_testkit::write_dng(dir.path(), "first.dng", 288, 192);
    let next = photo_testkit::write_jpeg(dir.path(), "next.jpg", 192, 128);
    let studio = Studio::new();
    let mut harness = studio.app_with(vec![first.clone(), next.clone()]);
    settle(&mut harness)?;
    drop_on_window(&mut harness, &[&first])?;
    settle(&mut harness)?;
    let first = id(&harness, "first.dng");
    let steps = harness.app().engine().history(first)?.len();
    harness.press_key(Key::R, Modifiers::NONE)?;
    settle(&mut harness)?;
    harness.app_mut().hold_results(true);
    harness.set_value(Role::Slider, "Crop Angle", 2.0)?;
    harness.set_value(Role::Slider, "Crop Angle", 4.0)?;
    let engine = harness.app().engine();
    assert_eq!(engine.history(first)?.len(), steps);
    assert_eq!(
        engine
            .develop()
            .ok_or("an open crop")?
            .settings()
            .crop
            .angle,
        2.0
    );
    assert_eq!(
        harness.control(Role::Slider, "Crop Angle")?.value,
        Some(4.0)
    );
    harness
        .app_mut()
        .set_photo_picker(move || Some(next.clone()));
    harness.press_key(Key::O, Modifiers::COMMAND)?;
    harness.app_mut().hold_results(false);
    settle(&mut harness)?;
    check_develop(&harness, "next.jpg")?;
    let engine = harness.app().engine();
    assert_eq!(engine.history(first)?.len(), steps + 1);
    assert_eq!(engine.develop_settings(first)?.crop.angle, 4.0);
    assert_eq!(
        engine
            .develop()
            .ok_or("the new photo")?
            .settings()
            .crop
            .angle,
        0.0
    );
    harness.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut harness)?;
    assert_eq!(
        harness.app().engine().develop_settings(first)?.crop.angle,
        0.0
    );
    check_develop(&harness, "next.jpg")
}

#[test]
fn a_busy_open_can_be_cancelled_and_ignores_competing_requests() -> TestResult {
    let dir = tempfile::tempdir()?;
    let first = photo_testkit::write_jpeg(dir.path(), "first.jpg", 192, 128);
    let next = photo_testkit::write_dng(dir.path(), "next.dng", 288, 192);
    let studio = Studio::new();
    let mut harness = studio.app_with(vec![first.clone()]);
    settle(&mut harness)?;
    harness.app_mut().set_photo_picker(|| panic!("busy"));
    harness.app_mut().hold_results(true);
    drop_on_window(&mut harness, &[&next])?;
    assert!(harness.control(Role::Button, "Open…")?.disabled);
    harness.press_key(Key::O, Modifiers::COMMAND)?;
    drop_on_window(&mut harness, &[&first])?;
    assert_eq!(harness.app().module(), Module::Library);
    harness.click(Role::Button, "Cancel opening photo")?;
    harness.app_mut().hold_results(false);
    settle(&mut harness)?;
    let engine = harness.app().engine();
    assert_eq!(engine.tasks().len(), 2);
    assert_eq!(engine.tasks()[1].state, TaskState::Cancelled);
    assert_eq!(engine.source_counts().all_photos, 1);
    assert_eq!(active(&harness).as_deref(), Some("first.jpg"));
    assert_eq!(harness.app().module(), Module::Library);
    assert!(!harness.control(Role::Button, "Open…")?.disabled);
    harness
        .app_mut()
        .set_photo_picker(move || Some(next.clone()));
    harness.click(Role::Button, "Open…")?;
    settle(&mut harness)?;
    check_develop(&harness, "next.dng")
}

#[test]
fn a_dialog_or_focused_text_field_owns_input_including_file_drops() -> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = photo_testkit::write_dng(dir.path(), "photo.dng", 288, 192);
    let studio = Studio::new();
    let mut harness = studio.app();
    harness
        .app_mut()
        .set_photo_picker(|| panic!("input is already in use"));
    harness.run()?;
    harness.click(Role::Button, "Import Photos…")?;
    harness.press_key(Key::O, Modifiers::COMMAND)?;
    drop_on_window(&mut harness, &[&raw])?;
    assert!(harness.app().dialog_open());
    harness.press_key(Key::Escape, Modifiers::NONE)?;
    harness.press_key(Key::F, Modifiers::COMMAND)?;
    assert!(harness.control(Role::TextInput, "Search text")?.focused);
    harness.press_key(Key::O, Modifiers::COMMAND)?;
    drop_on_window(&mut harness, &[&raw])?;
    settle(&mut harness)?;
    assert!(harness.app().engine().tasks().is_empty());
    assert_eq!(harness.app().module(), Module::Library);
    Ok(())
}

#[test]
fn a_typed_number_stays_with_its_photo_when_the_user_clicks_open() -> TestResult {
    let dir = tempfile::tempdir()?;
    let first = photo_testkit::write_jpeg(dir.path(), "first.jpg", 192, 128);
    let next = photo_testkit::write_dng(dir.path(), "next.dng", 288, 192);
    let studio = Studio::new();
    let mut harness = studio.app_with(vec![first]);
    harness.press_key(Key::D, Modifiers::NONE)?;
    settle(&mut harness)?;
    let first = id(&harness, "first.jpg");
    harness
        .app_mut()
        .set_photo_picker(|| panic!("typing a number"));
    harness.click(Role::TextInput, "Exposure")?;
    harness.press_key(Key::A, Modifiers::COMMAND)?;
    harness.type_text("1.25")?;
    harness.press_key(Key::O, Modifiers::COMMAND)?;
    drop_on_window(&mut harness, &[&next])?;
    assert_eq!(harness.app().engine().active_photo(), Some(first));
    harness
        .app_mut()
        .set_photo_picker(move || Some(next.clone()));
    harness.click(Role::Button, "Open…")?;
    settle(&mut harness)?;
    check_develop(&harness, "next.dng")?;
    let engine = harness.app().engine();
    assert_eq!(engine.develop_settings(first)?.tone.exposure, 1.25);
    assert_eq!(
        engine
            .develop()
            .ok_or("a session")?
            .settings()
            .tone
            .exposure,
        0.0
    );
    Ok(())
}

#[test]
fn escape_can_cancel_an_open_when_the_activity_bar_is_hidden() -> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = photo_testkit::write_dng(dir.path(), "photo.dng", 288, 192);
    let studio = Studio::new();
    let mut harness = studio.app();
    harness.run()?;
    harness.click(Role::Button, "Hide top bar")?;
    harness.app_mut().hold_results(true);
    drop_on_window(&mut harness, &[&raw])?;
    harness.press_key(Key::Escape, Modifiers::NONE)?;
    harness.app_mut().hold_results(false);
    settle(&mut harness)?;
    assert_eq!(
        harness.app().engine().tasks()[0].state,
        TaskState::Cancelled
    );
    assert_eq!(harness.app().engine().photo_count(), 0);
    assert_eq!(harness.app().module(), Module::Library);
    assert!(!harness.app().layout().top_bar);
    Ok(())
}

#[test]
fn a_sidecar_warning_still_opens_the_imported_photo_and_leaves_the_sidecar_alone() -> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = photo_testkit::write_dng(dir.path(), "photo.dng", 288, 192);
    let xmp = raw.with_extension("xmp");
    std::fs::write(&xmp, b"broken XML")?;
    let studio = Studio::new();
    let mut harness = studio.app();
    harness.run()?;
    drop_on_window(&mut harness, &[&raw])?;
    settle(&mut harness)?;
    check_develop(&harness, "photo.dng")?;
    assert!(harness.app().toasts().any(|text| text.contains("sidecar")));
    assert_eq!(std::fs::read(&xmp)?, b"broken XML");
    Ok(())
}

#[test]
fn a_folder_import_owns_the_selection_until_it_finishes() -> TestResult {
    let shoot = tempfile::tempdir()?;
    photo_testkit::write_jpeg(shoot.path(), "first.jpg", 192, 128);
    let elsewhere = tempfile::tempdir()?;
    let raw = photo_testkit::write_dng(elsewhere.path(), "next.dng", 288, 192);
    let studio = Studio::new();
    let mut harness = studio.app();
    harness
        .app_mut()
        .set_photo_picker(|| panic!("an import is already running"));
    harness.run()?;
    harness.click(Role::Button, "Import Photos…")?;
    harness.set_text(
        Role::TextInput,
        "Source folder",
        &shoot.path().display().to_string(),
    )?;
    settle(&mut harness)?;
    harness.app_mut().hold_results(true);
    harness.click(Role::Button, "Import 1 Photo")?;
    assert!(harness.control(Role::Button, "Open…")?.disabled);
    harness.press_key(Key::O, Modifiers::COMMAND)?;
    drop_on_window(&mut harness, &[&raw])?;
    harness.app_mut().hold_results(false);
    settle(&mut harness)?;
    assert_eq!(active(&harness).as_deref(), Some("first.jpg"));
    assert_eq!(harness.app().module(), Module::Library);
    assert_eq!(harness.app().engine().source_counts().all_photos, 1);
    assert!(!harness.control(Role::Button, "Open…")?.disabled);
    Ok(())
}

#[test]
fn a_write_protected_catalog_cannot_add_a_file_by_button_shortcut_or_drop() -> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = photo_testkit::write_dng(dir.path(), "photo.dng", 288, 192);
    let studio = Studio::new();
    drop(studio.options.open_engine()?);
    let path = &studio.options.catalog_path;
    let original = std::fs::metadata(path)?.permissions();
    let mut permissions = original.clone();
    permissions.set_readonly(true);
    std::fs::set_permissions(path, permissions)?;
    if std::fs::OpenOptions::new().write(true).open(path).is_ok() {
        std::fs::set_permissions(path, original)?;
        eprintln!("skipped: this user can write a read-only file");
        return Ok(());
    }
    let before = std::fs::read(path)?;
    let mut harness = studio.app();
    harness
        .app_mut()
        .set_photo_picker(|| panic!("the catalog is protected"));
    harness.run()?;
    assert!(harness.control(Role::Button, "Open…")?.disabled);
    assert!(harness.control(Role::Button, "Open Photo…")?.disabled);
    harness.press_key(Key::O, Modifiers::COMMAND)?;
    drop_on_window(&mut harness, &[&raw])?;
    settle(&mut harness)?;
    assert!(
        harness
            .app()
            .toasts()
            .any(|message| message.contains("write-protected"))
    );
    assert!(harness.app().engine().tasks().is_empty());
    assert_eq!(harness.app().module(), Module::Library);
    drop(harness);
    std::fs::set_permissions(path, original)?;
    assert_eq!(std::fs::read(path)?, before);
    Ok(())
}
