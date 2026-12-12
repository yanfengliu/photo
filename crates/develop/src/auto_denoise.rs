//! Estimate noise where the denoiser sees it, before exposure. Resizing
//! changes both the amount and the spatial correlation of noise, so take
//! small patches directly from level zero rather than the fit-size image.

use photo_color::PixelPipeline;
use photo_core::colorimetry::luminance;
use photo_core::develop::{DevelopSettings, NoiseReduction};

use crate::analysis::CLIPPED;
use crate::lens::LensVignetting;
use crate::source::{Source, unit_pixel};

// At most 36,864 source pixels and one patch of working data at a time.
const GRID: usize = 16;
const SIDE: usize = 12;
const N: usize = SIDE - 2;
type Patch = [[[f32; 3]; SIDE]; SIDE];

/// Suggest global Luminance and Color strengths for a full-resolution
/// source, preserving the remaining noise reduction settings. Like auto
/// tone, this uses the current global white balance and lens vignetting.
/// Local edits, crop and all stages after denoising are ignored.
pub fn auto_denoise(source: &Source, settings: &DevelopSettings) -> NoiseReduction {
    let image = source.pyramid().level(0);
    let (width, height) = (image.width as usize, image.height as usize);
    let input = DevelopSettings {
        white_balance: settings.white_balance,
        ..Default::default()
    };
    let pipeline = PixelPipeline::new(&input, &image.color);
    let lens = LensVignetting::new(&settings.lens, source.size());
    let mut levels = [const { Vec::new() }; 3];
    let mut patch = [[[0.0; 3]; SIDE]; SIDE];
    for top in starts(height) {
        for left in starts(width) {
            let mut clipped = 0;
            for (dy, row) in patch.iter_mut().enumerate() {
                for (dx, pixel) in row.iter_mut().enumerate() {
                    let (x, y) = (left + dx, top + dy);
                    let native = unit_pixel(image, y * width + x);
                    let peak = native[0].max(native[1]).max(native[2]);
                    if peak == 0.0 || peak >= CLIPPED {
                        clipped += 1;
                    }
                    let mut rgb = pipeline.input(native, None);
                    if let Some(lens) = lens {
                        let u = (x as f32 + 0.5) / width as f32;
                        let v = (y as f32 + 0.5) / height as f32;
                        rgb = lens.apply(rgb, u, v);
                    }
                    // Stage 4 stabilizes shot noise with a square root.
                    let roots = rgb.map(|c| c.max(0.0).sqrt());
                    let light = luminance(roots);
                    *pixel = [light, roots[0] - light, roots[2] - light];
                }
            }
            if clipped < SIDE * SIDE / 2 {
                for (channel, estimates) in levels.iter_mut().enumerate() {
                    if let Some(sigma) = patch_noise(&patch, channel) {
                        estimates.push(sigma);
                    }
                }
            }
        }
    }

    // Ignore sub-code fluctuations from rounding and smooth gradients.
    let [light, red, blue] = levels.each_mut().map(|v| (noise_floor(v) - 0.001).max(0.0));
    let chroma = red.max(blue);
    let color = if image.color.is_camera() {
        // Interpolation spreads sensor colour noise over several bands.
        // Reach half strength at the stage 4 colour sigma.
        strength(chroma, 0.010)
    } else {
        // The same broad thresholds can bleed across colour edges on
        // already rendered photos. Give the first visible code of speckle
        // full weight, then grow the threshold a third as fast. Square
        // root units approximate display codes near middle grey.
        let codes = 255.0 * chroma;
        strength(codes + 2.0 * codes.min(1.0), 16.0)
    };
    NoiseReduction {
        // Half strength at twice the stage 4 luminance sigma retains fine lines.
        luminance: strength(light, 0.040),
        color,
        ..settings.detail.noise_reduction
    }
}

// One non-overlapping patch in the centre of each cell. A dimension
// smaller than a patch yields an empty iterator.
fn starts(size: usize) -> impl Iterator<Item = usize> {
    let count = GRID.min(size / SIDE);
    (0..count).map(move |i| (2 * i + 1) * size / (2 * count) - SIDE / 2)
}

/// A diagonal Haar difference cancels horizontal and vertical edges and
/// linear ramps. Use two-pixel spacing so interpolated neighbours from a
/// Bayer mosaic don't cancel the very colour noise we need to measure.
fn patch_noise(patch: &Patch, channel: usize) -> Option<f32> {
    let mut diagonal = [0.0; N * N];
    let (mut xx, mut xy, mut yy, mut dd) = (0.0, 0.0, 0.0, 0.0);
    for y in 0..N {
        for x in 0..N {
            let a = patch[y][x][channel];
            let b = patch[y][x + 2][channel];
            let c = patch[y + 2][x][channel];
            let d = patch[y + 2][x + 2][channel];
            let horizontal = (b - a) + (d - c);
            let vertical = (c - a) + (d - b);
            let detail = (b - a) - (d - c);
            diagonal[y * N + x] = detail;
            xx += horizontal * horizontal;
            xy += horizontal * vertical;
            yy += vertical * vertical;
            dd += detail * detail;
        }
    }

    // A strong preferred gradient direction (small structure tensor
    // determinant relative to its trace squared) suggests an edge or
    // weave. A dominant diagonal band suggests a checkerboard.
    let trace = xx + yy;
    if xx * yy - xy * xy < 0.05 * trace * trace || dd > 2.0 * trace || repeating(&diagonal) {
        return None;
    }
    // The difference of four independent samples has twice their standard
    // deviation. For Gaussian noise median(abs(x)) is 0.67449 sigma. The
    // median is insensitive to isolated hot pixels and thin lines.
    let median = *diagonal
        .map(f32::abs)
        .select_nth_unstable_by(N * N / 2, f32::total_cmp)
        .1;
    median.is_finite().then_some(median / (2.0 * 0.67449))
}

// An edge test alone misses crossed threads with no preferred direction.
// A repeating pattern can be predicted even after high-pass filtering:
// the sum of the four neighbouring coefficients is nearly proportional to
// the centre coefficient. Require very high correlation so ordinary
// interpolation of Bayer colour samples survives this check.
fn repeating(detail: &[f32; N * N]) -> bool {
    let (mut centre, mut around, mut product) = (0.0, 0.0, 0.0);
    for y in 1..N - 1 {
        for x in 1..N - 1 {
            let i = y * N + x;
            let c = detail[i];
            let n = detail[i - N] + detail[i + N] + detail[i - 1] + detail[i + 1];
            centre += c * c;
            around += n * n;
            product += c * n;
        }
    }
    product * product > 0.96 * 0.96 * centre * around
}

// Favour quieter patches over fine detail without letting a few flat
// patches (e.g. a solid border) suppress noise reduction for the frame.
fn noise_floor(levels: &mut [f32]) -> f32 {
    if levels.is_empty() {
        return 0.0;
    }
    *levels
        .select_nth_unstable_by(levels.len() / 3, f32::total_cmp)
        .1
}

// A soft knee keeps the sliders responsive even at high noise levels.
fn strength(visible: f32, half: f32) -> f32 {
    (100.0 * visible / (visible + half)).round()
}
