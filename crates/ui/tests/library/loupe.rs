//! A focus check needs the photo's individual pixels, even in the Library.
//! Every pair of stripes averages to the same grey in a 2048-wide preview.

use egui::{Key, Modifiers, Role, pos2};
use image::{Rgb, RgbImage};
use photo_ui::Zoom;
use photo_ui::harness::RenderError;

use crate::{Studio, TestResult, settle};

#[test]
fn a_click_or_drag_in_the_navigator_places_the_loupe_over_that_detail() -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = photo_testkit::write_png8(dir.path(), "a.png", 3600, 480);
    let next = photo_testkit::write_png8(dir.path(), "b.png", 2600, 360);
    let studio = Studio::new();
    let mut harness = studio.app_with(vec![path, next]);
    settle(&mut harness)?;
    harness.press_key(Key::E, Modifiers::NONE)?;
    settle(&mut harness)?;
    let nav = harness.control(Role::Button, "Position loupe")?.rect;
    let at = |x| pos2(nav.left() + nav.width() * x, nav.center().y);
    harness.click_at(at(0.25))?;
    settle(&mut harness)?;
    assert_eq!(harness.app().zoom(), Zoom::OneToOne);
    let shown = harness.app().loupe_region().unwrap();
    assert!((shown.center().x - 0.25).abs() < 0.01, "{shown:?}");
    harness.drag(at(0.25), at(0.75))?;
    settle(&mut harness)?;
    let shown = harness.app().loupe_region().unwrap();
    assert!((shown.center().x - 0.75).abs() < 0.01, "{shown:?}");
    let first = harness.app().engine().active_photo();
    harness.press_key(Key::P, Modifiers::SHIFT)?;
    settle(&mut harness)?;
    assert_ne!(first, harness.app().engine().active_photo());
    let next = harness.app().loupe_region().unwrap();
    assert!((next.center().x - shown.center().x).abs() < 0.001);
    assert!((next.width() / shown.width() - 3600.0 / 2600.0).abs() < 0.01);
    harness.press_key(Key::Space, Modifiers::NONE)?;
    assert_eq!(harness.app().zoom(), Zoom::Fit);
    Ok(())
}

#[test]
fn fit_and_fill_follow_a_replacement_with_a_different_aspect_ratio() -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = photo_testkit::write_png8(dir.path(), "focus.png", 240, 120);
    let studio = Studio::new();
    crate::import(&mut studio.options.open_engine()?, vec![path.clone()]);
    // The catalog still describes a landscape. The new pixels are portrait.
    RgbImage::from_pixel(120, 240, Rgb([30, 200, 20])).save(&path)?;
    let mut h = studio.app();
    settle(&mut h)?;
    crate::click_cell(&mut h, "focus.png", Modifiers::NONE)?;
    h.press_key(Key::E, Modifiers::NONE)?;
    settle(&mut h)?;
    assert_eq!(h.app().zoom(), Zoom::Fit);
    if h.can_render() {
        let frame = h.render()?;
        assert!(frame.get_pixel(780, 160).0[1] > 120, "top of a portrait");
        assert!(frame.get_pixel(435, 440).0[1] < 100, "margin on the left");
    }
    h.click(Role::Button, "Fill")?;
    settle(&mut h)?;
    let visible = h.app().loupe_region().unwrap();
    assert!(
        visible.width() > 0.99 && visible.height() < 0.5,
        "{visible:?}"
    );
    Ok(())
}

#[test]
fn one_to_one_resolves_each_output_pixel_even_on_a_dense_display() -> TestResult {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("detail.png");
    RgbImage::from_fn(
        4096,
        320,
        |x, _| Rgb([if x % 2 == 0 { 30 } else { 225 }; 3]),
    )
    .save(&path)?;
    for scale in [1, 2] {
        let studio = Studio::new();
        let mut harness = studio.app_with_at(vec![path.clone()], scale as f32);
        settle(&mut harness)?;
        harness.press_key(Key::E, Modifiers::NONE)?;
        settle(&mut harness)?;
        harness.app_mut().hold_results(true);
        harness.press_key(Key::Z, Modifiers::NONE)?;
        let preview_region = harness
            .app()
            .loupe_region()
            .expect("4096 pixels exceed the view");
        let preview = match harness.render() {
            Ok(image) => image,
            Err(RenderError::NoAdapter(reason)) => {
                eprintln!("No GPU for the pixel check: {reason}");
                return Ok(());
            }
            Err(other) => return Err(other.into()),
        };
        let level = |x| preview.get_pixel(x, 420 * scale).0[0];
        assert!(
            level(800 * scale).abs_diff(level(800 * scale + 1)) < 15,
            "the reduced preview alone cannot resolve one-pixel stripes"
        );
        harness.app_mut().hold_results(false);
        settle(&mut harness)?;
        assert_eq!(
            harness.app().loupe_region(),
            Some(preview_region),
            "the preview-to-detail swap must not move the photo"
        );
        assert_eq!(harness.app().zoom(), Zoom::OneToOne);
        assert!(harness.app().engine().develop().is_none());
        for drag in [false, true] {
            if drag {
                harness.drag(pos2(810.0, 410.0), pos2(677.0, 410.0))?;
                settle(&mut harness)?;
            }
            let frame = harness.render()?;
            let shown = harness.app().loupe_region().unwrap();
            let movement = (shown.center().x - preview_region.center().x) * 4096.0;
            let expected = if drag { 133.0 * scale as f32 } else { 0.0 };
            assert!(
                (movement - expected).abs() <= 1.0,
                "{movement} vs {expected}"
            );
            for x in 760 * scale..840 * scale {
                let level = |x| frame.get_pixel(x, 420 * scale).0[0];
                assert!(
                    level(x).abs_diff(level(x + 1)) > 140,
                    "lost a stripe at {x} on a {scale}x screen after drag={drag}"
                );
            }
        }
    }
    Ok(())
}
