# Keep white balance consistent across Sony RAW sizes

Status: complete
Owner: Codex
Created: 2026-12-12
Updated: 2026-12-12

## Problem and outcome

At 5600 K and tint −11 green grass became pink in an A7R V small RAW. The camera's medium, small and cropped small RGB files all read 2165 K and tint −150 in As Shot. The same scene in full-resolution mosaic RAW read 5388.5 K and tint +19.47. Re-entering the displayed values in an RGB file changed a gain by 29%. White balance has already been applied to those samples. The picker, manual values and XMP settings need to account for it.

## Scope

Handle Sony ARW RGB data with neutral decoder multipliers. Leave other RAW types, mosaics, raster images, the saved settings format, camera colour transform and the pixels themselves alone. No new dependency or calibration database.

## Approach

Use the camera's four measured white levels from the raw subimage directory, with a daylight fallback if they cannot be used. Separate gains already present in the image from those that remain to be applied. Keep all file access inside the decoder and all colour decisions inside the existing pipeline.

## Acceptance criteria

- The reduced RGB files and their full-size counterparts agree on As Shot and on the change from As Shot to the same custom temperature and tint. Picking a neutral sample accounts for the encoded gains.
- The decoded samples and the default rendered result do not change. A custom white balance from the desktop and one from XMP give the same result. Validate all nine public A7R V samples and check undo.
- Reject missing, malformed or oversized tag data safely. Preserve unrelated camera and DNG behaviour. Run the four workspace checks, independent review and a real desktop rerun.

## Implementation steps

Codex owns decoding, colour handling and verification from `6553cee66955d38cc791dd423f28e1aa68c79ecb`. The reproducer is the simulated Camera Raw packet in the [XMP transfer checks](../17_xmp-transfer/reviews/1_implementation.md#verification) and a public [Sony A7R V RAW](https://raw.pixls.us/).

## Outcome

Completed in Photo 0.3.8. All nine A7R V files kept the same decoded pixels and transform. Small, Medium and cropped Small now agree with their mosaic counterparts on As Shot and on manual gain changes. Existing custom settings use the corrected calculation. Old Library previews remain available offline and refresh with the original present. See the [first check](reviews/0_implementation.md) and [verification after repair](reviews/1_implementation.md).
