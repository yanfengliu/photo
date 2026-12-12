//! Correct a lens and keep just the part of the current composition that
//! can actually be sampled. A corner-only check misses bowed sides.

use photo_core::develop::{Crop, CropConstraint, CropRect, DevelopSettings, Orientation};
use photo_core::geom::Point;
use photo_imaging::Geometry;

fn check_edges(g: &Geometry) {
    let (width, height) = g.output_size();
    let (w, h) = g.source_size();
    let check = |x, y| {
        let p = g.out_to_src(Point::new(x, y));
        assert!(
            (-0.001..=w as f32 + 0.001).contains(&p.x),
            "{x},{y} -> {p:?}"
        );
        assert!(
            (-0.001..=h as f32 + 0.001).contains(&p.y),
            "{x},{y} -> {p:?}"
        );
    };
    for x in 0..=width {
        check(x as f32, 0.0);
        check(x as f32, height as f32);
    }
    for y in 0..=height {
        check(0.0, y as f32);
        check(width as f32, y as f32);
    }
}

#[test]
fn fits_the_curved_boundary_even_when_all_four_corners_already_fit() {
    for (w, h) in [(1200, 800), (5337, 8003), (79, 67)] {
        let mut edit = DevelopSettings::default();
        for amount in [0.0, -100.0] {
            edit.lens.distortion = amount;
            let g = Geometry::from_settings(w, h, &edit);
            assert!(g.trimmed_crop(&edit.crop).is_none(), "already inside");
        }
        edit.lens.distortion = 100.0;
        let g = Geometry::from_settings(w, h, &edit);
        let fitted = g.trimmed_crop(&edit.crop).expect("must pull in the sides");
        assert_eq!((fitted.cx, fitted.cy), (0.5, 0.5));
        assert!((0.78..0.94).contains(&fitted.width));
        assert_eq!(fitted.width, fitted.height);
        edit.crop.rect = Some(fitted);
        let after = Geometry::from_settings(w, h, &edit);
        check_edges(&after);
        assert!(after.trimmed_crop(&edit.crop).is_none(), "idempotent");
    }
}

#[test]
fn a_shifted_straightened_composition_keeps_its_centre_and_aspect() {
    for turns in 0..4 {
        let original = CropRect {
            cx: 0.55,
            cy: 0.48,
            width: 0.82,
            height: 0.78,
        };
        let mut edit = DevelopSettings {
            orientation: Orientation::new(turns, true),
            crop: Crop {
                rect: Some(original),
                angle: 4.0,
                constraint: CropConstraint::Free,
            },
            ..Default::default()
        };
        edit.lens.distortion = 84.0;
        edit.transform.vertical = 27.0;
        edit.transform.horizontal = -18.0;
        edit.transform.x_offset = -16.0;
        let g = Geometry::from_settings(6051, 4025, &edit);
        let found = g.trimmed_crop(&edit.crop).unwrap();
        assert_eq!((found.cx, found.cy), (original.cx, original.cy));
        assert!(found.width < original.width);
        assert!((found.width / found.height - original.width / original.height).abs() < 1.0e-5);
        edit.crop.rect = Some(found);
        let after = Geometry::from_settings(6051, 4025, &edit);
        check_edges(&after);
        assert!(after.trimmed_crop(&edit.crop).is_none());
    }
}

#[test]
fn never_reframes_when_a_transformation_pushed_the_centre_off_the_photo() {
    let mut edit = DevelopSettings::default();
    edit.transform.x_offset = 100.0;
    edit.transform.scale = 55.0;
    let g = Geometry::from_settings(1200, 800, &edit);
    assert!(g.trimmed_crop(&edit.crop).is_none());
}
