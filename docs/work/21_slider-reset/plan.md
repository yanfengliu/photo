# Undo a slider reset in one step

Status: complete
Owner: Codex
Created: 2026-12-12
Updated: 2026-12-12

## Problem and outcome

Double-clicking a slider track to reset can also save its first click. On the full Sony A7R V RAW, a reset from 5600 K returned to As Shot but Undo showed 10000 K. One Undo should recover the exact previous edit. A reset on an already neutral track should leave history alone.

## Scope

Develop controls and the quality of the image shown when a draft returns to the saved values. Keep direct manipulation, keyboard editing, the manual fields and tool drafts intact. No change to saved formats or existing history.

## Approach

Group the preview and its commit at the UI boundary. Allow a click to become a double-click until the platform's gesture interval ends. Finalize before a different action can take over. Keep history and the catalog in the engine.

## Acceptance criteria

- A single Undo after resetting a track recovers the previous slider or camera balance and Redo restores the reset. No intermediate step appears in the closed catalog.
- A neutral reset leaves a full-quality render and the prior Undo intact. Single clicks, drags, other controls, shortcuts and switching or closing a photo keep the selected values and separate steps.
- Repeat the observed A7R V gesture on the desktop and compare the before, reset, undo and redo pixels. Run the workspace checks and an independent review.

## Implementation steps

Codex owns implementation and validation from `d13fad1b1a36040f5a8c4a7d4e4d4ee72c5fafa1`. The reproducer is in the [Sony white balance verification](../19_sony-white-balance/reviews/1_implementation.md#verification).

## Outcome

Completed in Photo 0.3.10. A double-click resets a Develop slider in one history step. One Undo restores the previous edit, including a custom white balance. A reset of an unchanged setting leaves Undo alone. The [verification](reviews/1_implementation.md#verification) covers separate presses, slight movements and the desktop checks.
