# Stop obsolete noise reduction when an edit changes

Status: active
Owner: Codex
Created: 2026-12-12
Updated: 2026-12-12

## Problem and outcome

A new adjustment cancels an older preview, but the older job can still run through a complete noise channel before checking. The macOS pipeline timing check in [run 48951821118](https://github.com/yanfengliu/photo/actions/runs/48951821118) once returned 440 ms after cancellation and passed on retry. The log does not identify a single stage. A separate camera simulation identified a 105 ms wait during masked denoise at 3600 × 2400. Fast response matters when inspecting an eye or feather at 1:1.

## Scope

Keep the existing wavelet bands, colour space, noise model, mask calculations, saved settings and test thresholds. Limit the change to stopping unnecessary work in these paths. No new dependencies or changes to stored edits.

## Approach

Check the render cancellation signal during row processing and between wavelet bands. Split the three planes in one pass with the same arithmetic. Abandon incomplete results. Preserve behaviour for filter callers that do not cancel.

## Acceptance criteria

- Interrupt denoise, decomposition and reconstruction deterministically, including within a band. Leave the renderer usable.
- Check channel values including negative and high scene values. Compare complete renders with the previous code for both global and masked noise reduction.
- Measure cancellation under the same two-worker load as the original observation. Keep the pipeline timing test intact, run all workspace checks and exercise the desktop with Sony RAW files.

## Implementation steps

Codex owns the implementation and verification from `292d67a7f37cedb74cf989714a782ff5373eb74f`. Take an independent look at interrupted renders, output equivalence and tests.

## Outcome

In progress.
