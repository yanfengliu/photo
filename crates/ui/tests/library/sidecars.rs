//! End to end through the desktop, including a second, empty catalog.
//! Everything is on disposable photos and sidecars.

use std::fs;

use egui::{Key, Modifiers, Role};
use photo_core::meta::Rating;
use photo_engine::{TaskKind, TaskState};
use photo_testkit::{write_dng, write_jpeg};

use crate::{Studio, TestResult, id, settle, shows};

#[test]
fn a_saved_raw_edit_reaches_an_empty_catalog_and_reading_it_back_is_undoable() -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = write_dng(dir.path(), "garden.dng", 360, 240);
    let original = fs::read(&path)?;
    let sidecar = path.with_extension("xmp");
    let packet = r##"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
      <rdf:Description xmlns:other="urn:other" other:Keep="other app"/>
    </rdf:RDF>"##;
    fs::write(&sidecar, packet)?;
    let studio = Studio::new();
    let mut app = studio.app_with(vec![path.clone()]);
    settle(&mut app)?;
    let photo = id(&app, "garden.dng");
    app.press_key(Key::Num4, Modifiers::NONE)?;
    app.press_key(Key::D, Modifiers::NONE)?;
    settle(&mut app)?;
    app.set_value(Role::Slider, "Exposure", -0.55)?;
    app.set_value(Role::Slider, "Brilliance", 41.0)?;
    app.set_value(Role::Slider, "Vibrance", 26.0)?;
    settle(&mut app)?;
    let saved = app.app().engine().develop_settings(photo)?;
    assert_eq!(saved.tone.brilliance, 41.0);
    app.press_key(Key::S, Modifiers::COMMAND)?;
    assert!(app.app().dialog_open());
    assert!(shows(&app, "garden.xmp"));
    app.press_key(Key::Escape, Modifiers::NONE)?;
    assert!(!app.app().dialog_open());
    assert_eq!(fs::read_to_string(&sidecar)?, packet);

    app.click(Role::Button, "XMP…")?;
    app.click(Role::Button, "Save XMP")?;
    settle(&mut app)?;
    assert!(!app.app().dialog_open());
    let task = app.app().engine().tasks().last().unwrap();
    assert_eq!(task.kind, TaskKind::SaveMetadata);
    assert_eq!(task.state, TaskState::Finished);
    let written = fs::read_to_string(&sidecar)?;
    assert!(written.contains("other app"));
    assert!(written.contains("Exposure2012"));
    assert!(written.contains("SettingsFormat"));
    assert!(!written.contains("crs:Brilliance"));

    let another = Studio::new();
    let imported = another.app_with(vec![path.clone()]);
    let new = id(&imported, "garden.dng");
    assert_eq!(imported.app().engine().develop_settings(new)?, saved);
    assert_eq!(imported.app().engine().photo(new)?.rating, Rating::new(4));

    app.set_value(Role::Slider, "Brilliance", -27.0)?;
    settle(&mut app)?;
    let before = app.app().engine().develop_settings(photo)?;
    assert_eq!(before.tone.brilliance, -27.0);
    app.click(Role::Button, "XMP…")?;
    app.click(Role::RadioButton, "Read into Photo")?;
    app.click(Role::Button, "Read XMP")?;
    settle(&mut app)?;
    assert!(!app.app().dialog_open());
    assert_eq!(app.app().engine().develop_settings(photo)?, saved);
    assert_eq!(app.app().engine().develop().unwrap().settings(), &saved);
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(app.app().engine().develop_settings(photo)?, before);
    assert_eq!(fs::read_to_string(&sidecar)?, written);
    assert_eq!(fs::read(&path)?, original);
    Ok(())
}

#[test]
fn grid_writes_each_original_once_and_develop_only_writes_the_active_original() -> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = write_dng(dir.path(), "pair.dng", 300, 200);
    let jpg = write_jpeg(dir.path(), "pair.jpg", 300, 200);
    let files = [raw.clone(), jpg.clone()];
    let first = fs::read(&raw)?;
    let second = fs::read(&jpg)?;
    let studio = Studio::new();
    let mut app = studio.app_with(files.to_vec());
    settle(&mut app)?;
    app.click(Role::ListBoxOption, "pair.dng")?;
    app.press_key(Key::A, Modifiers::COMMAND)?;
    let active = app.app().engine().active_photo().unwrap();
    let active_path = app.app().engine().photo(active)?.path;
    app.press_key(Key::D, Modifiers::NONE)?;
    settle(&mut app)?;
    app.set_value(Role::Slider, "Brilliance", 27.0)?;
    app.press_key(Key::S, Modifiers::COMMAND)?;
    app.click(Role::Button, "Save XMP")?;
    settle(&mut app)?;
    assert_eq!(raw.with_extension("xmp").exists(), active_path == raw);
    assert_eq!(jpg.with_extension("jpg.xmp").exists(), active_path == jpg);
    app.press_key(Key::G, Modifiers::NONE)?;
    app.click(Role::ListBoxOption, "pair.dng")?;
    app.press_key(Key::Quote, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(app.app().engine().photo_count(), 3);
    app.press_key(Key::A, Modifiers::COMMAND)?;
    app.click(Role::Button, "XMP…")?;
    assert!(shows(&app, "2 originals"));
    assert!(shows(&app, "1 virtual copy stays in the catalog."));
    app.click(Role::DisclosureTriangle, "Review XMP paths")?;
    settle(&mut app)?;
    assert!(shows(&app, "pair.xmp"));
    assert!(shows(&app, "pair.jpg.xmp"));
    app.click(Role::Button, "Save XMP")?;
    settle(&mut app)?;
    let task = app.app().engine().tasks().last().unwrap();
    assert_eq!(task.kind, TaskKind::SaveMetadata);
    assert_eq!((task.done, task.total, task.errors), (2, 2, 0));
    assert!(raw.with_extension("xmp").is_file());
    assert!(jpg.with_extension("jpg.xmp").is_file());
    assert_eq!(fs::read(raw)?, first);
    assert_eq!(fs::read(jpg)?, second);
    Ok(())
}

#[test]
fn read_can_be_stopped_before_it_replaces_the_catalog_and_never_saves_back() -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = write_dng(dir.path(), "cancel.dng", 240, 160);
    let sidecar = path.with_extension("xmp");
    let studio = Studio::new();
    let mut app = studio.app_with(vec![path]);
    settle(&mut app)?;
    let photo = id(&app, "cancel.dng");
    app.press_key(Key::S, Modifiers::COMMAND)?;
    app.click(Role::Button, "Save XMP")?;
    settle(&mut app)?;
    let bytes = fs::read(&sidecar)?;
    app.press_key(Key::Num5, Modifiers::NONE)?;
    app.app_mut().hold_results(true);
    app.click(Role::Button, "XMP…")?;
    app.click(Role::RadioButton, "Read into Photo")?;
    app.click(Role::Button, "Read XMP")?;
    assert!(app.app().dialog_open());
    app.press_key(Key::Num1, Modifiers::NONE)?;
    assert_eq!(app.app().engine().photo(photo)?.rating, Rating::new(5));
    app.press_key(Key::Escape, Modifiers::NONE)?;
    app.app_mut().hold_results(false);
    settle(&mut app)?;
    let last = app.app().engine().tasks().last().unwrap();
    assert_eq!(last.state, TaskState::Cancelled);
    assert_eq!(app.app().engine().photo(photo)?.rating, Rating::new(5));
    assert_eq!(fs::read(sidecar)?, bytes);
    Ok(())
}

#[test]
fn a_read_reports_both_missing_and_broken_sidecars_in_one_selection() -> TestResult {
    let dir = tempfile::tempdir()?;
    let missing = write_dng(dir.path(), "outside.dng", 310, 200);
    let broken = write_dng(dir.path(), "broken.dng", 330, 240);
    let valid = write_dng(dir.path(), "valid.dng", 300, 200);
    let studio = Studio::new();
    let mut app = studio.app_with(vec![missing, broken.clone(), valid.clone()]);
    settle(&mut app)?;
    let first = id(&app, "outside.dng");
    let last = id(&app, "valid.dng");
    app.press_key(Key::A, Modifiers::COMMAND)?;
    app.press_key(Key::Num4, Modifiers::NONE)?;
    fs::write(broken.with_extension("xmp"), b"<broken")?;
    fs::write(
        valid.with_extension("xmp"),
        r##"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
        <rdf:Description xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="2"/>
        </rdf:RDF>"##,
    )?;
    app.click(Role::Button, "XMP…")?;
    app.click(Role::RadioButton, "Read into Photo")?;
    app.click(Role::Button, "Read XMP")?;
    settle(&mut app)?;
    assert_eq!(app.app().engine().photo(first)?.rating, Rating::new(4));
    assert_eq!(app.app().engine().photo(last)?.rating, Rating::new(2));
    assert!(shows(&app, "broken.xmp"));
    // The dialog already contains the per-file errors. A duplicate with
    // unbounded paths in a narrow toast can cover the entire workspace.
    assert!(app.app().toasts().any(|text| text == "Check 1 XMP file."));
    assert!(!app.app().toasts().any(|text| text.contains("broken.xmp")));
    assert!(shows(
        &app,
        "1 original had no XMP sidecar and stayed unchanged."
    ));
    app.click(Role::Button, "Done")?;
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(app.app().engine().photo(last)?.rating, Rating::new(4));
    Ok(())
}

#[test]
fn a_read_without_a_sidecar_keeps_the_edit_and_a_broken_file_is_named_and_preserved() -> TestResult
{
    let dir = tempfile::tempdir()?;
    let path = write_dng(dir.path(), "frame.dng", 300, 200);
    let sidecar = path.with_extension("xmp");
    let studio = Studio::new();
    let mut app = studio.app_with(vec![path]);
    settle(&mut app)?;
    let photo = id(&app, "frame.dng");
    app.press_key(Key::Num4, Modifiers::NONE)?;
    app.click(Role::Button, "XMP…")?;
    app.click(Role::RadioButton, "Read into Photo")?;
    app.click(Role::Button, "Read XMP")?;
    settle(&mut app)?;
    assert!(shows(&app, "No XMP sidecars found."));
    assert!(!sidecar.exists());
    assert_eq!(app.app().engine().photo(photo)?.rating, Rating::new(4));

    fs::write(&sidecar, b"<broken")?;
    app.press_key(Key::S, Modifiers::COMMAND)?;
    app.click(Role::Button, "Save XMP")?;
    settle(&mut app)?;
    assert_eq!(fs::read(&sidecar)?, b"<broken");
    assert_eq!(app.app().engine().tasks().last().unwrap().errors, 1);
    assert!(shows(&app, "frame.xmp"));
    assert!(app.app().dialog_open());
    app.click(Role::Button, "Done")?;
    assert!(!app.app().dialog_open());
    Ok(())
}

#[test]
fn a_save_with_two_originals_that_share_a_sidecar_is_refused_as_a_whole() -> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = write_dng(dir.path(), "frame.dng", 300, 200);
    // Keep both fixtures decodable while exercising two RAW extensions.
    let other = raw.with_extension("arw");
    fs::copy(&raw, &other)?;
    let jpg = write_jpeg(dir.path(), "outside.jpg", 100, 100);
    let studio = Studio::new();
    let mut app = studio.app_with(vec![jpg.clone(), raw.clone(), other]);
    settle(&mut app)?;
    assert_eq!(app.app().engine().photo_count(), 3);
    app.press_key(Key::A, Modifiers::COMMAND)?;
    app.click(Role::Button, "XMP…")?;
    assert!(shows(
        &app,
        "Two originals share frame.xmp. Select one at a time."
    ));
    assert!(app.control(Role::Button, "Save XMP")?.disabled);
    app.press_key(Key::Enter, Modifiers::NONE)?;
    assert!(app.app().dialog_open());
    app.press_key(Key::Escape, Modifiers::NONE)?;
    assert!(!raw.with_extension("xmp").exists());
    assert!(!jpg.with_extension("jpg.xmp").exists());
    Ok(())
}

#[test]
fn a_copy_alone_cannot_overwrite_the_originals_sidecar() -> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = write_dng(dir.path(), "copy.dng", 240, 160);
    let studio = Studio::new();
    let mut app = studio.app_with(vec![raw.clone()]);
    settle(&mut app)?;
    app.press_key(Key::Quote, Modifiers::COMMAND)?;
    settle(&mut app)?;
    let engine = app.app().engine();
    assert!(
        engine
            .photo(engine.active_photo().unwrap())?
            .master_id
            .is_some()
    );
    app.press_key(Key::D, Modifiers::NONE)?;
    settle(&mut app)?;
    app.click(Role::Button, "XMP…")?;
    assert!(shows(&app, "1 virtual copy stays in the catalog."));
    assert!(app.control(Role::Button, "Save XMP")?.disabled);
    app.press_key(Key::Enter, Modifiers::NONE)?;
    app.press_key(Key::Escape, Modifiers::NONE)?;
    assert!(!raw.with_extension("xmp").exists());
    Ok(())
}

#[test]
fn saving_during_a_guided_edit_keeps_the_visible_value_in_one_step() -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = write_dng(dir.path(), "queued.dng", 384, 256);
    let studio = Studio::new();
    let mut app = studio.app_with(vec![path.clone()]);
    let photo = id(&app, "queued.dng");
    app.press_key(Key::D, Modifiers::NONE)?;
    settle(&mut app)?;
    app.click(Role::DisclosureTriangle, "Basic")?;
    app.click(Role::DisclosureTriangle, "Detail")?;
    app.set_value(Role::Slider, "Noise Luminance", 31.0)?;
    app.set_value(Role::Slider, "Noise Color", 49.0)?;
    settle(&mut app)?;
    let count = app.app().engine().history(photo)?.len();
    app.click(Role::Button, "Guided Distortion")?;
    settle(&mut app)?;
    app.app_mut().hold_results(true);
    app.set_value(Role::Slider, "Guide Distortion", 30.0)?;
    app.set_value(Role::Slider, "Guide Distortion", 60.0)?;
    assert_eq!(
        app.control(Role::Slider, "Guide Distortion")?.value,
        Some(60.0)
    );
    assert_eq!(
        app.app()
            .engine()
            .develop()
            .unwrap()
            .settings()
            .lens
            .distortion,
        30.0
    );
    app.press_key(Key::S, Modifiers::COMMAND)?;
    app.click(Role::Button, "Save XMP")?;
    app.app_mut().hold_results(false);
    settle(&mut app)?;
    let expected = app.app().engine().develop_settings(photo)?;
    assert_eq!(expected.lens.distortion, 60.0);
    assert_eq!(app.app().engine().history(photo)?.len(), count + 1);
    let another = Studio::new();
    let imported = another.app_with(vec![path]);
    let second = id(&imported, "queued.dng");
    assert_eq!(imported.app().engine().develop_settings(second)?, expected);
    Ok(())
}

#[test]
fn an_external_camera_raw_sidecar_can_be_read_and_undone_without_rewriting_it() -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = write_dng(dir.path(), "external.dng", 300, 200);
    let sidecar = path.with_extension("xmp");
    let studio = Studio::new();
    let mut app = studio.app_with(vec![path]);
    settle(&mut app)?;
    let photo = id(&app, "external.dng");
    app.press_key(Key::Num4, Modifiers::NONE)?;
    let original = app.app().engine().develop_settings(photo)?;
    let packet = r##"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
      <rdf:Description xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
        crs:ProcessVersion="11.0" crs:Exposure2012="+1.10" crs:Whites2012="-28"
        crs:Shadows2012="55" crs:Vibrance="+20" crs:Saturation="-5" />
    </rdf:RDF>"##;
    fs::write(&sidecar, packet)?;
    app.press_key(Key::S, Modifiers::COMMAND)?;
    app.click(Role::RadioButton, "Read into Photo")?;
    app.click(Role::Button, "Read XMP")?;
    settle(&mut app)?;
    let after = app.app().engine().develop_settings(photo)?;
    assert_eq!(after.tone.exposure, 1.1);
    assert_eq!(after.tone.whites, -28.0);
    assert_eq!(after.tone.shadows, 55.0);
    assert_eq!(after.presence.vibrance, 20.0);
    assert_eq!(after.presence.saturation, -5.0);
    assert_eq!(after.tone.brilliance, 0.0);
    assert_eq!(app.app().engine().photo(photo)?.rating, Rating::new(0));
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(app.app().engine().develop_settings(photo)?, original);
    assert_eq!(app.app().engine().photo(photo)?.rating, Rating::new(4));
    assert_eq!(fs::read_to_string(sidecar)?, packet);
    Ok(())
}
