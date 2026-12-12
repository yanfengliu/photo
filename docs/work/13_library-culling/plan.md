# Check focus and cull a shoot in the Library

Status: complete
Owner: Codex
Created: 2026-12-11
Updated: 2026-12-11

## Problem and outcome

A photographer judging focus needs to see individual pixels before deciding which frame to keep. Previously the Library loupe stopped at the 2048-pixel preview. Moving to the next frame in a sequence also took an extra keystroke.

## Scope

Full-resolution 1:1 in the Library loupe and opt-in advance on marking photos in Grid and Loupe. Refresh stale previews when a file changes without a catalog edit. Keep Fit and Fill zoom behaviour, the Develop session, catalog formats, files on disk and the rendering math unchanged.

## Approach

Use the same physical pixel mapping and develop pipeline as Develop. Keep the preview on screen during a background render of the visible rectangle. Discard superseded work. Resolve the next visible photo before its neighbour can move or disappear due to a mark. Keep Auto Advance off by default and allow a one-key override with Shift.

## Acceptance criteria

- At 1:1, details beyond the standard preview resolve on a real rendered frame. Verify panning, screen scaling, crop and rotation, RAW, photo and edit changes, and missing originals.
- A successful mark can advance exactly once in the prior list order, including under a filter or sort. Batch marks, other views and failed writes keep their selection behaviour.
- Run the four workspace gates, drive the sandboxed harness, inspect frames and check the delivered change independently.

## Implementation steps

- Codex owns the loupe, engine and integration. The advance worker owns mark gestures and their UI tests.
- Verify both paths together in a temporary catalog, update the user guide and record the bounded review.

## Outcome

Photo 0.3.3 adds a native-resolution focus check with Navigator positioning and an optional Auto Advance switch. See [the culling guide](../../../README.md#culling-a-shoot). No catalog or edit format changed.

The initial Metal harness run compared 804,384 visible interior pixels each on a PNG and a panned DNG. Both matched a full-size render exactly. Each flag, star rating and label landed on the intended frame, and the six fixture files kept their original hashes. The final workspace checks passed on macOS with 1,879 tests and nine optional timings skipped.

[Round 0](reviews/0_implementation.md) found two problems when an original is replaced. [Round 1](reviews/1_implementation.md) checked the repairs. A subsequent offline recovery test led to keeping a fresh tile when the conflicting preview predates its request. Both delivery orders, restored files and Fit and Fill proportions now have regression tests.
