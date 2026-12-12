//! Reduced Sony ARWs hold RGB samples with white balance already applied.
//! rawler 0.8's ARW decoder leaves those multipliers at unity. Keep that
//! for rendering As Shot and recover the capture reference for other WB.

use photo_core::image::SourceColor;
use rawler::decoders::FormatHint;

use super::color::daylight_gains;
use crate::tiff_meta::SubImage;

// Sony WB_RGGBLevels. The same four signed values are present in the
// decoded camera metadata and the raw SubIFD of ILCE-7RM5 files.
const RGGB_LEVELS: u16 = 0x7313;

pub(super) fn account_for_balance(
    format: FormatHint,
    samples: usize,
    color: &mut SourceColor,
    file: &[u8],
) {
    let SourceColor::Camera(camera) = color else {
        return;
    };
    if format != FormatHint::ARW || samples != 3 || camera.as_shot_gains != [1.0; 3] {
        return;
    }
    camera.applied_gains = SubImage::read(file)
        .and_then(|image| image.signed_shorts(RGGB_LEVELS))
        .and_then(capture_gains)
        .unwrap_or_else(|| daylight_gains(&camera.xyz_to_camera));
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
