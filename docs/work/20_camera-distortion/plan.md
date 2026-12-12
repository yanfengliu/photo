# Set Distortion from a Sony ARW

Status: complete
Owner: Codex
Created: 2026-12-12
Updated: 2026-12-12

## Problem and outcome

A bird or a portrait rarely has a long straight edge to guide lens correction. For compatible Sony ARWs, offer a starting value from the measurements in that exposure. The photographer can try it, inspect the grid and fine-tune or undo it.

## Scope

Use only the existing Distortion slider. No implicit change when opening or rendering a file, no new settings or catalog fields, no lens database, no change to manual correction or the three-point guide. Ignore unrelated files and unreliable estimates. Trimming remains separate and optional.

## Approach

Read the measured radial scales when decoding the RAW. The numerical convention follows the [Sony SubIFD tag](https://github.com/Exiv2/exiv2/blob/main/src/tags_int.cpp#L795) and the [radius and units](https://github.com/darktable-org/darktable/blob/master/src/iop/lens.cc#L2318). Keep the camera reader out of the renderer. Fit the variation in scale across the frame to the existing single coefficient, allowing for the different overall zoom. Decline weak, folded or complicated curves. Only a click transfers the estimate to the current edit.

## Acceptance criteria

- Respect the 16 full-frame or 11 crop measurements, including sign. Ignore padding, corrupt counts, unrecognised formats and absent or conflicting data. Do not depend on file names, lens names, the JPEG setting or orientation.
- Test on known curved edges independently of the fitting routine. Skip an estimate if a single coefficient fits poorly. Check the actual controls with Sony files and with a DNG without Sony measurements.
- One click changes only Distortion. In the guide this joins the draft until Done. Check manual refinement, Cancel, undo and redo, the closed catalog and pixel agreement with the equivalent manual edit.
- Run formatting, lint, tests, build, desktop checks and an independent review.

## Implementation steps

Codex owns the change from `c2fe4f20d4e4f339ca3bc1b491e5914d62cc9495`. Reuse the bounded subimage reader installed for [Sony white balance](../19_sony-white-balance/plan.md), keep the fit in imaging and expose the result through the current Develop session.

## Outcome

Completed in Photo 0.3.9. Lens Corrections and Guide offer a reversible starting point for Distortion when a Sony ARW records a suitable curve. The photographer chooses when to apply it or crop the result. The manual setting remains available on every supported file. See [verification with the desktop controls](reviews/0_implementation.md#verification).
