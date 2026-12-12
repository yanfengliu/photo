//! Trim a composition after lens correction or perspective changes.
//! Measure the actual pixel-snapped crop. Independently rounding the size
//! and origin can otherwise put a strip of repeated pixels back along an edge.

use photo_core::develop::{Crop, CropRect};

use super::{Geometry, MIN_W, apply, crop, mul};

impl Geometry {
    /// Shrink `crop` about its own centre until none of its sides extends
    /// beyond the source, keeping its aspect, angle and constraint. Uses
    /// this geometry's lens, orientation and transform. Returns `None` when
    /// the crop is already inside, or when even the smallest crop at this
    /// centre cannot fit.
    pub fn trimmed_crop(&self, crop: &Crop) -> Option<CropRect> {
        let (w, h) = self.frame_size;
        let original = crop.resolved(w as f32 / h as f32);
        let shorter = original.width.min(original.height);
        if !shorter.is_finite() || shorter <= CropRect::MIN_SIDE || self.crop_inside(crop) {
            return None;
        }
        let scaled = |factor: f32| CropRect {
            width: (original.width * factor).max(CropRect::MIN_SIDE),
            height: (original.height * factor).max(CropRect::MIN_SIDE),
            ..original
        };
        let fits = |factor| {
            self.crop_inside(&Crop {
                rect: Some(scaled(factor)),
                ..*crop
            })
        };
        let (mut low, mut high) = (CropRect::MIN_SIDE / shorter, 1.0);
        if !fits(low) {
            return None;
        }
        // Always keep the last tested inside rectangle. Single-pixel jumps
        // at snap boundaries can make the next representable size unsafe.
        for _ in 0..24 {
            let mid = (low + high) * 0.5;
            if fits(mid) {
                low = mid;
            } else {
                high = mid;
            }
        }
        Some(scaled(low))
    }

    fn crop_inside(&self, crop: &Crop) -> bool {
        let (fw, fh) = self.frame_size;
        let (to_frame, (w, h)) = crop::crop_matrix(fw, fh, crop);
        let matrix = mul(&self.frame_to_corrected, &to_frame);
        let (w, h) = (f64::from(w), f64::from(h));
        // Perspective maps each edge to a straight segment in the
        // corrected frame, provided it never crosses the horizon.
        let mut corners = [(0.0, 0.0); 4];
        for (corner, (x, y)) in corners
            .iter_mut()
            .zip([(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)])
        {
            let [cx, cy, z] = apply(&matrix, x, y);
            if z <= MIN_W {
                return false;
            }
            *corner = (cx / z, cy / z);
        }
        (0..4).all(|i| {
            self.distortion
                .segment_inside(corners[i], corners[(i + 1) % 4])
        })
    }
}
