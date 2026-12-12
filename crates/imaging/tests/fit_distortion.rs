//! A guide is three source locations on an edge that ought to be straight.

use photo_core::develop::{Crop, CropRect, LensCorrections, Orientation, Transform};
use photo_core::geom::{Point, Rect};
use photo_imaging::Geometry;

fn lens(width: u32, height: u32, distortion: f32) -> Geometry {
    Geometry::new(
        width,
        height,
        &LensCorrections {
            distortion,
            ..Default::default()
        },
        Orientation::IDENTITY,
        &Transform::default(),
        &Crop::default(),
    )
}

// Project a straight edge through the same mapping that resampling uses.
fn guide(geometry: &Geometry, start: Point, end: Point) -> [Point; 3] {
    [start, start.lerp(end, 0.4), end].map(|p| geometry.out_to_src(p))
}

#[test]
fn recovers_the_full_slider_range_from_landscape_and_portrait_edges_in_any_order() {
    for (w, h, start, end) in [
        (
            6000,
            4000,
            Point::new(540.0, 600.0),
            Point::new(5460.0, 960.0),
        ),
        (
            2000,
            3000,
            Point::new(1580.0, 270.0),
            Point::new(1580.0, 2730.0),
        ),
    ] {
        let current = lens(w, h, 31.0);
        for amount in -100..=100 {
            let amount = amount as f32;
            let [a, b, c] = guide(&lens(w, h, amount), start, end);
            for points in [
                [a, b, c],
                [a, c, b],
                [b, a, c],
                [b, c, a],
                [c, a, b],
                [c, b, a],
            ] {
                assert_eq!(
                    current.fit_distortion(points),
                    Some(amount),
                    "{w} {points:?}"
                );
            }
        }
    }
}

#[test]
fn clicks_in_a_transformed_crop_recover_the_absolute_correction_and_align_the_edge() {
    let view = |distortion| {
        Geometry::new(
            6048,
            4032,
            &LensCorrections {
                distortion,
                ..Default::default()
            },
            Orientation::new(1, true),
            &Transform {
                vertical: -12.0,
                horizontal: 8.0,
                rotate: 2.0,
                aspect: 5.0,
                scale: 98.0,
                x_offset: 3.0,
                ..Default::default()
            },
            &Crop {
                rect: Some(CropRect {
                    cx: 0.52,
                    cy: 0.48,
                    width: 0.94,
                    height: 0.90,
                }),
                angle: -5.0,
                ..Default::default()
            },
        )
    };
    let current = view(-32.0);
    let target = view(77.0);
    let (w, h) = current.output_size();
    let output = Rect::from_size(w as f32, h as f32);
    let straight = [850.0, 2200.0, 4600.0].map(|y| Point::new(850.0, y));
    let points = straight.map(|p| {
        let click = current.src_to_out(target.out_to_src(p)).unwrap();
        assert!(output.contains(click), "{click:?}");
        current.out_to_src(click)
    });
    let amount = current.fit_distortion(points).unwrap();
    assert_eq!(amount, 77.0);
    for (source, expected) in points.into_iter().zip(straight) {
        let corrected = view(amount).src_to_out(source).unwrap();
        assert!(corrected.distance(expected) < 0.01, "{corrected:?}");
    }
}

#[test]
fn rounds_to_the_nearest_step_and_handles_pixel_placement_errors() {
    let geometry = Geometry::identity(6000, 4000);
    let edge = |amount| {
        guide(
            &lens(6000, 4000, amount),
            Point::new(480.0, 640.0),
            Point::new(5520.0, 640.0),
        )
    };
    for amount in [-42.51_f32, -42.49, -0.1, 0.0, 0.1, 42.49, 42.51] {
        assert_eq!(geometry.fit_distortion(edge(amount)), Some(amount.round()));
    }
    for amount in [-60.0, 60.0] {
        let mut points = edge(amount);
        points[1].y += 1.0;
        let fit = geometry.fit_distortion(points).unwrap();
        assert!((fit - amount).abs() <= 2.0, "{amount} -> {fit}");
    }
}

#[test]
fn exact_half_steps_round_away_from_zero_in_both_directions() {
    // These positions map to exact binary fractions at both half steps.
    // Reversing the guide reverses the triangle's sign, not the tie break.
    let image = Geometry::identity(800, 600);
    for amount in [-12.5_f32, 12.5] {
        let projected = lens(800, 600, amount);
        let [a, b, c] = [150.0, 400.0, 650.0].map(|x| projected.out_to_src(Point::new(x, 175.0)));
        for points in [[a, b, c], [c, b, a]] {
            assert_eq!(
                image.fit_distortion(points),
                Some(amount.round()),
                "{points:?}"
            );
        }
    }
}

#[test]
fn does_not_clamp_a_bend_just_beyond_the_slider_range() {
    let image = Geometry::identity(6000, 4000);
    for amount in [-100.0_f32, 100.0] {
        let mut points = guide(
            &lens(6000, 4000, amount),
            Point::new(480.0, 640.0),
            Point::new(5520.0, 640.0),
        );
        // The true edge is already at the limit. Bow it one pixel further.
        points[1].y -= amount.signum();
        assert_eq!(image.fit_distortion(points), None, "{points:?}");
    }
}

#[test]
fn rejects_missing_information_and_bends_outside_the_slider_range() {
    let image = Geometry::identity(600, 400);
    let p = Point::new;
    // Geometry treats a missing source size as 1 x 1. There is no edge
    // to measure inside a single source pixel.
    assert_eq!(
        Geometry::identity(0, 0).fit_distortion([p(0.0, 0.0), p(0.5, 0.0), p(1.0, 0.0)]),
        None
    );
    let a = p(60.0, 60.0);
    let b = p(300.0, 60.0);
    let c = p(540.0, 60.0);
    for points in [
        [a, a, c],
        [c, c, c],
        [a, p(62.0, 60.0), c],
        [p(280.0, 60.0), b, p(320.0, 60.0)],
        [p(230.0, 60.0), b, p(370.0, 60.0)],
        [p(60.0, 200.0), p(300.0, 200.0), p(540.0, 200.0)],
        [p(60.0, 198.0), p(300.0, 198.0), p(540.0, 198.0)],
        [p(60.0, 40.0), p(180.0, 120.0), p(540.0, 360.0)],
        [a, p(300.0, 120.0), c],
        [a, p(300.0, 2.0), c],
        [a, p(300.0, f32::INFINITY), c],
        [a, b, p(f32::NAN, 60.0)],
        [p(-0.01, 60.0), b, c],
        [a, b, p(600.01, 60.0)],
        [p(50.0, 401.0), p(300.0, 361.0), p(550.0, 321.0)],
    ] {
        assert_eq!(image.fit_distortion(points), None, "{points:?}");
    }
}

#[test]
fn a_segment_that_straightens_at_two_different_amounts_is_ambiguous() {
    let edge = lens(1000, 1000, -99.0);
    let points = [875.0, 937.5, 1000.0].map(|x| edge.out_to_src(Point::new(x, 400.0)));
    // This short segment near a corner changes concavity twice.
    let bend = |amount| {
        let geometry = lens(1000, 1000, amount);
        let [a, b, c] = points.map(|p| geometry.src_to_out(p).unwrap());
        (b.y - a.y) * (c.x - a.x) - (c.y - a.y) * (b.x - a.x)
    };
    assert!(bend(-100.0) * bend(-93.0) < 0.0);
    assert!(bend(-93.0) * bend(-80.0) < 0.0);
    assert_eq!(edge.fit_distortion(points), None);
}
