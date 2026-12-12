//! Metadata may suggest Distortion but must never change the starting
//! picture. An ordinary RAW without measurements has no suggestion.

use photo_core::colorimetry::WORKING_SPACE;
use photo_core::develop::DevelopSettings;
use photo_core::image::{CameraColor, SourceColor, SourceImage};
use photo_develop::{Source, geometry};
use photo_testkit::dng_camera;

#[test]
fn camera_estimate_is_per_source_and_never_changes_default_geometry() {
    let camera = dng_camera();
    let color = SourceColor::Camera(CameraColor {
        xyz_to_camera: camera.xyz_to_camera,
        as_shot_gains: camera.as_shot_gains(),
        applied_gains: [1.0; 3],
        baseline_exposure: 0.0,
    });
    let mut raw = SourceImage::new(192, 128, vec![12000; 192 * 128 * 3], color).unwrap();
    let plain = Source::new(raw.clone());
    assert_eq!(plain.analysis().camera_distortion(), None);
    raw.distortion_gains = Some(
        (0..16)
            .map(|i| {
                let r = (i as f32 + 0.5) / 15.0;
                1.02 - 0.02 * r * r
            })
            .collect(),
    );
    let measured = Source::new(raw.clone());
    assert_eq!(measured.analysis().camera_distortion(), Some(8.0));
    let defaults = DevelopSettings::default();
    assert_eq!(geometry(&plain, &defaults), geometry(&measured, &defaults));
    assert_eq!(
        plain.analysis().reduction().pixels,
        measured.analysis().reduction().pixels
    );
    assert_eq!(
        plain.analysis().auto_white_balance(),
        measured.analysis().auto_white_balance()
    );
    raw.color = SourceColor::Rgb(WORKING_SPACE);
    assert!(Source::new(raw).analysis().camera_distortion().is_none());
}
