//! egui counts the distance between releases. The second press can be
//! further away, and the release can even slip outside the original row.

use egui::{Key, Modifiers, Role, pos2, vec2};
use photo_engine::Quality;

use crate::{
    Studio, TestResult, develop, history, open_panel, scene_files, session, settings, settle,
    slider,
};

fn reset_temperature(at_edge: bool) -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.dng")?;
    let original = settings(&app);
    app.set_value(Role::Slider, "Temp", 5600.0)?;
    settle(&mut app)?;
    let manual = settings(&app);
    let steps = history(&app);
    let track = slider(&app, "Temp")?.rect;
    let center = track.center();
    let (first, press, release) = if at_edge {
        let first = pos2(center.x, track.top() + 1.0);
        (first, first, first - vec2(0.0, 2.0))
    } else {
        (center, center + vec2(7.0, 0.0), center + vec2(4.0, 0.0))
    };
    app.click_at(first)?;
    assert_eq!(settings(&app).white_balance.temp, 10000.0);
    app.pointer_down(press)?;
    app.pointer_move(release)?;
    app.pointer_up(release)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), original, "the widget recognized the reset");
    assert_eq!(history(&app).len(), steps.len() + 1, "{:?}", history(&app));
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), manual);
    assert_eq!(history(&app), steps);
    app.press_key(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), original);
    Ok(())
}

#[test]
fn a_small_slip_outside_the_track_is_still_one_reset() -> TestResult {
    reset_temperature(true)
}

#[test]
fn the_second_press_can_be_farther_from_the_first_click_than_the_release() -> TestResult {
    reset_temperature(false)
}

#[test]
fn landing_at_default_during_the_second_press_commits_the_compact_slider_reset() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.png")?;
    open_panel(&mut app, "Color Grading")?;
    let name = "Global Luminance";
    app.set_value(Role::Slider, name, 80.0)?;
    settle(&mut app)?;
    let before = settings(&app);
    let steps = history(&app);
    let center = slider(&app, name)?.rect.center();
    let first = center + vec2(2.0, 0.0);
    app.click_at(first)?;
    let intermediate = slider(&app, name)?.value.unwrap();
    assert!(intermediate > 0.0 && intermediate < 10.0, "{intermediate}");
    app.pointer_down(first)?;
    app.pointer_move(center)?;
    app.pointer_up(center)?;
    app.advance(0.6);
    settle(&mut app)?;
    assert_eq!(slider(&app, name)?.value, Some(0.0));
    assert!(!session(&app).is_editing(), "{:?}", history(&app));
    assert_eq!(session(&app).frame().unwrap().quality(), Quality::Full);
    assert_eq!(history(&app).len(), steps.len() + 1);
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), before);
    assert_eq!(history(&app), steps);
    Ok(())
}

#[test]
fn distinct_clicks_on_one_track_are_distinct_steps() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.png")?;
    let start = settings(&app);
    let center = slider(&app, "Blacks")?.rect.center();
    app.click_at(center - vec2(20.0, 0.0))?;
    let first = settings(&app);
    assert!(first.tone.blacks < -18.0);
    let second = center + vec2(22.0, 0.0);
    app.pointer_down(second)?;
    app.pointer_up(second)?;
    app.advance(0.6);
    settle(&mut app)?;
    assert!(settings(&app).tone.blacks > 20.0);
    assert_eq!(history(&app).len(), 2);
    for previous in [first, start] {
        app.press_key(Key::Z, Modifiers::COMMAND)?;
        settle(&mut app)?;
        assert_eq!(settings(&app), previous);
    }
    Ok(())
}
