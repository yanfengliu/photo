# Edit RAW tone and colour, correct the lens and reduce noise

Status: complete
Owner: Codex
Created: 2026-12-12
Updated: 2026-12-12

## Problem and outcome

The photographer needs to take a RAW file from import to an exported photo, with direct control over exposure, brilliance, shadows, highlights, whites, blacks, contrast, vibrance, saturation, lens distortion and noise. These controls must work together without changing the original.

## Scope

Verify the existing Basic controls on decoded RAW pixels. Add Brilliance, guided lens correction and image-dependent denoising. Keep preview, history, masks, copying and export on the existing pipeline. Preserve old edits. No new dependency, cloud processing or import from external catalogs.

## Approach

Use the current radial mapping both to measure a bowed line and to render a correction. Estimate luminance and chroma noise on a bounded selection of full-resolution samples. Set editable strengths in one undoable step. Keep the current manual controls. The photographer approved Brilliance in the saved settings. Preserve each slider separately and use a zero default on old edits. The photographer uses a Sony A7R V with Tamron 35–150 and 150–500 and Sigma 14–24 zooms. Check supported ARW encodings and model-specific distortion calibrations.

## Acceptance criteria

- A RAW file can be developed with the requested controls. Check tone and colour against measured pixels and round-trip the edit through the catalog and export.
- A distorted straight edge can be aligned, with visual feedback and a way to avoid empty borders. Test both signs, transformed views and unreliable input.
- Denoise responds to measured noise, protects image structure and leaves other edits intact. Test neutral, noisy and detailed scenes and inspect at 1:1.
- Verify actual desktop controls and rendered frames in a sandbox. Run the workspace gates and an independent review of the delivered changes.

## Implementation steps

- Codex coordinates the change from `270241f2c7c58b5553e2a8c8275b790b29a1ff03`, owns Basic, tool integration, records, verification and delivery.
- The noise worker owns the estimator and signal tests. The geometry worker owns the line-fitting calculation and its tests. The open-photo worker owns opening a single file from the desktop picker or a drop directly in Develop. The first two use existing settings. The optics investigation covered ARW metadata and the limits of a single-coefficient fit.
- Check saved settings compatibility, CPU render and Metal display, reopen, undo, export and original hashes.

## Outcome

Photo 0.3.4 opens a RAW in place, saves Brilliance as an independent setting, fits distortion to a line, trims extended edges and measures noise per photo. See [Editing a RAW photo](../../../README.md#editing-a-raw-photo). A zero Brilliance setting preserves old renders. The first tuning lowered texture contrast at middle grey. Giving the shifts zero slope there restored contrast and passed the pattern test.

The author ran all four gates on macOS with 1,928 tests passed and ten optional checks ignored. Checks cover an older catalog with all four stored copies of an edit, XMP, undo and redo, single and batch adjustments, and an exported 16-bit TIFF equal to the full 16-bit Develop render. [Round 0](reviews/0_implementation.md) identified three stale-data and close cases. Four new tests reproduced the problems before the repairs. [Round 1](reviews/1_implementation.md) verified all three repairs at `11bc8a083574d3ef76e0db02d27b2ea7606c9479`.

### Desktop verification

The Metal harness used disposable catalogs. [Public Sony ILCE-7RM5 samples](https://raw.pixls.us/) 6231, 6232 and 6235 produced 9504 × 6336 pixels. Medium file 6233 produced 6240 × 4160. The 0.3.3 and 0.3.4 PNGs at 1600 × 1067 of sample 6235 matched exactly with defaults and with eight Basic adjustments. Adding Brilliance +52 raised the fifth luma percentile from 31.71 to 38.94 and lowered the 95th from 189.62 to 185.16.

The desktop exported the edited uncompressed ARW to a full-size sRGB JPEG and 16-bit sRGB TIFF and reopened the TIFF. The harness comparison command hit its memory limit directly loading the large TIFF. A separate bounded TIFF read compared all 180,652,032 RGB samples with the full Develop PNG. Every channel agreed to within one 8-bit level. The original RAW files retained their SHA-256 hashes.

On a synthetic Bayer DNG with known noise, Auto Denoise chose 12 luminance and 47 colour. In the dark flat patch the luma standard deviation fell from 4.65 to 2.09 and the red-minus-blue deviation fell from 12.27 to 2.42. Fine-line contrast retained 46.56 of 54.41 levels. Those measurements describe that fixture. Real noise varies with the sensor and scene.

Three guide points recovered +62 on a synthetic distortion chart generated with the app's radial model. Fit and Trim together made one step. Undo and redo reproduced the starting and cropped renders exactly. Further synthetic charts used [the Lensfun PTLens model](https://lensfun.github.io/manual/latest/group__Lens.html) with the public [Tamron](https://github.com/lensfun/lensfun/blob/master/data/db/mil-tamron.xml) and [Sigma](https://github.com/lensfun/lensfun/blob/master/data/db/mil-sigma.xml) coefficients at both ends of each zoom. The variation in the height of the marked line fell in all six tests. Near the corners some curvature remained, especially at 14 mm.

The Sony files all identify a 50 mm FE GM. No original captured with the three named zooms was available. The guide saves a manual correction. Calibrated profiles and their focal lengths are outside this change and would need separate approval to save.
