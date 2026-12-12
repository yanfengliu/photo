//! Estimate the lens slider from a single straight edge in the scene.

use photo_core::develop::Adj;
use photo_core::geom::Point;

use super::Distortion;

// Fractions of the source diagonal, independent of the preview zoom.
// Close marks amplify placement errors. A radial line stays straight at
// every setting, so pairs whose line nearly crosses the centre are poor
// guides too.
const MIN_SPACING: f64 = 0.05;
const MIN_CENTRE_DISTANCE: f64 = 0.03;

// Require a change of at least one pixel per 25 steps on a 1000 px
// diagonal. With less response a small marking error dominates the fit.
const MIN_RESPONSE: f64 = 1.0 / 25_000.0;

// At either slider limit allow for the f32 round trip through the canvas.
const ROUNDOFF: f64 = 4.0 * f32::EPSILON as f64;

/// Signed perpendicular distance to the line through a and b, times |ab|.
fn cross(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> f64 {
    (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
}

pub(super) fn fit_distortion((w, h): (u32, u32), points: [Point; 3]) -> Option<f32> {
    let (width, height) = (f64::from(w), f64::from(h));
    let centre = (width / 2.0, height / 2.0);
    let diagonal = width.hypot(height);
    let spacing = (MIN_SPACING * diagonal).max(1.0);
    let [a, b, c] = points.map(|p| (f64::from(p.x), f64::from(p.y)));
    let mut span = 0.0_f64;
    for (p, q) in [(a, b), (b, c), (c, a)] {
        if !(0.0..=width).contains(&p.0) || !(0.0..=height).contains(&p.1) {
            return None;
        }
        let distance = (q.0 - p.0).hypot(q.1 - p.1);
        if distance < spacing
            || cross(p, q, centre).abs() < MIN_CENTRE_DISTANCE * diagonal * distance
        {
            return None;
        }
        span = span.max(distance);
    }

    // Orientation, perspective and crop all preserve straight lines. Only
    // the radial map is needed. The signed triangle area changes sign as
    // the middle mark crosses the chord, in any ordering of the marks.
    let bend = |amount| {
        let lens = Distortion::new(width, height, amount);
        let [p, q, r] = [a, b, c].map(|(x, y)| lens.source_to_corrected(x, y));
        cross(p, q, r) / (span * diagonal)
    };

    // Search the whole slider for a unique crossing. A segment near a
    // corner can straighten twice. Test the half step to round the root
    // without assuming that bend varies linearly between adjacent steps.
    let slider = Adj::LensDistortion.spec();
    let steps = ((slider.max - slider.min) / slider.step).round() as usize;
    let mut fit = None;
    let mut before = bend(slider.min);
    for i in 1..=steps {
        let amount = slider.min + i as f32 * slider.step;
        let after = bend(amount);
        let candidate = if i == 1 && before.abs() <= ROUNDOFF {
            Some(slider.min)
        } else if i == steps && after.abs() <= ROUNDOFF {
            Some(slider.max)
        } else if (before < 0.0) != (after < 0.0) {
            let halfway = amount - 0.5 * slider.step;
            let middle = bend(halfway);
            Some(if middle.abs() <= 8.0 * f64::EPSILON {
                // A tie must round the same way if the marks are reversed.
                (halfway / slider.step).round() * slider.step
            } else if (before < 0.0) == (middle < 0.0) {
                amount
            } else {
                amount - slider.step
            })
        } else {
            None
        };
        if candidate.is_some() {
            if fit.is_some() || (after - before).abs() < MIN_RESPONSE {
                return None;
            }
            fit = candidate;
        }
        before = after;
    }
    fit
}
