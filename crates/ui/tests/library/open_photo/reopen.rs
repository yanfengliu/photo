//! A second Open of the active master must notice a replacement even
//! when the path and the catalog ID stay the same.

use std::time::Duration;

use super::*;
use photo_engine::{DevelopLoad, StillSettings};

#[test]
fn dropping_a_replaced_raw_reloads_its_pixels_and_keeps_the_same_edit_and_history() -> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = photo_testkit::write_dng(dir.path(), "first.dng", 240, 160);
    let other = photo_testkit::write_dng(dir.path(), "replacement.dng", 384, 256);
    let studio = Studio::new();
    let mut app = studio.app();
    app.run()?;
    drop_on_window(&mut app, &[&raw])?;
    settle(&mut app)?;
    check_develop(&app, "first.dng")?;
    let photo = id(&app, "first.dng");
    app.set_value(Role::Slider, "Brilliance", 48.0)?;
    settle(&mut app)?;
    let engine = app.app().engine();
    let before = engine.develop_settings(photo)?;
    let steps = engine.history(photo)?.len();
    let version = engine.develop().unwrap().version();
    assert_eq!(engine.develop().unwrap().output_size(), Some((240, 160)));
    drop_on_window(&mut app, &[&raw])?;
    settle(&mut app)?;
    assert_eq!(app.app().engine().develop().unwrap().version(), version);
    std::fs::copy(other, &raw)?;
    drop_on_window(&mut app, &[&raw])?;
    settle(&mut app)?;
    check_develop(&app, "first.dng")?;
    let engine = app.app().engine();
    let session = engine.develop().unwrap();
    assert_eq!(session.output_size(), Some((384, 256)));
    assert_eq!(session.photo(), photo);
    assert_eq!(engine.photo_count(), 1);
    assert_eq!(engine.history(photo)?.len(), steps);
    assert_eq!(session.settings(), &before);
    let full = engine.render_photo_rgba8(photo, StillSettings::Current, None)?;
    let frame = session.frame().unwrap().image();
    assert_eq!((frame.width, frame.height), (full.width, full.height));
    assert!(
        frame.pixels == full.pixels,
        "the canvas agrees with the still render"
    );
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(
        app.app().engine().develop_settings(photo)?.tone.brilliance,
        0.0
    );
    Ok(())
}

#[test]
fn reopening_a_restored_raw_retries_a_failed_decode() -> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = photo_testkit::write_dng(dir.path(), "repair.dng", 240, 160);
    let saved = std::fs::read(&raw)?;
    let studio = Studio::new();
    let mut app = studio.app_with(vec![raw.clone()]);
    settle(&mut app)?;
    std::fs::write(&raw, b"incomplete")?;
    drop_on_window(&mut app, &[&raw])?;
    settle(&mut app)?;
    assert!(matches!(
        app.app().engine().develop().unwrap().load_state(),
        DevelopLoad::Failed(_)
    ));
    std::fs::write(&raw, saved)?;
    let opened = app.app_mut().open_path(&raw, Duration::from_secs(10))?;
    assert!(!opened.imported);
    settle(&mut app)?;
    check_develop(&app, "repair.dng")?;
    assert_eq!(
        app.app().engine().develop().unwrap().output_size(),
        Some((240, 160))
    );
    Ok(())
}
