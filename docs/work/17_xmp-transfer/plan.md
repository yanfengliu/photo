# Carry a developed RAW between catalogs using its XMP sidecar

Status: complete
Owner: Codex
Created: 2026-12-12
Updated: 2026-12-12

## Problem and outcome

A photographer can open and edit a RAW, but the desktop only offers to read a sidecar during import. The engine can already save and read XMP. The photographer needs a way to take the finished settings to an empty catalog or bring an external sidecar back into this one, without writing over an image or losing an unsaved adjustment.

## Scope

Connect the existing sidecar operations to the Library and Develop modules. Use the current catalog and XMP formats. No automatic writes, new dependencies, Lightroom database handling or changes to rendering. Only temporary test photos receive a sidecar during verification.

## Approach

Show the current original or the selected originals in Grid. Skip virtual copies, identify conflicting sidecar names, and require confirmation for each transfer. Explain the direction and what an existing file or catalog record will lose. Include pending controls in a save. Keep a read from racing further manual edits and let the user cancel it. Report missing sidecars and unreadable files.

## Acceptance criteria

- Save an adjusted RAW and import it into an empty catalog. Recover the same settings including Brilliance and detail adjustments. Preserve other applications' unknown XMP fields and original file hashes.
- Confirm before saving, show a useful result when XMP is absent or invalid, and keep a virtual copy from writing to its master's sidecar. Handle one photo and a Grid selection.
- Explicitly read a sidecar and undo the result. Cancelling a read must leave the catalog unchanged. Check the desktop with real controls and the workspace gates.

## Implementation steps

- Codex owns the changes and end-to-end verification from `3f09b82b2bad27013765b835f1ef54b8a7203578`.
- Use the existing XMP file routines and engine jobs. Check the exact revision independently for data loss, target selection and concurrent changes.

## Outcome

Photo 0.3.6 adds confirmed XMP transfer in `fb2568a2fe7d30980ffd66928986ffe7487408f4`. The [independent review](reviews/0_implementation.md) found two file handling risks and a reporting gap. The [recheck](reviews/1_implementation.md) verified the corrections in `513b57b948b2c0497550d637aa339425c0238bff`. The desktop rerun led to a small display fix in `0840325097e7db31f97922fa1cfb09f32f5f21d6` to distinguish destinations in long folders and keep detailed errors in the report.

All four workspace checks passed at the last code revision, with 1,954 tests passing and ten optional checks skipped. The Sony RAW saved and rendered identically in a fresh catalog. Manual values imported from the simulated Camera Raw sidecar exposed a separate white balance issue on reduced-size Sony files. This change carries settings between catalogs. It cannot reproduce another processor's rendering, move a Lightroom database or restore overwritten sidecars.
