# Bring a Lightroom Classic library into Photo

Status: cancelled
Owner: Codex
Created: 2026-12-12
Updated: 2026-12-12

## Problem and outcome

A Classic catalog can contain organisation beyond the metadata in XMP sidecars. The proposed import would let a photographer review that organisation and map source folders before adding photos in place.

## Scope

Read a closed catalog, preview available originals, preserve edits already in Photo and import selected masters. Leave originals and the source catalog untouched.

## Approach

Keep file checking separate from the import. Use a synthetic catalog for development.

## Acceptance criteria

- A reviewable import handles moved folders, missing files and existing photos without overwriting edits.

## Implementation steps

- Scope and test the catalog reader and import dialog before integrating them with the engine.

## Outcome

The photographer named RAW editing, distortion and noise reduction as the priority during planning. Work stopped before any implementation. No migration code or dependencies shipped. [The RAW editing plan](../15_raw-develop/plan.md) carries the active request. Resume this folder if Classic import becomes a priority.
