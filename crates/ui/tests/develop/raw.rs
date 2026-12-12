//! Camera RAW work through the same controls as the desktop application.

use egui::{Key, Modifiers, Role};
use photo_core::geom::Point;
use photo_ui::CanvasZoom;

use crate::{
    Studio, TestResult, develop, frame_image, history, open_panel, scene_files, session, settings,
    settle, slider,
};

#[test]
fn raw_brilliance_is_one_independent_saved_edit_that_survives_auto_tone() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.dng")?;
    for (name, value) in [
        ("Exposure", 0.35),
        ("Shadows", 37.0),
        ("Contrast", 12.0),
        ("Clarity", -7.0),
    ] {
        app.set_value(Role::Slider, name, value)?;
    }
    settle(&mut app)?;
    let start = settings(&app);
    let count = history(&app).len();
    let original = frame_image(&app);
    assert_eq!(slider(&app, "Brilliance")?.value, Some(0.0));
    crate::drag_slider(&mut app, "Brilliance", 65.0)?;
    settle(&mut app)?;
    let edited = settings(&app);
    let value = edited.tone.brilliance;
    assert!((value - 65.0).abs() < 2.0, "{value}");
    let mut expected = start.clone();
    expected.tone.brilliance = value;
    assert_eq!(edited, expected);
    assert_eq!(history(&app).len(), count + 1);
    let after = frame_image(&app);
    assert!(after.pixels != original.pixels);
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), start);
    assert!(frame_image(&app).pixels == original.pixels);
    app.press_key(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), edited);
    assert!(frame_image(&app).pixels == after.pixels);
    drop(app);
    let mut reopened = studio.app();
    develop(&mut reopened, "scene.dng")?;
    assert_eq!(settings(&reopened), edited);
    assert!(frame_image(&reopened).pixels == after.pixels);
    reopened.click(Role::Button, "Auto Tone")?;
    settle(&mut reopened)?;
    assert_eq!(settings(&reopened).tone.brilliance, value);
    Ok(())
}

#[test]
fn auto_denoise_is_an_editable_pair_of_strengths_in_one_step() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.dng")?;
    app.set_value(Role::Slider, "Exposure", -0.65)?;
    open_panel(&mut app, "Detail")?;
    for (name, value) in [
        ("Noise Luminance Detail", 68.0),
        ("Noise Luminance Contrast", 23.0),
        ("Noise Color Detail", 44.0),
        ("Noise Color Smoothness", 63.0),
        ("Sharpening Amount", 39.0),
        ("Noise Luminance", 93.0),
        ("Noise Color", 97.0),
    ] {
        app.set_value(Role::Slider, name, value)?;
    }
    settle(&mut app)?;
    let before = settings(&app);
    let steps = history(&app).len();
    app.click(Role::Button, "Inspect detail at 1:1")?;
    settle(&mut app)?;
    assert_eq!(app.app().develop_zoom(), CanvasZoom::OneToOne);
    let pixels = frame_image(&app);
    app.click(Role::Button, "Auto Denoise")?;
    settle(&mut app)?;
    let after = settings(&app);
    let noise = after.detail.noise_reduction;
    assert_ne!(noise.luminance, 93.0);
    assert_ne!(noise.color, 97.0);
    let mut expected = before.clone();
    expected.detail.noise_reduction.luminance = noise.luminance;
    expected.detail.noise_reduction.color = noise.color;
    assert_eq!(after, expected, "only the two amounts change");
    assert_eq!(
        slider(&app, "Noise Color")?.value,
        Some(f64::from(noise.color))
    );
    assert_eq!(
        slider(&app, "Noise Luminance")?.value,
        Some(f64::from(noise.luminance))
    );
    assert_eq!(history(&app).len(), steps + 1);
    assert!(frame_image(&app).pixels != pixels.pixels);
    app.click(Role::Button, "Auto Denoise")?;
    settle(&mut app)?;
    assert_eq!(history(&app).len(), steps + 1, "measuring again is stable");
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), before);
    assert!(frame_image(&app).pixels == pixels.pixels);
    app.press_key(Key::Z, Modifiers::COMMAND | Modifiers::SHIFT)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), after);
    app.set_value(Role::Slider, "Noise Luminance", 41.0)?;
    settle(&mut app)?;
    let stored = settings(&app);
    assert_eq!(stored.detail.noise_reduction.luminance, 41.0);
    assert_eq!(stored.detail.noise_reduction.color, noise.color);
    drop(app);
    let mut reopened = studio.app();
    develop(&mut reopened, "scene.dng")?;
    assert_eq!(settings(&reopened), stored);
    Ok(())
}

/// Coordinates on the source that a known correction would put in a
/// perfectly straight line, a little below the top of the frame.
fn line(amount: f32) -> [Point; 3] {
    let mut target = photo_core::develop::DevelopSettings::default();
    target.lens.distortion = amount;
    let geometry = photo_engine::Geometry::from_settings(1200, 800, &target);
    [160.0, 600.0, 1040.0].map(|x| {
        let point = geometry.out_to_src(Point::new(x, 130.0));
        Point::new(point.x / 1200.0, point.y / 800.0)
    })
}

#[test]
fn camera_estimate_cannot_change_a_raw_without_a_supported_measurement() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.dng")?;
    let original = settings(&app);
    let count = history(&app).len();
    open_panel(&mut app, "Lens Corrections")?;
    let estimate = "Use camera distortion estimate";
    assert!(app.control(Role::Button, estimate)?.disabled);
    assert!(!app.control(Role::Slider, "Lens Distortion")?.disabled);
    app.click(Role::Button, "Guide distortion")?;
    settle(&mut app)?;
    assert!(app.control(Role::Button, estimate)?.disabled);
    assert!(!app.control(Role::Slider, "Guide Distortion")?.disabled);
    app.press_key(Key::Escape, Modifiers::NONE)?;
    settle(&mut app)?;
    assert_eq!(history(&app).len(), count);
    assert_eq!(settings(&app), original);
    Ok(())
}

#[test]
fn fit_a_bowed_edge_then_remove_empty_borders_in_one_undoable_step() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with_at(files, 2.0);
    develop(&mut app, "scene.dng")?;
    open_panel(&mut app, "Lens Corrections")?;
    app.set_value(Role::Slider, "Lens Vignetting", 12.0)?;
    settle(&mut app)?;
    let original = settings(&app);
    let count = history(&app).len();
    app.click(Role::Button, "Guide distortion")?;
    settle(&mut app)?;
    assert!(app.control(Role::Button, "Fit line")?.disabled);
    let points = line(60.0);
    for point in points {
        let position = app.app().canvas_position(point).ok_or("on the canvas")?;
        app.click_at(position)?;
    }
    app.click(Role::Button, "Fit line")?;
    settle(&mut app)?;
    let draft = settings(&app);
    assert!(
        (draft.lens.distortion - 60.0).abs() <= 1.0,
        "{:?}",
        draft.lens
    );
    assert_eq!(draft.lens.vignetting, 12.0);
    let [left, middle, right] = points.map(|point| app.app().canvas_position(point).unwrap());
    assert!((left.y - middle.y).abs() < 0.5 && (right.y - middle.y).abs() < 0.5);
    assert_eq!(history(&app).len(), count);
    assert!(session(&app).is_editing());
    let message = "Trim edges to remove stretched borders.";
    assert!(crate::shows(&app, message));
    app.click(Role::Button, "Trim edges")?;
    settle(&mut app)?;
    let trimmed = settings(&app);
    let rect = trimmed.crop.rect.ok_or("trimmed")?;
    assert!(rect.width < 1.0 && rect.width > 0.7 && (rect.width - rect.height).abs() < 0.0001);
    assert!(app.control(Role::Button, "Trim edges")?.disabled);
    assert!(!crate::shows(&app, message));
    app.click(Role::Button, "Done")?;
    settle(&mut app)?;
    assert_eq!(history(&app).len(), count + 1);
    assert_eq!(settings(&app), trimmed);
    assert!(app.app().tool().is_none());
    app.press_key(Key::Z, Modifiers::COMMAND)?;
    settle(&mut app)?;
    assert_eq!(settings(&app), original);
    Ok(())
}

#[test]
fn quitting_with_a_guided_adjustment_waiting_saves_the_last_displayed_value_once() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.dng")?;
    let count = history(&app).len();
    app.click(Role::Button, "Guided Distortion")?;
    settle(&mut app)?;
    app.app_mut().hold_results(true);
    app.set_value(Role::Slider, "Guide Distortion", 30.0)?;
    app.set_value(Role::Slider, "Guide Distortion", 60.0)?;
    assert_eq!(slider(&app, "Guide Distortion")?.value, Some(60.0));
    assert_eq!(
        session(&app).settings().lens.distortion,
        30.0,
        "the last value is queued"
    );
    drop(app);
    let mut reopened = studio.app();
    develop(&mut reopened, "scene.dng")?;
    assert_eq!(settings(&reopened).lens.distortion, 60.0);
    assert_eq!(history(&reopened).len(), count + 1);
    Ok(())
}

#[test]
fn unreliable_lens_guides_are_refused_and_escape_discards_a_refit() -> TestResult {
    let (_dir, files) = scene_files();
    let studio = Studio::new();
    let mut app = studio.app_with(files);
    develop(&mut app, "scene.dng")?;
    let before = settings(&app);
    let count = history(&app).len();
    app.click(Role::Button, "Guided Distortion")?;
    settle(&mut app)?;
    for x in [0.12, 0.5, 0.88] {
        let position = app.app().canvas_position(Point::new(x, 0.5)).unwrap();
        app.click_at(position)?;
    }
    assert!(app.control(Role::Button, "Fit line")?.disabled);
    assert_eq!(settings(&app), before);
    app.click(Role::Button, "Clear points")?;
    let mut points = line(-45.0);
    let target = points[1];
    points[1].y += 0.01;
    for point in points {
        app.click_at(app.app().canvas_position(point).unwrap())?;
    }
    let from = app.app().canvas_position(points[1]).unwrap();
    let to = app.app().canvas_position(target).unwrap();
    app.drag(from, to)?;
    app.click(Role::Button, "Fit line")?;
    settle(&mut app)?;
    assert!((settings(&app).lens.distortion + 45.0).abs() <= 1.0);
    app.press_key(Key::Escape, Modifiers::NONE)?;
    settle(&mut app)?;
    assert!(app.app().tool().is_none());
    assert_eq!(settings(&app), before);
    assert_eq!(history(&app).len(), count);
    Ok(())
}
