//! Manual lens distortion: a one-parameter radial model.
//!
//! With `r` the distance from the image centre divided by the half-diagonal
//! (so the corners sit at `r = 1`), a point at radius `r_c` in the corrected
//! frame is read from radius
//!
//! ```text
//! r_s = r_c * (1 + a * (1 - r_c^2))        for r_c <= 1
//! r_s = 1 + (1 - 2a) * (r_c - 1)           for r_c >  1
//! ```
//!
//! in the source. This is the single-coefficient polynomial radial model
//! (the `k1` term of Brown, "Decentering Distortion of Lenses", 1966),
//! renormalized so that the corners do not move, and continued past the
//! corners with its own slope there so it never folds back.
//!
//! `a = MAX_COEFFICIENT * distortion / 100`. The derivative `1 + a - 3a r^2`
//! stays between `1 - 2a` and `1 + a` on `0..=1`, so for `|a| <= 0.25` the
//! map is strictly increasing in radius everywhere, and therefore invertible.

/// `|a|` at `distortion = +-100`.
const MAX_COEFFICIENT: f64 = 0.25;

/// Approximate camera-measured radial scales with the same single slider
/// used by the guide and the renderer. The scale at radius r tells us which
/// source point to read in a corrected image. Central zoom alone doesn't
/// bend lines. Fit the variation in scale, allowing a different overall
/// zoom because the slider holds the corners fixed.
///
/// Measurements are at r = (i + 0.5) / (n - 1) in half-diagonal units.
/// Return no recommendation for weak or inconsistent measurements.
pub fn estimate_distortion(gains: &[f32]) -> Option<f32> {
    let n = gains.len();
    if !(3..=32).contains(&n) {
        return None;
    }
    let radius_squared = |i| ((i as f64 + 0.5) / (n - 1) as f64).powi(2);
    let mut x_mean = 0.0;
    let mut y_mean = 0.0;
    for (i, &gain) in gains.iter().enumerate() {
        if !(0.75..=1.25).contains(&gain) {
            return None;
        }
        // Reject a fold of r * gain(r) anywhere between samples. On a
        // decreasing segment its derivative is smallest at the right end.
        if i > 0 && gain + (i as f32 + 0.5) * (gain - gains[i - 1]) <= 0.0 {
            return None;
        }
        x_mean += radius_squared(i);
        y_mean += f64::from(gain);
    }
    x_mean /= n as f64;
    y_mean /= n as f64;

    // Least-squares fit of B + C*r² to the measured radial gain.
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for (i, &gain) in gains.iter().enumerate() {
        let x = radius_squared(i) - x_mean;
        let y = f64::from(gain) - y_mean;
        xx += x * x;
        xy += x * y;
        yy += y * y;
    }
    let slope = xy / xx;
    let intercept = y_mean - slope * x_mean;

    // For overall zoom z, the existing slider projects at radius z*r.
    // B = z*(1+a) and C = -a*z³. In the slider range C is monotone in a
    // at fixed B. Pick the closest available whole step without clipping.
    let predicted_slope = |amount: i32| {
        let a = MAX_COEFFICIENT * f64::from(amount) / 100.0;
        -a * (intercept / (1.0 + a)).powi(3)
    };
    if intercept <= 0.0 || !(predicted_slope(100)..=predicted_slope(-100)).contains(&slope) {
        return None;
    }
    let error = |amount| (predicted_slope(amount) - slope).abs();
    let best = (-100..=100).min_by(|&a, &b| error(a).total_cmp(&error(b)))?;
    let fitted = predicted_slope(best);
    let residual: f64 = gains
        .iter()
        .enumerate()
        .map(|(i, &gain)| (f64::from(gain) - intercept - fitted * radius_squared(i)).powi(2))
        .sum();
    // Require the rounded setting to remove at least 60% of RMS gain
    // variation. In particular skip wavy curves with a turn near the edge.
    (best != 0 && residual <= 0.4 * 0.4 * yy).then_some(best as f32)
}

/// The radial map between the corrected frame and the source.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Distortion {
    coefficient: f64,
    centre_x: f64,
    centre_y: f64,
    inverse_radius: f64,
}

impl Distortion {
    /// `amount` is the `distortion` slider, -100 to 100; out-of-range values
    /// are clamped and non-finite ones mean no distortion.
    pub(crate) fn new(source_width: f64, source_height: f64, amount: f32) -> Self {
        let amount = if amount.is_finite() {
            f64::from(amount).clamp(-100.0, 100.0)
        } else {
            0.0
        };
        Self {
            coefficient: MAX_COEFFICIENT * amount / 100.0,
            centre_x: source_width / 2.0,
            centre_y: source_height / 2.0,
            inverse_radius: 2.0 / source_width.hypot(source_height),
        }
    }

    /// True when the map is exactly the identity.
    pub(crate) fn is_identity(&self) -> bool {
        self.coefficient == 0.0
    }

    /// Where a corrected-frame position is read from in the source.
    #[inline]
    pub(crate) fn corrected_to_source(&self, x: f64, y: f64) -> (f64, f64) {
        if self.is_identity() {
            return (x, y);
        }
        let (dx, dy) = (x - self.centre_x, y - self.centre_y);
        let r2 = (dx * dx + dy * dy) * self.inverse_radius * self.inverse_radius;
        let a = self.coefficient;
        let gain = if r2 <= 1.0 {
            1.0 + a * (1.0 - r2)
        } else {
            let r = r2.sqrt();
            (1.0 + (1.0 - 2.0 * a) * (r - 1.0)) / r
        };
        (self.centre_x + dx * gain, self.centre_y + dy * gain)
    }

    /// Does a whole straight segment in the corrected frame sample the
    /// source? A barrel correction can bow out between two valid corners.
    pub(super) fn segment_inside(&self, from: (f64, f64), to: (f64, f64)) -> bool {
        let (x, y) = (from.0 - self.centre_x, from.1 - self.centre_y);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let inside = |t: f64| {
            let (sx, sy) = self.corrected_to_source(from.0 + dx * t, from.1 + dy * t);
            let eps = super::INSIDE_TOLERANCE;
            (-eps..=self.centre_x * 2.0 + eps).contains(&sx)
                && (-eps..=self.centre_y * 2.0 + eps).contains(&sy)
        };
        if !inside(0.0) || !inside(1.0) {
            return false;
        }
        if self.is_identity() {
            return true;
        }

        // Both endpoints lie within the corner radius (the radial map is
        // increasing and fixes that radius). So does their entire chord.
        // Along it, gain = g0 + g1*t + g2*t². A source coordinate is a
        // cubic, (p + d*t)*gain plus the centre. Check each stationary
        // point from its quadratic derivative, including linear cases.
        let k = self.coefficient * self.inverse_radius.powi(2);
        let g0 = 1.0 + self.coefficient - k * (x * x + y * y);
        let g1 = -2.0 * k * (x * dx + y * dy);
        let g2 = -k * (dx * dx + dy * dy);
        [(x, dx), (y, dy)].into_iter().all(|(p, d)| {
            let (a, b, c) = (3.0 * d * g2, 2.0 * (d * g1 + p * g2), d * g0 + p * g1);
            let check = |t: f64| !(0.0..1.0).contains(&t) || inside(t);
            if a == 0.0 {
                return b == 0.0 || check(-c / b);
            }
            let discriminant = b * b - 4.0 * a * c;
            if discriminant <= 0.0 {
                return true;
            }
            // Choose the sign that avoids subtracting nearly equal roots.
            let q = -0.5 * (b + discriminant.sqrt().copysign(b));
            check(q / a) && check(c / q)
        })
    }

    /// Inverse of [`Self::corrected_to_source`].
    pub(crate) fn source_to_corrected(&self, x: f64, y: f64) -> (f64, f64) {
        if self.is_identity() {
            return (x, y);
        }
        let (dx, dy) = (x - self.centre_x, y - self.centre_y);
        let target = dx.hypot(dy) * self.inverse_radius;
        if target <= 0.0 {
            return (x, y);
        }
        let a = self.coefficient;
        let radius = if target >= 1.0 {
            1.0 + (target - 1.0) / (1.0 - 2.0 * a)
        } else {
            // Newton on f(r) = r (1 + a) - a r^3 - target, which is strictly
            // increasing with slope >= 1 - 2|a| >= 1/2 on 0..=1.
            let mut r = target;
            for _ in 0..24 {
                let step = (r * (1.0 + a) - a * r * r * r - target) / (1.0 + a - 3.0 * a * r * r);
                r = (r - step).clamp(0.0, 1.0);
                if step.abs() < 1e-15 {
                    break;
                }
            }
            r
        };
        let gain = radius / target;
        (self.centre_x + dx * gain, self.centre_y + dy * gain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_distortion_is_exactly_the_identity() {
        let d = Distortion::new(6000.0, 4000.0, 0.0);
        assert!(d.is_identity());
        assert_eq!(d.corrected_to_source(1234.5, 17.5), (1234.5, 17.5));
        assert_eq!(d.source_to_corrected(1234.5, 17.5), (1234.5, 17.5));
        assert!(Distortion::new(10.0, 10.0, f32::NAN).is_identity());
    }

    #[test]
    fn the_inverse_undoes_the_forward_map_inside_and_outside_the_frame() {
        for amount in [-100.0, -30.0, 12.5, 100.0] {
            let d = Distortion::new(600.0, 400.0, amount);
            for (x, y) in [
                (300.0, 200.0),
                (10.0, 390.0),
                (599.0, 1.0),
                (-400.0, 900.0),
                (2000.0, 200.0),
            ] {
                let (sx, sy) = d.corrected_to_source(x, y);
                let (bx, by) = d.source_to_corrected(sx, sy);
                assert!(
                    (bx - x).abs() < 1e-9 && (by - y).abs() < 1e-9,
                    "{amount}: ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn the_map_is_continuous_and_smooth_across_the_corner_radius() {
        let d = Distortion::new(600.0, 400.0, 100.0);
        let half_diagonal = 300.0f64.hypot(200.0);
        let radius_at = |r: f64| {
            let (x, _) = d.corrected_to_source(300.0 + r * half_diagonal, 200.0);
            (x - 300.0) / half_diagonal
        };
        let (inside, outside) = (radius_at(1.0 - 1e-6), radius_at(1.0 + 1e-6));
        assert!(
            (outside - inside - 2e-6 * 0.5).abs() < 1e-9,
            "slope 1 - 2a = 0.5 on both sides"
        );
        assert!((radius_at(1.0) - 1.0).abs() < 1e-12);
    }
}
