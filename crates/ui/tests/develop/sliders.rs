//! The sliders as photographers expect them: a drag edits with draft
//! renders and commits one step on release; a double-click on the label or
//! the track resets; arrow keys nudge the focused slider; a number can be
//! typed. White balance starts at, and resets to, the camera's.

mod gestures;

use egui::{Key, Modifiers, Role, pos2};
use photo_core::develop::WbPreset;
use photo_engine::Quality;

use crate::{
    Studio, TestResult, develop, frame_luma, history, open_panel, scene_files, session, settings,
    settle, slider, track_x,
};

#[test]
fn a_drag_renders_drafts_brightens_the_frame_and_commits_one_step_that_undo_takes_back()
-> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut harness = studio.app_with(files);
    develop(&mut harness, "scene.png")?;
    let before = frame_luma(&harness);
    let steps = history(&harness).len();
    let control = slider(&harness, "Exposure")?;
    let y = control.rect.center().y;
    let start = pos2(track_x(&control, 0.0), y);
    harness.pointer_down(start)?;
    for value in [0.2, 0.4, 0.6, 0.8] {
        harness.pointer_move(pos2(track_x(&control, value), y))?;
    }
    // Let the newest draft arrive while the slider is still held.
    settle(&mut harness)?;
    let held = session(&harness);
    assert!(held.is_editing(), "nothing committed while held");
    let draft = held.frame().ok_or("a frame")?;
    assert_eq!(draft.quality(), Quality::Draft);
    assert_eq!(
        draft.version(),
        held.version(),
        "the draft of the newest value"
    );
    assert_eq!(history(&harness).len(), steps, "no step yet");
    assert!(harness.app().canvas_shows().current, "the canvas shows it");

    harness.pointer_up(pos2(track_x(&control, 0.8), y))?;
    settle(&mut harness)?;
    let exposure = settings(&harness).tone.exposure;
    assert!((exposure - 0.8).abs() < 0.03, "{exposure}");
    let after = frame_luma(&harness);
    assert!(after > before + 10.0, "{before} -> {after}");
    let frame = session(&harness).frame().ok_or("a frame")?;
    assert_eq!(frame.quality(), Quality::Full, "a full render once let go");
    let labels = history(&harness);
    assert_eq!(labels.len(), steps + 1, "one step for the drag: {labels:?}");
    assert!(
        labels
            .last()
            .is_some_and(|label| label.starts_with("Exposure +0."))
    );
    assert_eq!(
        harness.count(
            Role::TreeItem,
            &format!("History {}: {}", steps + 1, labels[steps])
        ),
        1
    );

    harness.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut harness)?;
    assert_eq!(settings(&harness).tone.exposure, 0.0);
    assert_eq!(history(&harness).len(), steps);
    assert!(
        (frame_luma(&harness) - before).abs() < 0.5,
        "the frame is as it was"
    );
    Ok(())
}

#[test]
fn a_double_click_on_the_label_or_the_track_resets_the_slider() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut harness = studio.app_with(files);
    develop(&mut harness, "scene.png")?;
    harness.set_value(Role::Slider, "Contrast", 40.0)?;
    settle(&mut harness)?;
    assert_eq!(settings(&harness).tone.contrast, 40.0);
    let track = slider(&harness, "Contrast")?.rect;
    harness.double_click_at(pos2(track.left() - 40.0, track.center().y))?;
    settle(&mut harness)?;
    assert_eq!(settings(&harness).tone.contrast, 0.0, "the label resets");

    harness.set_value(Role::Slider, "Contrast", -25.0)?;
    settle(&mut harness)?;
    let steps = history(&harness).len();
    harness.double_click_at(pos2(track.left() + 20.0, track.center().y))?;
    settle(&mut harness)?;
    assert_eq!(settings(&harness).tone.contrast, 0.0, "the track resets");
    assert_eq!(slider(&harness, "Contrast")?.value, Some(0.0));
    assert_eq!(history(&harness).len(), steps + 1, "one step for the reset");
    harness.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut harness)?;
    assert_eq!(settings(&harness).tone.contrast, -25.0);
    Ok(())
}

#[test]
fn one_undo_after_a_temperature_track_reset_restores_the_custom_balance() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.dng")?;
    let original = settings(&app);
    app.set_value(Role::Slider, "Temp", 5600.0)?;
    settle(&mut app)?;
    let manual = settings(&app);
    assert_eq!(manual.white_balance.preset, WbPreset::Custom);
    assert_eq!(manual.white_balance.temp, 5600.0);
    let before = history(&app);

    // The centre of this logarithmic track is 10000 K. That first click
    // must never enter the catalog as a separate temperature change.
    app.double_click(Role::Slider, "Temp")?;
    settle(&mut app)?;
    assert_eq!(settings(&app), original);
    assert_eq!(history(&app).len(), before.len() + 1, "{:?}", history(&app));
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), manual);
    assert_eq!(history(&app), before);
    app.press_key(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), original);
    Ok(())
}

#[test]
fn resetting_an_already_neutral_track_keeps_the_previous_undo_and_full_quality() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.png")?;
    let original = settings(&app);
    app.set_value(Role::Slider, "Brilliance", 36.0)?;
    settle(&mut app)?;
    let before = history(&app);
    let track = slider(&app, "Shadows")?.rect;
    app.double_click_at(pos2(track.left() + 24.0, track.center().y))?;
    app.advance(0.6);
    settle(&mut app)?;
    assert_eq!(settings(&app).tone.shadows, 0.0);
    assert_eq!(history(&app), before);
    let session = session(&app);
    let frame = session.frame().ok_or("restored image")?;
    assert_eq!(frame.version(), session.version());
    assert_eq!(frame.quality(), Quality::Full);
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), original);
    Ok(())
}

#[test]
fn a_single_click_and_the_next_adjustment_are_distinct_undo_steps() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.png")?;
    let original = settings(&app);
    let n = history(&app).len();
    let bar = slider(&app, "Contrast")?;
    let pos = pos2(track_x(&bar, -65.0), bar.rect.center().y);
    app.click_at(pos)?;
    let first = settings(&app);
    assert!(first.tone.contrast < -60.0);
    app.set_value(Role::Slider, "Brilliance", 15.0)?;
    settle(&mut app)?;
    assert_eq!(history(&app).len(), n + 2);
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), first);
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), original);

    // A single click with no following gesture also finishes by itself.
    app.click_at(pos)?;
    app.advance(0.6);
    settle(&mut app)?;
    assert_eq!(settings(&app), first);
    assert_eq!(history(&app).len(), n + 1);
    assert!(!session(&app).is_editing());
    assert_eq!(
        session(&app).frame().ok_or("full frame")?.quality(),
        Quality::Full
    );
    Ok(())
}

#[test]
fn a_single_click_survives_immediate_undo_switch_and_quit() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.png")?;
    let original = settings(&app);
    let bar = slider(&app, "Brilliance")?;
    let pos = pos2(track_x(&bar, 42.0), bar.rect.center().y);
    app.click_at(pos)?;
    let first = settings(&app);
    assert!(first.tone.brilliance > 38.0);
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), original);
    app.click_at(pos)?;
    app.press_key(Key::G, Modifiers::NONE)?;
    develop(&mut app, "scene.dng")?;
    app.advance(0.6);
    assert_eq!(settings(&app).tone.brilliance, 0.0);
    assert!(history(&app).is_empty());
    app.press_key(Key::G, Modifiers::NONE)?;
    develop(&mut app, "scene.png")?;
    assert_eq!(settings(&app), first);
    assert_eq!(history(&app).len(), 1);

    let bar = slider(&app, "Blacks")?;
    app.click_at(pos2(track_x(&bar, -38.0), bar.rect.center().y))?;
    let last = settings(&app);
    assert!(last.tone.blacks < -32.0);
    drop(app);
    let mut reopened = studio.app();
    develop(&mut reopened, "scene.png")?;
    assert_eq!(settings(&reopened), last);
    assert_eq!(history(&reopened).len(), 2);
    Ok(())
}

#[test]
fn resetting_a_detail_lens_or_compact_slider_also_makes_one_step() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.dng")?;
    for (panel, name, manual, default) in [
        ("Detail", "Noise Color", 41.0, 25.0),
        ("Lens Corrections", "Lens Distortion", 17.0, 0.0),
        ("Color Grading", "Shadows Luminance", 38.0, 0.0),
    ] {
        open_panel(&mut app, panel)?;
        app.set_value(Role::Slider, name, manual)?;
        settle(&mut app)?;
        let before = settings(&app);
        let count = history(&app).len();
        let track = slider(&app, name)?.rect;
        app.double_click_at(pos2(track.left() + 9.0, track.center().y))?;
        settle(&mut app)?;
        assert_eq!(slider(&app, name)?.value, Some(default), "{name}");
        assert_eq!(history(&app).len(), count + 1, "{name}");
        app.press_key(Key::Z, Modifiers::COMMAND)?;
        settle(&mut app)?;
        assert_eq!(settings(&app), before, "{name}");
    }
    Ok(())
}

#[test]
fn the_first_click_can_hit_the_default_and_the_third_cannot_undo_the_reset() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.png")?;
    app.set_value(Role::Slider, "Brilliance", 39.0)?;
    settle(&mut app)?;
    let count = history(&app).len();
    let center = slider(&app, "Brilliance")?.rect.center();
    app.double_click_at(center)?;
    assert_eq!(history(&app).len(), count + 1, "a complete gesture");
    app.pointer_down(center)?;
    app.pointer_up(center)?;
    app.advance(0.6);
    settle(&mut app)?;
    assert_eq!(settings(&app).tone.brilliance, 0.0);
    assert_eq!(history(&app).len(), count + 1);
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(settings(&app).tone.brilliance, 39.0);
    Ok(())
}

#[test]
fn an_immediate_drag_from_a_clicked_value_starts_a_second_edit() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.png")?;
    let bar = slider(&app, "Whites")?;
    let from = pos2(track_x(&bar, 37.0), bar.rect.center().y);
    let to = pos2(track_x(&bar, -45.0), from.y);
    app.click_at(from)?;
    let first = settings(&app);
    assert!(first.tone.whites > 33.0);
    app.pointer_down(from)?;
    app.pointer_move(pos2(from.x - 2.0, from.y))?;
    app.pointer_move(to)?;
    app.pointer_up(to)?;
    settle(&mut app)?;
    assert!(settings(&app).tone.whites < -41.0);
    assert_eq!(history(&app).len(), 2);
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), first);
    Ok(())
}

#[test]
fn dragging_back_to_the_start_does_not_leave_a_draft_render() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.png")?;
    let bar = slider(&app, "Exposure")?;
    let pos = bar.rect.center();
    app.pointer_down(pos)?;
    app.pointer_move(pos2(track_x(&bar, 1.0), pos.y))?;
    settle(&mut app)?;
    assert!(settings(&app).tone.exposure > 0.5);
    app.pointer_move(pos)?;
    app.pointer_up(pos)?;
    settle(&mut app)?;
    assert_eq!(settings(&app).tone.exposure, 0.0);
    assert!(history(&app).is_empty());
    let session = session(&app);
    let frame = session.frame().ok_or("restored image")?;
    assert_eq!(frame.version(), session.version());
    assert_eq!(frame.quality(), Quality::Full);
    Ok(())
}

#[test]
fn arrow_keys_nudge_the_focused_slider_by_its_step_and_shift_by_ten() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut harness = studio.app_with(files);
    develop(&mut harness, "scene.png")?;
    let photo = session(&harness).photo();
    harness.focus(Role::Slider, "Contrast")?;
    harness.press_key(Key::ArrowRight, Modifiers::NONE)?;
    harness.press_key(Key::ArrowRight, Modifiers::SHIFT)?;
    settle(&mut harness)?;
    assert_eq!(settings(&harness).tone.contrast, 11.0);
    harness.focus(Role::Slider, "Exposure")?;
    harness.press_key(Key::ArrowLeft, Modifiers::NONE)?;
    settle(&mut harness)?;
    assert_eq!(settings(&harness).tone.exposure, -0.01);
    assert_eq!(
        session(&harness).photo(),
        photo,
        "the arrows stayed with the slider"
    );
    Ok(())
}

#[test]
fn temp_and_tint_show_the_cameras_balance_and_a_double_click_goes_back_to_it() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut harness = studio.app_with(files);
    develop(&mut harness, "scene.dng")?;
    let (kelvin, tint) = session(&harness)
        .as_shot_white_balance()
        .ok_or("the camera's balance")?;
    let temp = slider(&harness, "Temp")?;
    assert!(
        (temp.value.unwrap_or(0.0) as f32 - kelvin).abs() < 1.0,
        "{:?} vs {kelvin}",
        temp.value
    );
    assert_eq!(
        (temp.min, temp.max),
        (Some(2000.0), Some(50_000.0)),
        "kelvin"
    );
    assert!((slider(&harness, "Tint")?.value.unwrap_or(0.0) as f32 - tint).abs() < 1.0);

    let handle = harness.control(Role::Slider, "Temp")?.rect;
    let from = pos2(
        handle.left() + 3.5 + (handle.width() - 7.0) * log_position(kelvin),
        handle.center().y,
    );
    harness.drag(from, from + egui::vec2(40.0, 0.0))?;
    settle(&mut harness)?;
    let balance = settings(&harness).white_balance;
    assert_eq!(balance.preset, WbPreset::Custom);
    assert!(balance.temp > kelvin + 100.0, "warmer: {}", balance.temp);

    harness.double_click_at(pos2(handle.left() - 40.0, handle.center().y))?;
    settle(&mut harness)?;
    assert_eq!(
        settings(&harness).white_balance.preset,
        WbPreset::AsShot,
        "back to the camera's"
    );
    Ok(())
}

/// Where kelvin sits along the logarithmic Temp track, 0 to 1.
fn log_position(kelvin: f32) -> f32 {
    (kelvin / 2000.0).ln() / (50_000.0_f32 / 2000.0).ln()
}
