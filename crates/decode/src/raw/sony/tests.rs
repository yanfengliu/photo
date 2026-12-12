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

fn image(model: CameraColor) -> SourceImage {
    SourceImage::new(1, 1, vec![42; 3], SourceColor::Camera(model)).unwrap()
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
    let mut rgb = image(original);
    apply_metadata(FormatHint::ARW, 3, &mut rgb, &data);
    assert_eq!(
        rgb.color,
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
        let unchanged = image(CameraColor {
            as_shot_gains: gains,
            ..original
        });
        let mut copy = unchanged.clone();
        apply_metadata(format, samples, &mut copy, &data);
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
        let mut source = image(original);
        apply_metadata(FormatHint::ARW, 3, &mut source, &bytes);
        let SourceColor::Camera(camera) = source.color else {
            panic!()
        };
        assert_eq!(camera.as_shot_gains, [1.0; 3]);
        assert_eq!(camera.xyz_to_camera, original.xyz_to_camera);
        for (signal, gain) in daylight.into_iter().zip(camera.applied_gains) {
            assert!((signal * gain - daylight[1]).abs() < 1e-5);
        }
    }
}

// One directory with both measurements so the same read exercises
// the small RAW's white levels and the distortion data together.
fn with_distortion(count: i16) -> Vec<u8> {
    let mut file = sample([2536, 1024, 1024, 1778]);
    file[26] = 2;
    file[36..40].copy_from_slice(&56u32.to_le_bytes());
    file.splice(40..40, [0x37, 0x70, 8, 0, 17, 0, 0, 0, 64, 0, 0, 0]);
    assert_eq!(file.len(), 64);
    file.extend_from_slice(&count.to_le_bytes());
    for i in 0_i16..16 {
        let level = if i < count { -i * i } else { i16::MAX };
        file.extend_from_slice(&level.to_le_bytes());
    }
    file
}

#[test]
fn camera_estimate_reads_both_raw_sizes_and_ignores_crop_padding() {
    for count in [11, 16] {
        let bytes = with_distortion(count);
        for samples in [1, 3] {
            let mut source = image(camera());
            apply_metadata(FormatHint::ARW, samples, &mut source, &bytes);
            let samples_in_file = source.distortion_gains.as_deref().unwrap();
            assert_eq!(samples_in_file.len(), count as usize);
            for (i, &gain) in samples_in_file.iter().enumerate() {
                assert_eq!(gain, 1.0 - (i * i) as f32 / 16384.0);
            }
            let SourceColor::Camera(color) = source.color else {
                panic!()
            };
            assert_eq!(color.applied_gains[0] != 1.0, samples == 3);
        }
    }
}

#[test]
fn camera_estimate_skips_other_containers_and_malformed_counts() {
    let mut short = with_distortion(16);
    short.pop();
    for (format, data) in [
        (FormatHint::DNG, with_distortion(16)),
        (FormatHint::ARW, sample([2048, 1024, 1024, 1800])),
        (FormatHint::ARW, short),
        (FormatHint::ARW, with_distortion(-1)),
        (FormatHint::ARW, with_distortion(0)),
        (FormatHint::ARW, with_distortion(3)),
        (FormatHint::ARW, with_distortion(17)),
    ] {
        let mut source = image(camera());
        apply_metadata(format, 1, &mut source, &data);
        assert_eq!(source, image(camera()));
    }
}
