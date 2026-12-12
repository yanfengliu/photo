# Edit RAW tone and colour, correct the lens and reduce noise

Status: active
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

Open Photo, saved Brilliance, guided distortion, trim and Auto Denoise are integrated in 0.3.4. Focused checks pass, including opening a RAW twice without importing it again, an older catalog with all four stored copies of an edit, XMP, undo and redo, single and batch adjustments, and a reopened 16-bit TIFF export equal to the Develop render. A first Brilliance tuning lowered texture contrast at middle grey. Giving the shifts zero slope there restored contrast and passed the pattern test.

The 0.3.3 baselines cover a synthetic Bayer DNG and [public Sony ILCE-7RM5 samples](https://raw.pixls.us/) 6232, 6233 and 6235. All three Sony files identify an FE 50mm F1.2 GM. Their camera data cannot validate a different lens. Lensfun lists distortion data for the three requested zooms, but a calibrated profile needs more information than the current manual slider stores. The present implementation fits the photographer's own straight edge and stores the resulting manual setting. Saving a selected calibration with the focal length needs separate approval.

Workspace gates, release verification, independent review and delivery are pending.
