//! Measurements in the Sony RAW subimage. Reduced ARWs contain RGB
//! samples that are already white balanced. Lens measurements are
//! independent of that choice and can appear in a mosaic too.

use photo_core::image::{SourceColor, SourceImage};
use rawler::decoders::FormatHint;

use super::color::daylight_gains;
use crate::tiff_meta::SubImage;

// Sony WB_RGGBLevels. The same four signed values are present in the
// decoded camera metadata and the raw SubIFD of ILCE-7RM5 files.
const RGGB_LEVELS: u16 = 0x7313;

// Sony DistortionCorrParams, signed short values in 2^-14 units.
// The JPEG's on/off flag does not govern this optional RAW suggestion.
const DISTORTION: u16 = 0x7037;

pub(super) fn apply_metadata(
    format: FormatHint,
    samples: usize,
    image: &mut SourceImage,
    file: &[u8],
) {
    if format != FormatHint::ARW {
        return;
    }
    let SourceColor::Camera(camera) = &mut image.color else {
        return;
    };
    let data = SubImage::read(file);
    image.distortion_gains = data
        .as_ref()
        .and_then(|d| d.signed_shorts(DISTORTION))
        .and_then(radial_scales);
    // rawler 0.8 leaves multipliers at unity for Sony RGB. Preserve that
    // for rendering As Shot and recover the reference for other WB.
    if samples == 3 && camera.as_shot_gains == [1.0; 3] {
        camera.applied_gains = data
            .as_ref()
            .and_then(|d| d.signed_shorts(RGGB_LEVELS))
            .and_then(capture_gains)
            .unwrap_or_else(|| daylight_gains(&camera.xyz_to_camera));
    }
}

fn radial_scales(words: [i16; 17]) -> Option<Box<[f32]>> {
    // Full frame has 16 measurements, APS-C crop has 11 with padding.
    let count = match words[0] {
        11 => 11,
        16 => 16,
        _ => return None,
    };
    Some(
        words[1..=count]
            .iter()
            .map(|&v| 1.0 + f32::from(v) / 16384.0)
            .collect(),
    )
}

fn capture_gains(levels: [i16; 4]) -> Option<[f32; 3]> {
    if levels.iter().any(|&level| level <= 0) {
        return None;
    }
    let [red, first, second, blue] = levels.map(f32::from);
    let green = (first + second) * 0.5;
    let gains = [red / green, 1.0, blue / green];
    // Outside the range that the colour pipeline can apply, daylight is
    // a safer reference than clipping a damaged coefficient.
    gains
        .iter()
        .all(|gain| (0.02..=64.0).contains(gain))
        .then_some(gains)
}

#[cfg(test)]
mod tests;
