//! The detail under the loupe is a region of the final picture. It must
//! follow pans, photo switches and edits without opening a Develop session.

use std::sync::Arc;

use photo_core::develop::CropRect;
use photo_core::geom::Rect;
use photo_core::meta::PhotoId;
use photo_engine::{LoupeDetail, StillSettings, Target};
use photo_testkit::TempLibrary;

use crate::common::Studio;

fn check_region(studio: &mut Studio, photo: PhotoId, rect: Rect) {
    let engine = &mut studio.engine;
    let LoupeDetail::Ready(image) = engine.loupe_detail(photo, rect) else {
        panic!("no detail for {photo} at {rect:?} after idle");
    };
    let full = engine
        .render_photo_rgba8(photo, StillSettings::Current, None)
        .unwrap();
    assert_eq!(
        engine.displayed_size(photo),
        Some((full.width, full.height))
    );
    assert_eq!(
        (image.width, image.height),
        (rect.width() as u32, rect.height() as u32)
    );
    for y in 0..image.height {
        for x in 0..image.width {
            let pixel = full.pixel(x + rect.x0 as u32, y + rect.y0 as u32);
            let detail = image.pixel(x, y);
            assert!(
                pixel.iter().zip(detail).all(|(a, b)| a.abs_diff(b) <= 1),
                "at ({x},{y}) in {rect:?} on {photo}: {detail:?} vs {pixel:?}"
            );
        }
    }
    assert!(matches!(engine.loupe_detail(photo, rect),
        LoupeDetail::Ready(again) if Arc::ptr_eq(&image, &again)));
    assert!(engine.is_idle());
    assert!(engine.develop().is_none());
}

#[test]
fn only_the_latest_view_arrives_and_its_pixels_match_the_edited_file() {
    let library = TempLibrary::new();
    let mut studio = Studio::new();
    studio.import_library(&library);
    let raw = studio.id("harbour.dng");
    let other = studio.id("lake.png");
    let first = Rect::new(1.0, 2.0, 32.0, 36.0);
    let last = Rect::new(7.0, 5.0, 34.0, 39.0);
    for (photo, rect) in [(raw, first), (other, last), (raw, first), (raw, last)] {
        assert!(matches!(
            studio.engine.loupe_detail(photo, rect),
            LoupeDetail::Pending
        ));
    }
    studio.settle();
    check_region(&mut studio, raw, last);

    studio.engine.open_develop(raw).unwrap();
    let mut settings = studio.engine.develop().unwrap().settings().clone();
    settings.crop.rect = Some(CropRect {
        cx: 0.42,
        cy: 0.5,
        width: 0.75,
        height: 0.6,
    });
    settings.crop.angle = 5.0;
    studio.engine.apply_settings(settings).unwrap();
    studio.engine.close_develop();
    studio
        .engine
        .rotate_right(Target::Photos(vec![raw]))
        .unwrap();
    assert!(matches!(
        studio.engine.loupe_detail(raw, last),
        LoupeDetail::Pending
    ));
    studio.settle();
    check_region(&mut studio, raw, last);

    assert!(matches!(
        studio.engine.loupe_detail(other, last),
        LoupeDetail::Pending
    ));
    studio.settle();
    check_region(&mut studio, other, last);
    studio.engine.clear_loupe();
    assert!(matches!(
        studio.engine.loupe_detail(other, last),
        LoupeDetail::Pending
    ));
    studio.engine.clear_loupe();
    studio.settle();
    assert!(matches!(
        studio.engine.loupe_detail(other, last),
        LoupeDetail::Pending
    ));
    studio.settle();
    check_region(&mut studio, other, last);
}

#[test]
fn offline_a_cached_preview_is_never_presented_as_full_detail() {
    let dir = tempfile::tempdir().unwrap();
    let path = photo_testkit::write_png8(dir.path(), "detail.png", 2800, 300);
    let mut studio = Studio::new();
    studio.import(vec![path.clone()]);
    let photo = studio.ids()[0];
    studio.engine.standard_preview(photo);
    studio.settle();
    let original = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let mut studio = studio.reopen();
    let rect = Rect::new(2600.0, 28.0, 2780.0, 80.0);
    studio.engine.standard_preview(photo);
    studio.engine.loupe_detail(photo, rect);
    studio.settle();
    assert!(studio.engine.standard_preview(photo).ready().is_some());
    assert!(matches!(
        studio.engine.loupe_detail(photo, rect),
        LoupeDetail::Failed(_)
    ));
    let pan = Rect::new(2100.0, 28.0, 2280.0, 80.0);
    assert!(matches!(
        studio.engine.loupe_detail(photo, pan),
        LoupeDetail::Failed(_)
    ));
    assert!(
        studio.engine.is_idle(),
        "do not retry an offline file on each pan"
    );
    std::fs::write(&path, &original).unwrap();
    studio.engine.clear_loupe();
    studio.engine.loupe_detail(photo, rect);
    studio.settle();
    check_region(&mut studio, photo, rect);
    assert_eq!(std::fs::read(&path).unwrap(), original);
}
