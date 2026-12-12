//! Automatic noise reduction is a suggestion for the two strength sliders.
//! Check it both in the denoiser's signal domain and on a full-size render.

use photo_core::colorimetry::{RgbSpace, WORKING_LUMA, WORKING_SPACE};
use photo_core::develop::{DevelopSettings, NoiseReduction, WbPreset};
use photo_core::image::{CameraColor, Rgb16Image, SourceColor, SourceImage};
use photo_develop::{
    CancelToken, Quality, RenderRequest, Renderer, Source, auto_denoise, geometry,
};
use photo_imaging::View;
use photo_testkit::dng_camera;

const RASTER: SourceColor = SourceColor::Rgb(WORKING_SPACE);
const SIZE: (u32, u32) = (240, 160);

fn source(
    (width, height): (u32, u32),
    color: SourceColor,
    pixel: impl Fn(u32, u32) -> [f32; 3],
) -> Source {
    let mut pixels = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            pixels.extend(pixel(x, y).map(|v| (v * 65535.0).round() as u16));
        }
    }
    Source::new(SourceImage::new(width, height, pixels, color).unwrap())
}

// Four uniform bytes summed and standardized to approximately unit deviation.
fn noise(x: u32, y: u32, channel: u32) -> f32 {
    let mut code = x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77) ^ channel;
    code ^= code >> 15;
    code = code.wrapping_mul(0x2c1b_3c6d);
    code ^= code >> 12;
    code = code.wrapping_mul(0x297a_2d39);
    code ^= code >> 15;
    (code.to_le_bytes().map(f32::from).iter().sum::<f32>() - 510.0) / 147.8
}

// Independent variations of sqrt luminance, R-Y and B-Y. This lets each
// strength be checked for cross-talk from the other two planes.
fn grey(x: u32, y: u32, luma: f32, red: f32, blue: f32) -> [f32; 3] {
    let [wr, wg, wb] = WORKING_LUMA;
    let light = 0.45 + luma * noise(x, y, 0);
    let r = red * noise(x, y, 1);
    let b = blue * noise(x, y, 2);
    [light + r, light - (wr * r + wb * b) / wg, light + b].map(|v| v * v)
}

fn estimate(photo: &Source) -> NoiseReduction {
    let result = auto_denoise(photo, &DevelopSettings::default_for(photo.kind()));
    for amount in [result.luminance, result.color] {
        assert!(
            (0.0..=100.0).contains(&amount) && amount.fract() == 0.0,
            "{result:?}"
        );
    }
    result
}

#[test]
fn each_strength_tracks_its_own_noise_from_faint_to_heavy() {
    for plane in 0..3 {
        let mut previous = 0.0;
        for sigma in [0.003, 0.009, 0.020, 0.040] {
            let mut levels = [0.0; 3];
            levels[plane] = sigma;
            let [l, r, b] = levels;
            let result = estimate(&source(SIZE, RASTER, |x, y| grey(x, y, l, r, b)));
            let (active, other) = if plane == 0 {
                (result.luminance, result.color)
            } else {
                (result.color, result.luminance)
            };
            assert_eq!(other, 0.0, "cross-talk in plane {plane} at {sigma}");
            assert!(
                active >= previous + 4.0,
                "plane {plane} at {sigma}: {previous} -> {active}"
            );
            previous = active;
        }
    }
}

#[test]
fn a_second_click_and_later_tone_edits_do_not_change_the_answer() {
    let photo = source(SIZE, RASTER, |x, y| grey(x, y, 0.012, 0.006, 0.009));
    let mut settings = DevelopSettings::default();
    settings.detail.noise_reduction = NoiseReduction {
        luminance: 93.0,
        color: 98.0,
        luminance_detail: 39.0,
        luminance_contrast: 33.0,
        color_detail: 62.0,
        color_smoothness: 79.0,
    };
    let result = auto_denoise(&photo, &settings);
    assert!((10.0..70.0).contains(&result.luminance) && (20.0..90.0).contains(&result.color));
    settings.detail.noise_reduction.luminance = result.luminance;
    settings.detail.noise_reduction.color = result.color;
    assert_eq!(settings.detail.noise_reduction, result);
    assert_eq!(auto_denoise(&photo, &settings), result);
    settings.tone.exposure = 4.0;
    settings.tone.shadows = 100.0;
    settings.detail.sharpening.amount = 90.0;
    assert_eq!(auto_denoise(&photo, &settings), result);
}

#[test]
fn clean_edges_gradients_and_repeating_textures_need_no_smoothing() {
    for pattern in 0..5 {
        let clean = source(SIZE, SourceColor::Rgb(RgbSpace::Srgb), |x, y| {
            let ramp = 0.03 + 0.7 * (x + y) as f32 / (SIZE.0 + SIZE.1) as f32;
            let weave = 0.24 + 0.06 * (2.1 * x as f32 + 0.9 * y as f32).sin();
            match pattern {
                0 => [0.18, 0.22, 0.30],
                1 => [ramp, ramp * 0.5, 0.8 - ramp],
                2 => {
                    if (x + y).is_multiple_of(2) {
                        [0.7, 0.1, 0.3]
                    } else {
                        [0.08, 0.3, 0.8]
                    }
                }
                3 => {
                    if (x * 3 + y) % 41 < 2 {
                        [0.02; 3]
                    } else {
                        [0.5; 3]
                    }
                }
                _ => [weave, 0.5 * weave, 0.4 - weave],
            }
        });
        let result = estimate(&clean);
        assert_eq!(
            (result.luminance, result.color),
            (0.0, 0.0),
            "pattern {pattern}"
        );
    }
}

#[test]
fn clipped_areas_and_sparse_defects_do_not_determine_the_estimate() {
    let defects = source(SIZE, RASTER, |x, y| {
        if (x + 29 * y).is_multiple_of(127) {
            [1.0, 0.0, 0.0]
        } else {
            [0.20; 3]
        }
    });
    assert_eq!(estimate(&defects), NoiseReduction::default());

    let patch = |x, y| grey(x, y, 0.012, 0.007, 0.008);
    let reference = estimate(&source(SIZE, RASTER, patch));
    // Most of this wide frame is black or blown out. The rest has exactly
    // the same noise as the smaller photo, diluted in a fit-size preview.
    let wide = source((1920, 160), RASTER, |x, y| match x {
        0..640 => [0.0; 3],
        640..1280 => patch(x, y),
        _ => [1.0; 3],
    });
    let result = estimate(&wide);
    assert!(
        (result.luminance - reference.luminance).abs() < 6.0,
        "{result:?} vs {reference:?}"
    );
    assert!(
        (result.color - reference.color).abs() < 8.0,
        "{result:?} vs {reference:?}"
    );
}

#[test]
fn tiny_or_unusable_inputs_do_not_invent_noise() {
    for size in [(1, 1), (1, 257), (75, 2), (4, 3), (11, 12), SIZE] {
        for level in [0.0, 0.25, 1.0] {
            let flat = source(size, RASTER, |_, _| [level; 3]);
            assert_eq!(estimate(&flat), NoiseReduction::default());
        }
    }
    let severe = source(SIZE, RASTER, |x, y| grey(x, y, 0.17, 0.10, 0.13));
    let result = estimate(&severe);
    assert!(result.luminance > 65.0 && result.color > 65.0, "{result:?}");
}

// Colour differences interpolated from every other row and column, as
// after Bayer demosaicing. The luminance grain is at native resolution.
fn interpolated(x: u32, y: u32, channel: u32) -> f32 {
    let at = |i: u32, j: u32| noise(i / 2, j / 2, channel);
    (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) * 0.25
}

fn raw(luma: f32, chroma: f32) -> Source {
    let camera = dng_camera();
    let color = SourceColor::Camera(CameraColor {
        xyz_to_camera: camera.xyz_to_camera,
        as_shot_gains: camera.as_shot_gains(),
        applied_gains: [1.0; 3],
        baseline_exposure: camera.baseline_exposure,
    });
    source(SIZE, color, |x, y| {
        let light = match x {
            0..120 => 0.32,
            180 => 0.42, // a one-pixel line
            _ => 0.60,
        } + luma * noise(x, y, 0);
        let red = chroma * interpolated(x, y, 1);
        let blue = chroma * interpolated(x + 1, y + 1, 2);
        let roots = [light + red, light, light + blue];
        std::array::from_fn(|i| roots[i] * roots[i] * camera.as_shot_neutral[i])
    })
}

#[test]
fn raw_estimates_use_the_camera_input_transform_and_resolve_correlated_colour() {
    let clean = estimate(&raw(0.0, 0.0));
    assert_eq!((clean.luminance, clean.color), (0.0, 0.0));
    let neutral = estimate(&raw(0.014, 0.0));
    // The camera's unbalanced native channels have different amounts of
    // grain. The same light after white balance is precisely neutral.
    assert!(
        neutral.luminance > 15.0 && neutral.color == 0.0,
        "{neutral:?}"
    );
    let mild = estimate(&raw(0.014, 0.003));
    let noisy = estimate(&raw(0.014, 0.010));
    assert!(
        mild.color >= 8.0 && noisy.color >= mild.color + 15.0,
        "{mild:?} -> {noisy:?}"
    );
}

#[test]
fn white_balance_and_lens_gain_are_applied_before_noise_is_measured() {
    let photo = raw(0.014, 0.0);
    let mut settings = DevelopSettings::default_for(photo.kind());
    settings.white_balance.preset = WbPreset::Custom;
    settings.white_balance.temp = 2600.0;
    let warm_light = auto_denoise(&photo, &settings);
    assert!(warm_light.color > 5.0, "{warm_light:?}");
    settings.lens.vignetting_midpoint = 0.0;
    settings.lens.vignetting = -100.0;
    let dark = auto_denoise(&photo, &settings);
    settings.lens.vignetting = 100.0;
    let bright = auto_denoise(&photo, &settings);
    assert!(bright.luminance > dark.luminance, "{dark:?} -> {bright:?}");
}

#[test]
fn fine_crossed_threads_are_detail_even_when_they_fill_the_frame() {
    let fabric = source(SIZE, RASTER, |x, y| {
        let warp = (x as f32 * 1.3 + y as f32 * 0.8).sin();
        let weft = (x as f32 * 0.8 - y as f32 * 1.3).cos();
        let light = 0.25 + 0.04 * (warp + weft);
        [light, light * 0.6, 0.35 - light * 0.5]
    });
    let result = estimate(&fabric);
    assert_eq!((result.luminance, result.color), (0.0, 0.0));
}

#[test]
fn an_eight_bit_sky_and_a_detailed_foreground_get_a_restrained_estimate() {
    let scene = photo_testkit::scene(480, 320);
    let photo = source((480, 320), SourceColor::Rgb(RgbSpace::Srgb), |x, y| {
        scene
            .get_pixel(x, y)
            .0
            .map(|v| RgbSpace::Srgb.decode(f32::from(v) / 255.0))
    });
    let result = estimate(&photo);
    eprintln!("8-bit sky + ground {result:?}");
    assert!(
        result.luminance <= 12.0 && result.color <= 10.0,
        "{result:?}"
    );
}

fn render(photo: &Source, settings: &DevelopSettings) -> Rgb16Image {
    let request = RenderRequest {
        source: photo,
        settings,
        view: View::full(&geometry(photo, settings)),
        quality: Quality::Full,
        space: RgbSpace::Srgb,
    };
    Renderer::new()
        .render_rgb16(&request, &CancelToken::new())
        .unwrap()
}

fn measure(frame: &Rgb16Image) -> (f64, f64, f64, f64) {
    let light = |x, y| {
        let [r, g, b] = frame.pixel(x, y).map(f64::from);
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let colour = |x, y| {
        let [r, _, b] = frame.pixel(x, y).map(f64::from);
        r - b
    };
    let deviation = |value: &dyn Fn(u32, u32) -> f64| {
        let (mut sum, mut squares) = (0.0, 0.0);
        for y in 30..130 {
            for x in 30..90 {
                let v = value(x, y);
                sum += v;
                squares += v * v;
            }
        }
        (squares / 6000.0 - (sum / 6000.0).powi(2)).sqrt()
    };
    let column = |x| (20..140).map(|y| light(x, y)).sum::<f64>() / 120.0;
    (
        deviation(&light),
        deviation(&colour),
        column(120) - column(119),
        column(179) - column(180),
    )
}

#[test]
fn at_one_to_one_raw_noise_falls_but_the_edge_and_single_pixel_line_survive() {
    let photo = raw(0.012, 0.008);
    let mut settings = DevelopSettings::default_for(photo.kind());
    settings.detail.noise_reduction = NoiseReduction::default();
    let before = measure(&render(&photo, &settings));
    settings.detail.noise_reduction = auto_denoise(&photo, &settings);
    let after = measure(&render(&photo, &settings));
    let ratios = (
        after.0 / before.0,
        after.1 / before.1,
        after.2 / before.2,
        after.3 / before.3,
    );
    eprintln!(
        "RAW {:?}, ratios (Y, R-B, edge, line) = {ratios:?}",
        settings.detail.noise_reduction
    );
    assert!(before.0 > 200.0 && before.1 > 200.0 && before.2 > 5000.0 && before.3 > 5000.0);
    assert!(ratios.0 < 0.65 && ratios.1 < 0.70, "noise: {ratios:?}");
    assert!(ratios.2 > 0.90 && ratios.3 > 0.85, "detail: {ratios:?}");
}

#[test]
fn colour_denoising_cleans_a_neutral_srgb_patch_and_keeps_a_colour_boundary() {
    let photo = source(SIZE, SourceColor::Rgb(RgbSpace::Srgb), |x, y| {
        let colour = match x {
            0..120 => [0.42, 0.42, 0.42],
            120..180 => [0.55, 0.38, 0.28],
            _ => [0.30, 0.38, 0.60],
        };
        std::array::from_fn(|i| (colour[i] + 0.013 * noise(x, y, i as u32)).powi(2))
    });
    let mut settings = DevelopSettings::default();
    let before = render(&photo, &settings);
    settings.detail.noise_reduction = estimate(&photo);
    let after = render(&photo, &settings);
    let boundary = |frame: &Rgb16Image| {
        let column = |x| {
            (20..140)
                .map(|y| {
                    let [r, _, b] = frame.pixel(x, y).map(f64::from);
                    r - b
                })
                .sum::<f64>()
                / 120.0
        };
        column(179) - column(180)
    };
    let (before_y, before_c, ..) = measure(&before);
    let (after_y, after_c, ..) = measure(&after);
    let edge = boundary(&after) / boundary(&before);
    eprintln!(
        "sRGB {:?}, ratios (Y, R-B, colour edge) = {:?}",
        settings.detail.noise_reduction,
        (after_y / before_y, after_c / before_c, edge)
    );
    assert!(before_c > 300.0 && boundary(&before) > 5000.0);
    assert!(after_y < 0.70 * before_y && after_c < 0.50 * before_c);
    assert!(edge > 0.85, "colour edge {edge}");
}

#[test]
#[ignore = "local measurement of Auto Denoise latency"]
fn latency_on_a_24_megapixel_camera_frame() {
    let tile = raw(0.012, 0.008);
    let image = tile.pyramid().level(0);
    let photo = source((6000, 4000), image.color, |x, y| {
        image
            .pixel(x % SIZE.0, y % SIZE.1)
            .map(|c| f32::from(c) / 65535.0)
    });
    let mut settings = DevelopSettings::default_for(photo.kind());
    for amount in [0.0, 40.0] {
        settings.lens.vignetting = amount;
        let mut times: Vec<_> = (0..51)
            .map(|_| {
                let start = std::time::Instant::now();
                std::hint::black_box(auto_denoise(&photo, &settings));
                start.elapsed()
            })
            .collect();
        times.sort_unstable();
        eprintln!(
            "vignetting {amount}, median {:?}, p95 {:?}",
            times[25], times[48]
        );
    }
}
