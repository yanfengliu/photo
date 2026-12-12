use super::*;
use photo_core::colorimetry::{Chromaticity, mat3_apply};
use photo_core::image::CameraColor;

/// A 52-byte TIFF. The first directory points at one raw directory,
/// which has one out-of-line signed short array.
fn sample(levels: [i16; 4]) -> Vec<u8> {
    let mut data = b"II*\0\x08\0\0\0".to_vec();
    data.extend_from_slice(&[
        1, 0, 0x4a, 1, 4, 0, 1, 0, 0, 0, 26, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0x13, 0x73, 8, 0, 4, 0, 0,
        0, 44, 0, 0, 0, 0, 0, 0, 0,
    ]);
    data.extend(levels.into_iter().flat_map(i16::to_le_bytes));
    data
}

fn camera() -> CameraColor {
    CameraColor {
        xyz_to_camera: [
            [0.6640, -0.1847, -0.0503],
            [-0.5238, 1.3010, 0.2474],
            [-0.0993, 0.1673, 0.6527],
        ],
        as_shot_gains: [1.0; 3],
        applied_gains: [1.0; 3],
        baseline_exposure: -0.2,
    }
}

#[test]
fn only_a_prebalanced_sony_rgb_raw_records_the_capture_gains() {
    let data = sample([2536, 1023, 1025, 1778]);
    let original = camera();
    let mut rgb = SourceColor::Camera(original);
    account_for_balance(FormatHint::ARW, 3, &mut rgb, &data);
    assert_eq!(
        rgb,
        SourceColor::Camera(CameraColor {
            applied_gains: [2536.0 / 1024.0, 1.0, 1778.0 / 1024.0],
            ..original
        })
    );
    for (format, samples, gains) in [
        (FormatHint::ARW, 1, [1.0; 3]),
        (FormatHint::DNG, 3, [1.0; 3]),
        (FormatHint::ARW, 3, [2.0, 1.0, 1.6]),
    ] {
        let unchanged = SourceColor::Camera(CameraColor {
            as_shot_gains: gains,
            ..original
        });
        let mut copy = unchanged;
        account_for_balance(format, samples, &mut copy, &data);
        assert_eq!(copy, unchanged);
    }
}

#[test]
fn missing_or_invalid_balance_keeps_as_shot_and_anchors_manual_controls_at_daylight() {
    let original = camera();
    let d65 = Chromaticity::D65.to_xyz().map(|v| v as f32);
    let daylight = mat3_apply(&original.xyz_to_camera, d65);
    let mut header = sample([2536, 1024, 1024, 1778]);
    header[36..40].copy_from_slice(&7_u32.to_le_bytes());
    for bytes in [
        header,
        vec![],
        sample([0, 1024, 1024, 1715]),
        sample([2400, 1024, -1, 1715]),
        sample([2400, 0, 0, 1715]),
        sample([i16::MAX, 1, 1, 1715]),
    ] {
        let mut source = SourceColor::Camera(original);
        account_for_balance(FormatHint::ARW, 3, &mut source, &bytes);
        let SourceColor::Camera(camera) = source else {
            panic!()
        };
        assert_eq!(camera.as_shot_gains, [1.0; 3]);
        assert_eq!(camera.xyz_to_camera, original.xyz_to_camera);
        for (signal, gain) in daylight.into_iter().zip(camera.applied_gains) {
            assert!((signal * gain - daylight[1]).abs() < 1e-5);
        }
    }
}
