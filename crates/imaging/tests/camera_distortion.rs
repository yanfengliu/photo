//! A camera estimate must straighten edges from an independently sampled
//! radial mapping, with zoom and some fourth-order variation.

use photo_core::develop::DevelopSettings;
use photo_core::geom::Point;
use photo_imaging::{Geometry, geometry::estimate_distortion};

fn table(n: usize, scale: impl Fn(f32) -> f32) -> Vec<f32> {
    (0..n)
        .map(|i| {
            let r = (i as f32 + 0.5) / (n - 1) as f32;
            (scale(r) * 16384.0).round() / 16384.0
        })
        .collect()
}

fn variation(line: &[f32]) -> f32 {
    let mean = line.iter().sum::<f32>() / line.len() as f32;
    line.iter().map(|y| (y - mean).powi(2)).sum::<f32>().sqrt()
}

fn check_edges(n: usize, scale: fn(f32) -> f32, target: f32) {
    let amount = estimate_distortion(&table(n, scale)).expect("usable measurement");
    assert!((amount - target).abs() <= 1.0, "{amount} vs {target}");
    assert_eq!(amount, amount.round());
    let mut settings = DevelopSettings::default();
    settings.lens.distortion = amount;
    // Sample scene coordinates directly. Don't manufacture the test points
    // with the model under test. A straight edge has constant y at any zoom.
    for (width, height) in [(6000, 4000), (4000, 6000)] {
        let geometry = Geometry::from_settings(width, height, &settings);
        let cx = width as f32 / 2.0;
        let cy = height as f32 / 2.0;
        for offset in [-0.85, -0.4, 0.55, 0.75] {
            let dy = cy * offset;
            let mut source = Vec::new();
            let mut corrected = Vec::new();
            for i in -40..=40 {
                let dx = cx * i as f32 / 44.0;
                let gain = scale(dx.hypot(dy) / cx.hypot(cy));
                let point = Point::new(cx + gain * dx, cy + gain * dy);
                source.push(point.y);
                corrected.push(geometry.src_to_out(point).unwrap().y);
            }
            let fraction = variation(&corrected) / variation(&source);
            assert!(
                fraction < 0.5,
                "{width} {height} at {offset}, residual {fraction}"
            );
        }
    }
}

#[test]
fn camera_estimate_reduces_bowing_for_both_signs_and_crop_mode() {
    check_edges(16, |r| 1.0 + 0.016 * r * r + 0.006 * r.powi(4), -8.0);
    check_edges(16, |r| 1.001 - 0.061 * r * r + 0.021 * r.powi(4), 19.0);
    check_edges(11, |r| 1.0 - 0.006 * r * r, 2.0);
}

#[test]
fn camera_estimate_preserves_known_amounts_at_different_optical_scales() {
    for count in [11, 16] {
        for zoom in [0.96, 1.0, 1.06] {
            for value in [-66, -20, -1, 1, 12, 44, 68] {
                let a = value as f32 / 400.0;
                let measured = table(count, |r| zoom * (1.0 + a * (1.0 - (r * zoom).powi(2))));
                assert_eq!(
                    estimate_distortion(&measured),
                    Some(value as f32),
                    "{count} {zoom}"
                );
            }
        }
    }
}

#[test]
fn camera_estimate_refuses_flat_noisy_unrepresentable_and_folded_tables() {
    // A wave can have a large apparent displacement near the corner while
    // a single coefficient would bend most straight lines further.
    for samples in [
        vec![],
        vec![1.0],
        vec![1.03; 16],
        table(16, |r| 1.0 + 0.0003 * r * r),
        table(16, |r| 1.0 + 0.06 * r * r - 0.058 * r.powi(4)),
        table(16, |r| 0.98 - 0.21 * r * r),
        table(16, |r| 1.3 + 0.02 * r * r),
    ] {
        assert_eq!(estimate_distortion(&samples), None);
    }
    for invalid in [f32::NAN, f32::INFINITY, -1.0, 1.7, 0.0, 0.81] {
        let mut samples = table(16, |r| 1.0 - 0.10 * r * r);
        samples[15] = invalid;
        assert_eq!(estimate_distortion(&samples), None, "{invalid}");
    }
}
